//! A minimal RFC 6455 client over `tokio::net::TcpStream`, acting as the
//! device on the command connection. No WebSocket crate is a dependency, so
//! the handshake and the frames are written here. `Sec-WebSocket-Accept` is
//! not verified (the server is axum's).

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, timeout, timeout_at};

use super::HEADER;

/// The fixed key of every opening; any valid base64 of 16 bytes works.
pub const KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";

const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];

const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;

/// Serves `router` on an ephemeral loopback port, in a spawned task.
pub async fn serve(router: Router) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    addr
}

/// The upgrade headers of a valid opening, without the fingerprint.
pub fn upgrade_headers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Connection", "Upgrade"),
        ("Upgrade", "websocket"),
        ("Sec-WebSocket-Version", "13"),
        ("Sec-WebSocket-Key", KEY),
    ]
}

/// What the client saw next on the connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Text(String),
    Binary(Vec<u8>),
    Ping,
    /// A close frame or the end of the stream.
    Closed,
    /// Nothing within the wait.
    Timeout,
}

/// A response that was not `101`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub status_line: String,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

impl Refused {
    /// The status code of the status line, `0` when it has none.
    pub fn code(&self) -> u16 {
        status_code(&self.status_line)
    }
}

/// A plain HTTP response read over TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawReply {
    pub status_line: String,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

impl RawReply {
    pub fn code(&self) -> u16 {
        status_code(&self.status_line)
    }
}

fn status_code(status_line: &str) -> u16 {
    status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or_default()
}

/// The head of a response: status line and lower-case headers.
struct Head {
    status_line: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn parse(bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes);
        let mut lines = text.split("\r\n");
        let status_line = lines.next().unwrap_or_default().to_string();
        let headers = lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_string()))
            .collect();
        Self {
            status_line,
            headers,
        }
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.clone())
    }
}

/// Reads up to the end of the head; returns the head and the bytes after it.
async fn read_head(stream: &mut TcpStream) -> (Head, Vec<u8>) {
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some(end) = data.windows(4).position(|window| window == b"\r\n\r\n") {
            let rest = data[end + 4..].to_vec();
            return (Head::parse(&data[..end]), rest);
        }
        let read = timeout(Duration::from_secs(10), stream.read(&mut chunk))
            .await
            .expect("the server answers within 10 s")
            .unwrap_or(0);
        if read == 0 {
            return (Head::parse(&data), Vec::new());
        }
        data.extend_from_slice(&chunk[..read]);
    }
}

/// Reads the body after `head`: by `content-length`, de-chunked, or to the
/// end of the stream.
async fn read_body(stream: &mut TcpStream, head: &Head, mut body: Vec<u8>) -> Vec<u8> {
    let mut chunk = [0u8; 4096];
    let chunked = head
        .header("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    let length = head
        .header("content-length")
        .and_then(|value| value.parse::<usize>().ok());
    loop {
        let complete = match (length, chunked) {
            (Some(length), _) => body.len() >= length,
            (None, true) => body.ends_with(b"0\r\n\r\n"),
            (None, false) => false,
        };
        if complete {
            break;
        }
        let read = match timeout(Duration::from_secs(10), stream.read(&mut chunk)).await {
            Ok(Ok(read)) => read,
            _ => 0,
        };
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    if let Some(length) = length {
        body.truncate(length);
    } else if chunked {
        body = dechunk(&body);
    }
    body
}

fn dechunk(mut data: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    while let Some(end) = data.windows(2).position(|window| window == b"\r\n") {
        let size = String::from_utf8_lossy(&data[..end]);
        let size =
            usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        let start = end + 2;
        let Some(part) = data.get(start..start + size).filter(|_| size > 0) else {
            break;
        };
        body.extend_from_slice(part);
        data = data.get(start + size + 2..).unwrap_or_default();
    }
    body
}

fn request_text(method: &str, path: &str, headers: &[(&str, &str)], close: bool) -> String {
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\n");
    if close {
        request.push_str("Connection: close\r\n");
    }
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    request
}

/// Sends one request with exactly `headers` (plus `Host` and
/// `Connection: close`) and no body, and returns the response.
pub async fn raw_request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> RawReply {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(request_text(method, path, headers, true).as_bytes())
        .await
        .unwrap();
    let (head, rest) = read_head(&mut stream).await;
    let body = read_body(&mut stream, &head, rest).await;
    RawReply {
        content_type: head.header("content-type"),
        status_line: head.status_line,
        body,
    }
}

/// The device side of one command connection.
pub struct WsClient {
    stream: TcpStream,
    buffer: Vec<u8>,
    auto_pong: bool,
    closed: bool,
}

impl WsClient {
    /// Opens `/ws/{device}` with valid upgrade headers and, when given, the
    /// fingerprint in the default header.
    pub async fn connect(
        addr: SocketAddr,
        device: &str,
        fingerprint: Option<&str>,
    ) -> Result<Self, Refused> {
        let mut headers = upgrade_headers();
        headers.extend(fingerprint.map(|fp| (HEADER, fp)));
        Self::connect_with(addr, &format!("/ws/{device}"), &headers).await
    }

    /// Sends `GET path` with exactly `headers` (plus `Host`); `Ok` on `101`.
    pub async fn connect_with(
        addr: SocketAddr,
        path: &str,
        headers: &[(&str, &str)],
    ) -> Result<Self, Refused> {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(request_text("GET", path, headers, false).as_bytes())
            .await
            .unwrap();
        let (head, rest) = read_head(&mut stream).await;
        if status_code(&head.status_line) == 101 {
            return Ok(Self {
                stream,
                buffer: rest,
                auto_pong: true,
                closed: false,
            });
        }
        let body = read_body(&mut stream, &head, rest).await;
        Err(Refused {
            content_type: head.header("content-type"),
            status_line: head.status_line,
            body,
        })
    }

    /// With `auto_pong` (the default) every ping is answered with a pong.
    pub fn set_auto_pong(&mut self, on: bool) {
        self.auto_pong = on;
    }

    /// The next event within `wait`.
    pub async fn next_message(&mut self, wait: Duration) -> Event {
        self.next_until(Instant::now() + wait).await
    }

    async fn next_until(&mut self, deadline: Instant) -> Event {
        if self.closed {
            return Event::Closed;
        }
        loop {
            if let Some((opcode, payload)) = self.take_frame() {
                match opcode {
                    TEXT => return Event::Text(String::from_utf8_lossy(&payload).into_owned()),
                    BINARY => return Event::Binary(payload),
                    PING => {
                        if self.auto_pong {
                            self.write_frame(PONG, &payload).await;
                        }
                        return Event::Ping;
                    }
                    CLOSE => {
                        self.closed = true;
                        return Event::Closed;
                    }
                    _ => continue,
                }
            }
            let mut chunk = [0u8; 4096];
            match timeout_at(deadline, self.stream.read(&mut chunk)).await {
                Err(_) => return Event::Timeout,
                Ok(Ok(0)) | Ok(Err(_)) => {
                    self.closed = true;
                    return Event::Closed;
                }
                Ok(Ok(read)) => self.buffer.extend_from_slice(&chunk[..read]),
            }
        }
    }

    /// One whole frame from the buffer, unmasked, when it has one.
    fn take_frame(&mut self) -> Option<(u8, Vec<u8>)> {
        let data = &self.buffer;
        if data.len() < 2 {
            return None;
        }
        let opcode = data[0] & 0x0f;
        let masked = data[1] & 0x80 != 0;
        let (length, mut at) = match data[1] & 0x7f {
            126 => {
                let bytes = data.get(2..4)?;
                (u16::from_be_bytes([bytes[0], bytes[1]]) as usize, 4)
            }
            127 => {
                let bytes: [u8; 8] = data.get(2..10)?.try_into().ok()?;
                (u64::from_be_bytes(bytes) as usize, 10)
            }
            length => (length as usize, 2),
        };
        let mask = if masked {
            let key: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
            at += 4;
            Some(key)
        } else {
            None
        };
        let mut payload = data.get(at..at + length)?.to_vec();
        if let Some(key) = mask {
            for (n, byte) in payload.iter_mut().enumerate() {
                *byte ^= key[n % 4];
            }
        }
        self.buffer.drain(..at + length);
        Some((opcode, payload))
    }

    /// Writes one masked client frame; a failed write is ignored (the
    /// connection may already be closed).
    async fn write_frame(&mut self, opcode: u8, payload: &[u8]) {
        let mut frame = vec![0x80 | opcode];
        match payload.len() {
            length if length < 126 => frame.push(0x80 | length as u8),
            length if length <= usize::from(u16::MAX) => {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(length as u16).to_be_bytes());
            }
            length => {
                frame.push(0x80 | 127);
                frame.extend_from_slice(&(length as u64).to_be_bytes());
            }
        }
        frame.extend_from_slice(&MASK);
        frame.extend(
            payload
                .iter()
                .enumerate()
                .map(|(n, byte)| byte ^ MASK[n % 4]),
        );
        let _ = self.stream.write_all(&frame).await;
    }

    pub async fn send_text(&mut self, text: &str) {
        self.write_frame(TEXT, text.as_bytes()).await;
    }

    pub async fn send_binary(&mut self, bytes: &[u8]) {
        self.write_frame(BINARY, bytes).await;
    }

    /// Every text, binary and close event within `wait`, in order; pings are
    /// skipped. Stops at `Closed`, which is included.
    pub async fn received_within(&mut self, wait: Duration) -> Vec<Event> {
        let deadline = Instant::now() + wait;
        let mut events = Vec::new();
        loop {
            match self.next_until(deadline).await {
                Event::Ping => {}
                Event::Timeout => return events,
                Event::Closed => {
                    events.push(Event::Closed);
                    return events;
                }
                event => events.push(event),
            }
        }
    }

    /// Fails when any text or binary message, or the end of the connection,
    /// comes within `wait`.
    pub async fn expect_nothing(&mut self, wait: Duration) {
        let events = self.received_within(wait).await;
        assert!(events.is_empty(), "expected nothing, received {events:?}");
    }

    /// The next text message within `wait`, parsed as JSON; pings are
    /// skipped. `None` on anything else.
    pub async fn recv_command(&mut self, wait: Duration) -> Option<Value> {
        let deadline = Instant::now() + wait;
        loop {
            match self.next_until(deadline).await {
                Event::Ping => {}
                Event::Text(text) => return serde_json::from_str(&text).ok(),
                _ => return None,
            }
        }
    }

    /// Whether the connection ends within `wait`, whatever arrives before.
    pub async fn wait_closed(&mut self, wait: Duration) -> bool {
        let deadline = Instant::now() + wait;
        loop {
            match self.next_until(deadline).await {
                Event::Closed => return true,
                Event::Timeout => return false,
                _ => {}
            }
        }
    }

    /// Sends a close frame and waits up to 1 s for the server's, then drops
    /// the socket.
    pub async fn close(mut self) {
        self.write_frame(CLOSE, &1000u16.to_be_bytes()).await;
        self.wait_closed(Duration::from_secs(1)).await;
    }
}

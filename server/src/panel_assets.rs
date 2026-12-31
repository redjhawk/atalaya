//! The panel pages (the device list and the map) and the files they load,
//! compiled into the binary: copying the binary alone is enough to serve
//! them. Served on the panel listener only.

use axum::extract::Path;
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};

const MAP_PAGE: &[u8] = include_bytes!("../static/map.html");
const DEVICES_PAGE: &[u8] = include_bytes!("../static/devices.html");
const CALL_POLICY_PAGE: &[u8] = include_bytes!("../static/call_policy.html");
const LOCK_PAGE: &[u8] = include_bytes!("../static/lock.html");
const ANTI_THEFT_PAGE: &[u8] = include_bytes!("../static/anti_theft.html");
const CAPTURES_PAGE: &[u8] = include_bytes!("../static/captures.html");

const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const PNG: &str = "image/png";

/// `(path under /static/, content type, bytes)` of every served file.
const ASSETS: &[(&str, &str, &[u8])] = &[
    ("map.js", JS, include_bytes!("../static/map.js")),
    ("map.css", CSS, include_bytes!("../static/map.css")),
    ("devices.js", JS, include_bytes!("../static/devices.js")),
    ("devices.css", CSS, include_bytes!("../static/devices.css")),
    ("lock.js", JS, include_bytes!("../static/lock.js")),
    ("lock.css", CSS, include_bytes!("../static/lock.css")),
    (
        "anti_theft.js",
        JS,
        include_bytes!("../static/anti_theft.js"),
    ),
    (
        "anti_theft.css",
        CSS,
        include_bytes!("../static/anti_theft.css"),
    ),
    ("captures.js", JS, include_bytes!("../static/captures.js")),
    (
        "captures.css",
        CSS,
        include_bytes!("../static/captures.css"),
    ),
    (
        "call_policy.js",
        JS,
        include_bytes!("../static/call_policy.js"),
    ),
    (
        "call_policy.css",
        CSS,
        include_bytes!("../static/call_policy.css"),
    ),
    (
        "leaflet/leaflet.js",
        JS,
        include_bytes!("../static/leaflet/leaflet.js"),
    ),
    (
        "leaflet/leaflet.css",
        CSS,
        include_bytes!("../static/leaflet/leaflet.css"),
    ),
    (
        "leaflet/images/marker-icon.png",
        PNG,
        include_bytes!("../static/leaflet/images/marker-icon.png"),
    ),
    (
        "leaflet/images/marker-icon-2x.png",
        PNG,
        include_bytes!("../static/leaflet/images/marker-icon-2x.png"),
    ),
    (
        "leaflet/images/marker-shadow.png",
        PNG,
        include_bytes!("../static/leaflet/images/marker-shadow.png"),
    ),
    (
        "leaflet/images/layers.png",
        PNG,
        include_bytes!("../static/leaflet/images/layers.png"),
    ),
    (
        "leaflet/images/layers-2x.png",
        PNG,
        include_bytes!("../static/leaflet/images/layers-2x.png"),
    ),
];

/// Scripts, styles and fetches from the panel only; images also from the
/// OpenStreetMap tile server; media (the capture audio) from the panel.
/// Inline styles are allowed for the markup Leaflet inserts; the page has no
/// inline script or `<style>`.
const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; script-src 'self'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data: https://tile.openstreetmap.org; \
    media-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The same page for every device: the script reads the id from the URL.
pub async fn map_page(Path(_device): Path<String>) -> Response {
    page(MAP_PAGE)
}

/// The call policy page (#135), the same for every device.
pub async fn call_policy_page(Path(_device): Path<String>) -> Response {
    page(CALL_POLICY_PAGE)
}

/// The lock page of a device (#130), the same for every id.
pub async fn lock_page(Path(_device): Path<String>) -> Response {
    page(LOCK_PAGE)
}

/// The anti-theft mode page of a device (#151), the same for every id.
pub async fn anti_theft_mode_page(Path(_device): Path<String>) -> Response {
    page(ANTI_THEFT_PAGE)
}

/// The captures page of a device (#156), the same for every id.
pub async fn captures_page(Path(_device): Path<String>) -> Response {
    page(CAPTURES_PAGE)
}

/// The panel's root: the list of devices (#65).
pub async fn devices_page() -> Response {
    page(DEVICES_PAGE)
}

fn page(body: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

/// An embedded file by its exact path; anything else is `404`.
pub async fn asset(Path(path): Path<String>) -> Response {
    let Some((_, content_type, bytes)) = ASSETS.iter().find(|(name, _, _)| *name == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let headers: [(HeaderName, &str); 3] = [
        (header::CONTENT_TYPE, content_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (headers, *bytes).into_response()
}

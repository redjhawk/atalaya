//! Atalaya server: the device API and the panel, on two separate listeners.

pub mod anti_theft;
pub mod anti_theft_alarm;
pub mod anti_theft_alerts;
pub mod bursts;
pub mod call_policy;
pub mod call_policy_panel;
pub mod cli;
pub mod command_connection;
pub mod commands;
pub mod config;
pub mod contact_sync;
pub mod device_deletion;
pub mod device_list;
pub mod devices;
pub mod identity;
pub mod locations;
pub mod lock;
mod lock_schedule;
mod panel_assets;
pub mod retention;
pub mod status;
mod stops;
pub mod telemetry;

use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;

use axum::Router;
use axum::extract::{FromRef, State};
use axum::http::{HeaderName, StatusCode};
use axum::routing::{get, post, put};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tokio::net::TcpListener;
use tokio::sync::watch;

pub use command_connection::{Connections, KeepAlive};
pub use config::{Config, ConfigError};
use identity::DeviceState;
pub use lock_schedule::Zone;
use retention::Clock;

/// Both routers of one server, sharing one registry of command connections.
pub struct Routers {
    pub device: Router,
    pub panel: Router,
    pub connections: Connections,
}

/// State of the panel router.
#[derive(Clone)]
pub struct PanelState {
    pub pool: SqlitePool,
    pub connections: Connections,
    /// The panel's "now", for the deletion rule and the lock orders.
    pub clock: Clock,
    /// The zone in which lock schedules are read.
    pub zone: Zone,
}

impl FromRef<PanelState> for SqlitePool {
    fn from_ref(state: &PanelState) -> Self {
        state.pool.clone()
    }
}

/// The device API and the panel of one server. A refresh on the panel
/// reaches the command connections opened on this device API only.
pub fn routers(pool: SqlitePool, fingerprint_header: HeaderName, keep_alive: KeepAlive) -> Routers {
    routers_with(
        pool,
        fingerprint_header,
        keep_alive,
        Clock::system(),
        Zone::default_madrid(),
    )
}

/// `routers` with a controlled "now" and the zone of the lock schedules;
/// the seam of the tests.
pub fn routers_with(
    pool: SqlitePool,
    fingerprint_header: HeaderName,
    keep_alive: KeepAlive,
    clock: Clock,
    zone: Zone,
) -> Routers {
    let connections = Connections::new(keep_alive);
    Routers {
        device: device_routes(DeviceState {
            pool: pool.clone(),
            fingerprint_header,
            connections: connections.clone(),
            clock: clock.clone(),
        }),
        panel: panel_routes(PanelState {
            pool,
            connections: connections.clone(),
            clock,
            zone,
        }),
        connections,
    }
}

fn device_routes(state: DeviceState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/telemetry/{device}", post(telemetry::receive))
        .route("/commands/{device}", get(commands::query))
        .route("/commands/{device}/ack", post(commands::ack))
        .route("/ws/{device}", get(command_connection::open))
        .route("/contacts/{device}/sync", post(contact_sync::sync))
        .route("/policies/{device}/call", get(call_policy::query))
        .route("/lock-schedules/{device}", get(lock::device_schedules))
        .route(
            "/anti-theft-status/{device}",
            get(anti_theft::device_status),
        )
        .route(
            "/anti-theft-status/{device}/activate",
            post(anti_theft::device_activate),
        )
        .route(
            "/anti-theft-alerts/{device}",
            get(anti_theft_alerts::device_query),
        )
        .route(
            "/anti-theft-alerts/{device}/results",
            post(anti_theft_alerts::device_results),
        )
        .route(
            "/anti-theft-alarm/{device}/reports",
            post(anti_theft_alarm::device_report),
        )
        .route("/bursts/{device}", post(bursts::register))
        .route("/bursts/{device}/{burst}/{file}", put(bursts::upload))
        .with_state(state)
}

fn panel_routes(state: PanelState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/", get(panel_assets::devices_page))
        .route("/devices", get(device_list::list))
        .route("/devices/{device}/delete", post(device_deletion::delete))
        .route("/locations/{device}", get(locations::list))
        .route("/locations/{device}/latest", get(locations::latest))
        .route("/locations/{device}/stops", get(locations::stops))
        .route("/locations/{device}/refresh", post(commands::refresh))
        .route(
            "/policies/{device}/lock-schedules",
            get(lock::get_schedules).put(lock::put_schedules),
        )
        .route("/policies/{device}/lock", post(lock::lock))
        .route("/policies/{device}/unlock", post(lock::unlock))
        .route("/policies/{device}/lock-state", get(lock::get_state))
        .route("/map/{device}", get(panel_assets::map_page))
        .route("/lock/{device}", get(panel_assets::lock_page))
        .route(
            "/policies/{device}/call",
            get(call_policy::show).put(call_policy::change),
        )
        .route(
            "/policies/{device}/call-state",
            get(call_policy_panel::state),
        )
        .route("/contacts/{device}", get(call_policy_panel::contacts))
        .route("/call-policy/{device}", get(panel_assets::call_policy_page))
        .route("/status/{device}", get(status::show))
        .route("/anti-theft/{device}", get(anti_theft::show))
        .route("/anti-theft/{device}/history", get(anti_theft::history))
        .route("/anti-theft/{device}/activate", post(anti_theft::activate))
        .route("/anti-theft/{device}/renew", post(anti_theft::renew))
        .route(
            "/anti-theft/{device}/deactivate",
            post(anti_theft::deactivate),
        )
        .route(
            "/anti-theft/{device}/alarm/sound",
            post(anti_theft_alarm::sound),
        )
        .route(
            "/anti-theft/{device}/alarm/stop",
            post(anti_theft_alarm::stop),
        )
        .route("/anti-theft/{device}/alarm", get(anti_theft_alarm::show))
        .route("/anti-theft/{device}/alarms", get(anti_theft_alarm::list))
        .route(
            "/anti-theft/{device}/alert-numbers",
            get(anti_theft_alerts::get_numbers).put(anti_theft_alerts::put_numbers),
        )
        .route(
            "/anti-theft/{device}/alerts",
            get(anti_theft_alerts::alerts),
        )
        .route(
            "/anti-theft-mode/{device}",
            get(panel_assets::anti_theft_mode_page),
        )
        .route("/static/{*path}", get(panel_assets::asset))
        .with_state(state)
}

/// Opens the SQLite database, creating the file when missing, and applies
/// every pending migration. A writer waits up to five seconds for another
/// one, because the CLI and a running server share the file.
pub async fn open_database(path: &Path) -> Result<SqlitePool, StartError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .connect_with(options)
        .await
        .map_err(StartError::Database)?;
    sqlx::migrate!()
        .run(&pool)
        .await
        .map_err(StartError::Migration)?;
    Ok(pool)
}

/// Routes served to the device, behind mTLS at the edge. The edge forwards
/// the client certificate fingerprint in `fingerprint_header` (ADR 0003).
/// Its command connections are its own: no panel router reaches them.
pub fn device_router(pool: SqlitePool, fingerprint_header: HeaderName) -> Router {
    routers(pool, fingerprint_header, KeepAlive::default()).device
}

/// Routes served to the panel, behind an interactive login at the edge. Its
/// refreshes reach no command connection; `Server::run` uses `routers`.
pub fn panel_router(pool: SqlitePool) -> Router {
    panel_router_with_clock(pool, Clock::system())
}

/// `panel_router` with a controlled "now" for the deletion rule; the seam
/// of the tests.
pub fn panel_router_with_clock(pool: SqlitePool, clock: Clock) -> Router {
    panel_routes(PanelState {
        pool,
        connections: Connections::new(KeepAlive::default()),
        clock,
        zone: Zone::default_madrid(),
    })
}

/// Healthy only when the database answers a query.
async fn health(State(pool): State<SqlitePool>) -> (StatusCode, &'static str) {
    match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => (StatusCode::OK, "ok\n"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "database unavailable\n"),
    }
}

#[derive(Debug)]
pub enum StartError {
    Database(sqlx::Error),
    Migration(sqlx::migrate::MigrateError),
    Bind { port: u16, source: std::io::Error },
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(e) => write!(f, "cannot open the database: {e}"),
            Self::Migration(e) => write!(f, "cannot migrate the database: {e}"),
            Self::Bind { port, source } => write!(f, "cannot listen on port {port}: {source}"),
        }
    }
}

impl std::error::Error for StartError {}

/// A server with its database open and both listeners bound, not yet
/// accepting requests.
pub struct Server {
    device: TcpListener,
    panel: TcpListener,
    pool: SqlitePool,
    fingerprint_header: HeaderName,
    retention: Duration,
    zone: Zone,
    clock: Clock,
    purges: watch::Sender<u64>,
}

impl Server {
    /// Opens the database and binds both listeners on the loopback
    /// interface. The server is only ever reached through the tunnel, so
    /// it never listens on another interface.
    pub async fn bind(config: &Config) -> Result<Self, StartError> {
        let pool = open_database(&config.database_path).await?;
        let device = listen(config.device_port).await?;
        let panel = listen(config.panel_port).await?;
        Ok(Self {
            device,
            panel,
            pool,
            fingerprint_header: config.fingerprint_header.clone(),
            retention: config.retention,
            zone: config.timezone.clone(),
            clock: Clock::system(),
            purges: watch::channel(0).0,
        })
    }

    /// Replaces the time source of the purge, the lock schedules and the
    /// handlers; used by tests.
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// The number of finished purges, failed ones included.
    pub fn purges(&self) -> watch::Receiver<u64> {
        self.purges.subscribe()
    }

    pub fn device_addr(&self) -> SocketAddr {
        self.device
            .local_addr()
            .expect("bound listener has an address")
    }

    pub fn panel_addr(&self) -> SocketAddr {
        self.panel
            .local_addr()
            .expect("bound listener has an address")
    }

    /// Serves both listeners until `shutdown` completes, then lets
    /// in-flight requests finish, closes the command connections and closes
    /// the database.
    pub async fn run(
        self,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> std::io::Result<()> {
        let Routers {
            device,
            panel,
            connections,
        } = routers_with(
            self.pool.clone(),
            self.fingerprint_header,
            KeepAlive::default(),
            self.clock.clone(),
            self.zone.clone(),
        );
        let (stop, stopped) = watch::channel(());
        let closer = connections.clone();
        tokio::spawn(async move {
            shutdown.await;
            drop(stop);
            // The graceful shutdown does not track upgraded connections.
            closer.close_all().await;
        });

        // Purge before either listener accepts: pending connections wait in
        // the backlog.
        let started = self.clock.now_ms();
        purge_once(&self.pool, started, self.retention, &self.purges).await;
        // Slot changes missed while stopped, also before accepting.
        lock::tick(&self.pool, &self.clock, &self.zone, &connections).await;
        let ticking = tokio::spawn(lock::tick_periodically(
            self.pool.clone(),
            self.clock.clone(),
            self.zone,
            connections.clone(),
            started,
            stopped.clone(),
        ));
        // Activations that ended while stopped, also before accepting.
        anti_theft::tick(&self.pool, &self.clock, &connections).await;
        let expiring = tokio::spawn(anti_theft::tick_periodically(
            self.pool.clone(),
            self.clock.clone(),
            connections.clone(),
            started,
            stopped.clone(),
        ));
        let purging = tokio::spawn(purge_periodically(
            self.pool.clone(),
            self.clock,
            self.retention,
            self.purges,
            started,
            stopped.clone(),
        ));

        let device = serve(self.device, device, stopped.clone());
        let panel = serve(self.panel, panel, stopped);
        let result = tokio::try_join!(device, panel).map(|_| ());
        connections.close_all().await;
        let _ = purging.await;
        let _ = ticking.await;
        let _ = expiring.await;
        self.pool.close().await;
        result
    }
}

/// Purges every `PURGE_INTERVAL` of the clock after the purge at `last`,
/// until the server stops.
async fn purge_periodically(
    pool: SqlitePool,
    clock: Clock,
    retention: Duration,
    purges: watch::Sender<u64>,
    mut last: i64,
    mut stopped: watch::Receiver<()>,
) {
    let interval = i64::try_from(retention::PURGE_INTERVAL.as_millis()).unwrap_or(i64::MAX);
    loop {
        tokio::select! {
            _ = stopped.changed() => break,
            _ = clock.sleep_until(last.saturating_add(interval)) => {}
        }
        let now = clock.now_ms();
        purge_once(&pool, now, retention, &purges).await;
        last = now;
    }
}

/// Runs one purge; a failure is logged and left to the next purge.
async fn purge_once(
    pool: &SqlitePool,
    now_ms: i64,
    retention: Duration,
    purges: &watch::Sender<u64>,
) {
    if let Err(error) = retention::purge(pool, now_ms, retention).await {
        eprintln!("atalaya-server: retention purge failed: {error}");
    }
    purges.send_modify(|count| *count += 1);
}

async fn listen(port: u16) -> Result<TcpListener, StartError> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|source| StartError::Bind { port, source })
}

async fn serve(
    listener: TcpListener,
    router: Router,
    mut stopped: watch::Receiver<()>,
) -> std::io::Result<()> {
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            // Resolves when the sender is dropped.
            let _ = stopped.changed().await;
        })
        .await
}

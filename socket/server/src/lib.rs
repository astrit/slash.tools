// Slash Socket's runtime: give it a manifest and it serves those fields.
//
//   GET  /             what this socket is (name, fields, auth) — public
//   GET  /health       "ok", for platform health checks
//   GET  /live         the WebSocket pages connect to (conn.rs)
//   GET  /client.js    the browser client, as an ES module
//   GET  /socket.d.ts  its types
//   GET  /types.d.ts   this manifest's fields as TypeScript
//   GET  /admin/snapshot   everything, for the owner          (Bearer admin key)
//   POST /admin/op         write as the owner, kick, ban      (Bearer admin key)
//   PUT  /admin/manifest   switch to another manifest         (Bearer admin key)
//
// Slash Socket embeds it to serve from your Mac (the admin side is called
// in-process there); `slash-socket-server` (main.rs) runs it on its own.

pub mod manifest;
pub mod shape;
pub mod token;

mod conn;
mod hub;
mod types;

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, State, WebSocketUpgrade};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::{json, Value};

pub use hub::now_ms;
pub use manifest::Manifest;

use hub::{Hub, Request, Who, MESSAGE_BYTES_MAX};

/// The starter manifest: presence, a cursor stream and a chat list.
pub const STARTER: &str = include_str!("../templates/starter.json");
/// The browser client (socket/client in this repo), served at /client.js.
pub const CLIENT_JS: &str = include_str!("../../client/socket.js");
pub const CLIENT_DTS: &str = include_str!("../../client/socket.d.ts");

pub fn starter() -> Manifest {
    Manifest::parse(STARTER).expect("the starter manifest is valid")
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    /// Bearer key for /admin/*. None turns the admin API off.
    pub admin_key: Option<String>,
    /// Secret visitor tokens are signed with (manifest `auth.tokens`).
    pub token_secret: Option<String>,
    /// Where field data (`<name>.json`) and a pushed manifest are kept.
    /// None keeps everything in memory.
    pub data_dir: Option<PathBuf>,
    /// Behind a proxy (Fly, Render, Caddy…): read the client IP from
    /// X-Forwarded-For. Off when clients connect directly.
    pub trust_proxy: bool,
    /// Used when the manifest lists no origins. Empty lets any page in.
    pub default_origins: Vec<String>,
    /// Used when the manifest sets no limit. 0 = no cap.
    pub default_connections: u32,
    /// New connections per IP per minute, when the manifest sets none. 0 = off.
    pub default_connections_per_minute: u32,
    /// The manifest comes from outside (SOCKET_MANIFEST): PUT /admin/manifest is refused.
    pub manifest_pinned: bool,
}

#[derive(Default)]
struct Guard {
    banned: HashSet<String>,
    recent: HashMap<String, Vec<Instant>>,
}

pub struct Shared {
    config: RwLock<Config>,
    hub: Mutex<Hub>,
    guard: Mutex<Guard>,
    persisting: AtomicBool,
}

impl Shared {
    pub(crate) fn config(&self) -> Config {
        self.config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn guard(&self) -> MutexGuard<'_, Guard> {
        self.guard.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn manifest(&self) -> Arc<Manifest> {
        self.hub().manifest.clone()
    }

    fn data_file(&self, name: &str) -> Option<PathBuf> {
        self.config().data_dir.map(|dir| dir.join(format!("{}.json", name)))
    }

    fn read_data(&self, name: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.data_file(name)?).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes the stored fields when they changed.
    fn save(&self, force: bool) {
        let (name, data) = {
            let mut hub = self.hub();
            if !hub.dirty && !force {
                return;
            }
            hub.dirty = false;
            (hub.manifest.name.clone(), hub.saved())
        };
        let Some(path) = self.data_file(&name) else { return };
        if let Err(e) = write_atomic(&path, &data.to_string()) {
            eprintln!("[socket] couldn't save {}: {}", path.display(), e);
            self.hub().dirty = true;
        }
    }

    /// Lets a connection in, or answers why not.
    fn admit(&self, ip: &str, manifest: &Manifest, config: &Config) -> Result<(), Response> {
        let mut guard = self.guard();
        if guard.banned.contains(ip) {
            return Err((StatusCode::FORBIDDEN, "banned").into_response());
        }
        let cap = manifest.limits.connections.unwrap_or(config.default_connections);
        if cap > 0 && self.hub().connection_count() >= cap as usize {
            return Err((StatusCode::SERVICE_UNAVAILABLE, "this socket is full").into_response());
        }
        let per_minute = manifest
            .limits
            .connections_per_minute
            .unwrap_or(config.default_connections_per_minute);
        if per_minute > 0 {
            let now = Instant::now();
            let window = Duration::from_secs(60);
            // Forget quiet IPs now and then so the map can't grow without end.
            if guard.recent.len() > 10_000 {
                guard.recent.retain(|_, times| times.last().is_some_and(|t| now.duration_since(*t) < window));
            }
            let times = guard.recent.entry(ip.to_string()).or_default();
            times.retain(|t| now.duration_since(*t) < window);
            if times.len() as u32 >= per_minute {
                return Err((StatusCode::TOO_MANY_REQUESTS, "too many connections, slow down").into_response());
            }
            times.push(now);
        }
        Ok(())
    }
}

fn write_atomic(path: &std::path::Path, data: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// A running socket. Cheap to clone; every clone is the same socket.
#[derive(Clone)]
pub struct Runtime(Arc<Shared>);

impl Runtime {
    /// Starts from `manifest`, with the data saved for it (if any).
    pub fn new(manifest: Manifest, config: Config) -> Runtime {
        let shared = Shared {
            config: RwLock::new(config),
            hub: Mutex::new(Hub::new(manifest)),
            guard: Mutex::new(Guard::default()),
            persisting: AtomicBool::new(false),
        };
        let name = shared.manifest().name.clone();
        if let Some(saved) = shared.read_data(&name) {
            shared.hub().restore(&saved);
        }
        Runtime(Arc::new(shared))
    }

    pub fn manifest(&self) -> Arc<Manifest> {
        self.0.manifest()
    }

    pub fn config(&self) -> Config {
        self.0.config()
    }

    /// Changes limits, origins or secrets. Open connections keep going.
    pub fn update_config(&self, change: impl FnOnce(&mut Config)) {
        let mut config = self.0.config.write().unwrap_or_else(|e| e.into_inner());
        change(&mut config);
    }

    /// Switches manifests. Fields that kept their name and type keep their
    /// data; a different `name` is a different socket, with its own data.
    /// Every page reconnects.
    pub fn set_manifest(&self, manifest: Manifest) {
        let renamed = self.0.manifest().name != manifest.name;
        if renamed {
            self.0.save(true);
            let saved = self.0.read_data(&manifest.name);
            let mut hub = self.0.hub();
            hub.close_all(4000, "manifest changed");
            let started_at = hub.started_at;
            *hub = Hub::new(manifest);
            hub.started_at = started_at;
            if let Some(saved) = saved {
                hub.restore(&saved);
            }
        } else {
            self.0.hub().swap(manifest);
        }
        self.0.save(true);
        let config = self.0.config();
        if let (Some(dir), false) = (config.data_dir, config.manifest_pinned) {
            let raw = self.0.manifest().raw.clone();
            let text = serde_json::to_string_pretty(&raw).unwrap_or_default();
            if let Err(e) = write_atomic(&dir.join("manifest.json"), &text) {
                eprintln!("[socket] couldn't save the manifest: {}", e);
            }
        }
    }

    /// Everything the owner sees: manifest, connections, every field's state.
    pub fn snapshot(&self) -> Value {
        let mut snapshot = self.0.hub().snapshot();
        let mut banned: Vec<String> = self.0.guard().banned.iter().cloned().collect();
        banned.sort();
        if let Some(map) = snapshot.as_object_mut() {
            map.insert("banned".into(), banned.into());
        }
        snapshot
    }

    /// A write as the owner, or `kick` — the same body as POST /admin/op.
    pub fn admin(&self, body: &Value) -> Result<Value, (&'static str, String)> {
        match body.get("op").and_then(Value::as_str) {
            Some("kick") => {
                let id = body.get("id").and_then(Value::as_str).ok_or(("invalid", "Send the connection's id.".to_string()))?;
                let ban = body.get("ban").and_then(Value::as_bool).unwrap_or(false);
                let ip = self.kick(id, ban).ok_or(("gone", "That connection has already closed.".to_string()))?;
                Ok(json!({ "ok": true, "ip": ip }))
            }
            Some("ban") | Some("unban") => {
                let ip = body.get("ip").and_then(Value::as_str).ok_or(("invalid", "Send the ip.".to_string()))?;
                if body["op"] == "ban" {
                    self.ban(ip);
                } else {
                    self.unban(ip);
                }
                Ok(json!({ "ok": true }))
            }
            _ => {
                let request = Request::from(body).map_err(|e| (e.code, e.message))?;
                self.0.hub().apply(Who::Owner, &request).map_err(|e| (e.code, e.message))?;
                Ok(json!({ "ok": true }))
            }
        }
    }

    /// Closes a connection; with `ban`, its IP can't come back. Answers its IP.
    pub fn kick(&self, id: &str, ban: bool) -> Option<Option<String>> {
        let ip = self.0.hub().remove(id, Some((4003, "removed by the owner")))?;
        if let (true, Some(ip)) = (ban, &ip) {
            self.ban(ip);
        }
        Some(ip)
    }

    /// Bans an IP and closes whatever it has open.
    pub fn ban(&self, ip: &str) {
        self.0.guard().banned.insert(ip.to_string());
        let mut hub = self.0.hub();
        for id in hub.ids_from_ip(ip) {
            hub.remove(&id, Some((4003, "banned")));
        }
    }

    pub fn unban(&self, ip: &str) {
        self.0.guard().banned.remove(ip);
    }

    pub fn set_banned(&self, ips: impl IntoIterator<Item = String>) {
        self.0.guard().banned = ips.into_iter().collect();
    }

    /// Closes every page's connection (the server is stopping).
    pub fn close_all(&self) {
        self.0.hub().close_all(1001, "server stopping");
    }

    /// Saves now, e.g. on shutdown.
    pub fn flush(&self) {
        self.0.save(false);
    }

    /// Saves changed data every two seconds. Call once inside a Tokio runtime;
    /// later calls do nothing.
    pub fn start_persisting(&self) {
        if self.0.config().data_dir.is_none() || self.0.persisting.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = self.0.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(2));
            loop {
                tick.tick().await;
                shared.save(false);
            }
        });
    }

    /// The routes. Serve with `into_make_service_with_connect_info::<SocketAddr>()`,
    /// under a CORS layer that lets pages GET /client.js and /types.d.ts.
    pub fn router(&self) -> Router {
        Router::new()
            .route("/", get(info))
            .route("/health", get(|| async { "ok" }))
            .route("/live", get(live))
            .route("/client.js", get(client_js))
            .route("/socket.d.ts", get(client_dts))
            .route("/types.d.ts", get(types_dts))
            .route("/admin/snapshot", get(admin_snapshot))
            .route("/admin/op", post(admin_op))
            .route("/admin/manifest", put(admin_manifest))
            .with_state(self.0.clone())
    }
}

// ── Public routes ───────────────────────────────────────────────────────────

fn client_ip(headers: &HeaderMap, addr: SocketAddr, trust_proxy: bool) -> String {
    if trust_proxy {
        let forwarded = headers
            .get("fly-client-ip")
            .or_else(|| headers.get("x-real-ip"))
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .or_else(|| {
                headers
                    .get("x-forwarded-for")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.split(',').next())
                    .map(str::trim)
            })
            .filter(|ip| ip.parse::<std::net::IpAddr>().is_ok());
        if let Some(ip) = forwarded {
            return ip.to_string();
        }
    }
    addr.ip().to_string()
}

async fn info(State(shared): State<Arc<Shared>>) -> Json<Value> {
    let manifest = shared.manifest();
    let fields: serde_json::Map<String, Value> = manifest
        .fields
        .iter()
        .map(|f| (f.name.clone(), manifest::field_summary(f)))
        .collect();
    Json(json!({
        "name": manifest.name,
        "title": manifest.title,
        "description": manifest.description,
        "version": env!("CARGO_PKG_VERSION"),
        "auth": { "anonymous": manifest.auth.anonymous, "tokens": manifest.auth.tokens },
        "fields": fields,
        "live": "/live",
        "client": "/client.js",
        "types": "/types.d.ts",
    }))
}

async fn live(
    ws: WebSocketUpgrade,
    State(shared): State<Arc<Shared>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let config = shared.config();
    let manifest = shared.manifest();
    let ip = client_ip(&headers, addr, config.trust_proxy);
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .and_then(manifest::normalize_origin);

    let allowed: Vec<String> = if manifest.origins.is_empty() {
        config.default_origins.iter().filter_map(|o| manifest::normalize_origin(o)).collect()
    } else {
        manifest.origins.clone()
    };
    if !allowed.is_empty() && !origin.as_ref().is_some_and(|o| allowed.contains(o)) {
        return (StatusCode::FORBIDDEN, "this page's origin isn't allowed").into_response();
    }
    if let Err(response) = shared.admit(&ip, &manifest, &config) {
        return response;
    }

    ws.max_message_size(MESSAGE_BYTES_MAX * 2)
        .on_upgrade(move |socket| conn::run(socket, shared, conn::Peer { ip: Some(ip), origin }))
}

fn text_file(content_type: &'static str, body: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        body,
    )
        .into_response()
}

async fn client_js() -> Response {
    text_file("text/javascript; charset=utf-8", CLIENT_JS.to_string())
}

async fn client_dts() -> Response {
    text_file("application/typescript; charset=utf-8", CLIENT_DTS.to_string())
}

async fn types_dts(State(shared): State<Arc<Shared>>) -> Response {
    text_file("application/typescript; charset=utf-8", types::typescript(&shared.manifest()))
}

// ── Admin routes ────────────────────────────────────────────────────────────

fn admin_error(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(json!({ "error": message, "code": code }))).into_response()
}

fn authorize(shared: &Shared, headers: &HeaderMap) -> Result<(), Response> {
    let Some(key) = shared.config().admin_key.filter(|k| !k.is_empty()) else {
        return Err(admin_error(StatusCode::NOT_FOUND, "off", "The admin API is off (no SOCKET_ADMIN_KEY)."));
    };
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if token::same(given.trim(), &key) {
        Ok(())
    } else {
        Err(admin_error(StatusCode::UNAUTHORIZED, "unauthorized", "Wrong admin key."))
    }
}

async fn admin_snapshot(State(shared): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize(&shared, &headers) {
        return response;
    }
    Json(Runtime(shared).snapshot()).into_response()
}

async fn admin_op(State(shared): State<Arc<Shared>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    if let Err(response) = authorize(&shared, &headers) {
        return response;
    }
    match Runtime(shared).admin(&body) {
        Ok(result) => Json(result).into_response(),
        Err((code, message)) => {
            let status = match code {
                "unknown-field" | "gone" => StatusCode::NOT_FOUND,
                "forbidden" => StatusCode::FORBIDDEN,
                _ => StatusCode::BAD_REQUEST,
            };
            admin_error(status, code, &message)
        }
    }
}

async fn admin_manifest(State(shared): State<Arc<Shared>>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    if let Err(response) = authorize(&shared, &headers) {
        return response;
    }
    if shared.config().manifest_pinned {
        return admin_error(
            StatusCode::CONFLICT,
            "pinned",
            "This server's manifest comes from SOCKET_MANIFEST. Change it there and restart.",
        );
    }
    match Manifest::from_value(body) {
        Ok(manifest) => {
            let runtime = Runtime(shared);
            runtime.set_manifest(manifest);
            Json(json!({ "ok": true, "name": runtime.manifest().name })).into_response()
        }
        Err(errors) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "That manifest isn't valid.", "code": "invalid", "errors": errors })),
        )
            .into_response(),
    }
}

// slash-socket-server: the Slash Socket runtime on its own, for any host that
// runs a container or a binary and keeps a WebSocket open (Fly, Railway,
// Render, a VPS — not serverless functions).
//
//   PORT                 port to listen on (8080)
//   SOCKET_ADMIN_KEY     bearer key for /admin/* — the Slash Socket app and your
//                        backend use it. Without one the admin API is off.
//   SOCKET_MANIFEST      the manifest: inline JSON or a path to a file. When set
//                        it's pinned; leave it out to push manifests from Slash
//                        Socket instead (kept in SOCKET_DATA_DIR/manifest.json).
//   SOCKET_TOKEN_SECRET  secret your backend signs visitor tokens with
//                        (manifest `auth.tokens`)
//   SOCKET_DATA_DIR      where field data is kept (./data); mount a volume here
//   SOCKET_ORIGINS       comma-separated page origins, when the manifest lists none
//   SOCKET_TRUST_PROXY   read the client IP from X-Forwarded-For (1); set 0 when
//                        clients reach the server directly

use std::net::SocketAddr;
use std::path::PathBuf;

use slash_socket_runtime::{Config, Manifest, Runtime};

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn load_manifest(data_dir: &PathBuf) -> Result<(Manifest, bool), String> {
    if let Some(source) = env("SOCKET_MANIFEST") {
        let text = if source.starts_with('{') {
            source
        } else {
            std::fs::read_to_string(&source).map_err(|e| format!("can't read SOCKET_MANIFEST ({}): {}", source, e))?
        };
        let manifest = Manifest::parse(&text).map_err(|errors| format!("SOCKET_MANIFEST:\n  {}", errors.join("\n  ")))?;
        return Ok((manifest, true));
    }
    let pushed = data_dir.join("manifest.json");
    if let Ok(text) = std::fs::read_to_string(&pushed) {
        match Manifest::parse(&text) {
            Ok(manifest) => return Ok((manifest, false)),
            Err(errors) => eprintln!("[socket] ignoring {}: {}", pushed.display(), errors.join("; ")),
        }
    }
    Ok((slash_socket_runtime::starter(), false))
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = env("PORT").and_then(|p| p.parse().ok()).unwrap_or(8080);
    let data_dir = PathBuf::from(env("SOCKET_DATA_DIR").unwrap_or_else(|| "./data".into()));

    let (manifest, pinned) = match load_manifest(&data_dir) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("[socket] {}", e);
            std::process::exit(1);
        }
    };

    let admin_key = env("SOCKET_ADMIN_KEY");
    if admin_key.is_none() {
        eprintln!("[socket] SOCKET_ADMIN_KEY isn't set: the admin API is off and Slash Socket can't manage this server.");
    } else if admin_key.as_deref().is_some_and(|k| k.len() < 24) {
        eprintln!("[socket] SOCKET_ADMIN_KEY is short — use at least 24 random characters (openssl rand -hex 24).");
    }
    let token_secret = env("SOCKET_TOKEN_SECRET");
    if manifest.auth.tokens && token_secret.is_none() {
        eprintln!("[socket] the manifest accepts tokens but SOCKET_TOKEN_SECRET isn't set, so every token is refused.");
    }

    let config = Config {
        admin_key,
        token_secret,
        data_dir: Some(data_dir.clone()),
        trust_proxy: env("SOCKET_TRUST_PROXY").map(|v| v != "0" && v != "false").unwrap_or(true),
        default_origins: env("SOCKET_ORIGINS")
            .map(|list| list.split(',').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect())
            .unwrap_or_default(),
        default_connections: 0,
        default_connections_per_minute: 60,
        manifest_pinned: pinned,
    };

    let name = manifest.name.clone();
    let fields = manifest.fields.len();
    let runtime = Runtime::new(manifest, config);
    runtime.start_persisting();

    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("[socket] can't listen on port {}: {}", port, e);
            std::process::exit(1);
        }
    };
    println!(
        "[socket] \"{}\" ({} fields) on :{} — data in {}{}",
        name,
        fields,
        port,
        data_dir.display(),
        if pinned { ", manifest pinned by SOCKET_MANIFEST" } else { "" }
    );

    let app = runtime.router().layer(
        tower_http::cors::CorsLayer::new()
            .allow_origin(tower_http::cors::Any)
            .allow_methods([axum::http::Method::GET]),
    );
    let served = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await;

    runtime.close_all();
    runtime.flush();
    if let Err(e) = served {
        eprintln!("[socket] server error: {}", e);
        std::process::exit(1);
    }
}

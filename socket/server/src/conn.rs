// One page's WebSocket at /live.
//
// The page's first message is a hello; the server answers with a welcome
// holding every field it can read. After that the page sends writes and the
// server pushes changes. Every frame is one JSON object with an `op`:
//
//   page → server   hello · set · incr · push · put · drop · send · ping
//   server → page   welcome · value · counter · push · remove · reset · put ·
//                   drop · stream · join · member · leave · gone · ack ·
//                   error · pong
//
// Close codes: 4000 the manifest changed (reconnect), 4001 sign-in required
// or the token was refused, 4003 removed by the owner, 4008 no hello in time,
// 4009 a frame over the size limit.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::hub::{now_ms, Author, Conn, Out, Request, Who, COLORS, MESSAGE_BYTES_MAX, QUEUE};
use crate::{token, Shared};

const HELLO_WITHIN: Duration = Duration::from_secs(10);
const PING_EVERY: Duration = Duration::from_secs(25);
/// No frame (not even a pong) for this long and the connection is dead.
const IDLE_LIMIT: Duration = Duration::from_secs(70);
const NAME_MAX: usize = 40;
const AVATAR_MAX: usize = 512;

pub struct Peer {
    pub ip: Option<String>,
    pub origin: Option<String>,
}

fn random_id() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 6];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn color_for(id: &str) -> String {
    let hash = id.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    COLORS[hash % COLORS.len()].to_string()
}

fn is_hex_color(s: &str) -> bool {
    s.strip_prefix('#')
        .is_some_and(|hex| matches!(hex.len(), 3 | 6) && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

fn clean_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    (!name.is_empty()).then_some(name)
}

fn clean_avatar(avatar: &str) -> Option<String> {
    (avatar.len() <= AVATAR_MAX && (avatar.starts_with("https://") || avatar.starts_with("http://")))
        .then(|| avatar.to_string())
}

async fn send_json(socket: &mut WebSocket, value: &Value) -> bool {
    socket.send(Message::Text(value.to_string().into())).await.is_ok()
}

async fn close(socket: &mut WebSocket, code: u16, reason: &str) {
    let frame = CloseFrame { code, reason: reason.to_string().into() };
    let _ = socket.send(Message::Close(Some(frame))).await;
}

/// Who the hello says this is — checked against the manifest's auth.
fn identify(shared: &Shared, id: &str, hello: &Value) -> Result<Author, (u16, String)> {
    let manifest = shared.manifest();
    let field = |key: &str| hello.get(key).and_then(Value::as_str);

    let claims = match field("token") {
        Some(token) if manifest.auth.tokens => {
            let secret = shared.config().token_secret.ok_or((
                4001,
                "This server has no token secret, so it can't check tokens.".to_string(),
            ))?;
            Some(token::verify(token, &secret).map_err(|e| (4001, format!("Token refused: {}", e)))?)
        }
        _ => None,
    };
    if claims.is_none() && !manifest.auth.anonymous {
        return Err((4001, "Sign-in required: send a token in hello.".into()));
    }

    let visitor = match &claims {
        Some(c) => format!("user:{}", c.sub),
        None => match field("visitor") {
            Some(v) if (8..=64).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => {
                format!("anon:{}", v)
            }
            _ => format!("conn:{}", id),
        },
    };
    let name = claims
        .as_ref()
        .and_then(|c| c.name.clone())
        .or_else(|| field("name").and_then(clean_name))
        .unwrap_or_else(|| format!("Guest {}", &id[..4]));
    let avatar = claims
        .as_ref()
        .and_then(|c| c.avatar.clone())
        .or_else(|| field("avatar").and_then(clean_avatar));
    let color = field("color")
        .filter(|c| is_hex_color(c))
        .map(str::to_string)
        .unwrap_or_else(|| color_for(&visitor));

    Ok(Author { id: id.to_string(), visitor, name, color, avatar, signed_in: claims.is_some() })
}

/// Waits for the hello; None when the page left or never said it.
async fn hello(socket: &mut WebSocket) -> Option<Result<Value, &'static str>> {
    let deadline = tokio::time::sleep(HELLO_WITHIN);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => return Some(Err("no hello")),
            message = socket.recv() => match message? {
                Ok(Message::Text(text)) => {
                    if text.as_str().len() > MESSAGE_BYTES_MAX {
                        return Some(Err("too big"));
                    }
                    let value: Value = serde_json::from_str(text.as_str()).ok()?;
                    return if value.get("op").and_then(Value::as_str) == Some("hello") {
                        Some(Ok(value))
                    } else {
                        Some(Err("no hello"))
                    };
                }
                Ok(Message::Ping(_) | Message::Pong(_)) => continue,
                _ => return None,
            }
        }
    }
}

pub async fn run(mut socket: WebSocket, shared: Arc<Shared>, peer: Peer) {
    let hello = match hello(&mut socket).await {
        Some(Ok(hello)) => hello,
        Some(Err("too big")) => return close(&mut socket, 4009, "frame too big").await,
        Some(Err(_)) => return close(&mut socket, 4008, "send hello first").await,
        None => return,
    };

    let id = random_id();
    let author = match identify(&shared, &id, &hello) {
        Ok(author) => author,
        Err((code, reason)) => {
            let _ = send_json(&mut socket, &json!({ "op": "error", "code": "auth", "message": reason })).await;
            return close(&mut socket, code, "auth").await;
        }
    };

    let (tx, mut rx) = mpsc::channel::<Out>(QUEUE);
    let welcome = shared.hub().join(Conn::new(author, peer.ip, peer.origin, tx));
    if !send_json(&mut socket, &welcome).await {
        shared.hub().leave(&id);
        return;
    }

    let mut ping = tokio::time::interval(PING_EVERY);
    ping.tick().await;
    let mut heard = Instant::now();

    loop {
        tokio::select! {
            out = rx.recv() => match out {
                Some(Out::Text(text)) => {
                    if socket.send(Message::Text(text.to_string().into())).await.is_err() {
                        break;
                    }
                }
                Some(Out::Close(code, reason)) => {
                    close(&mut socket, code, &reason).await;
                    break;
                }
                // The hub let go of this connection (too slow, kicked, closed).
                None => {
                    close(&mut socket, 4000, "reconnect").await;
                    break;
                }
            },
            message = socket.recv() => {
                heard = Instant::now();
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if text.as_str().len() > MESSAGE_BYTES_MAX {
                            close(&mut socket, 4009, "frame too big").await;
                            break;
                        }
                        if let Some(reply) = handle(&shared, &id, text.as_str()) {
                            if !send_json(&mut socket, &reply).await {
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Binary(_))) => {
                        let reply = json!({ "op": "error", "code": "bad-request", "message": "Send JSON text frames." });
                        if !send_json(&mut socket, &reply).await {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                }
            },
            _ = ping.tick() => {
                if heard.elapsed() > IDLE_LIMIT {
                    break;
                }
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
        }
    }

    shared.hub().leave(&id);
}

/// One frame from the page; answers what goes straight back to it, if anything.
fn handle(shared: &Shared, id: &str, text: &str) -> Option<Value> {
    let message: Value = match serde_json::from_str(text) {
        Ok(Value::Object(map)) => Value::Object(map),
        _ => return Some(json!({ "op": "error", "code": "bad-request", "message": "Frames are JSON objects." })),
    };
    let reference = message.get("ref").cloned().filter(|r| r.is_number() || r.is_string());

    if message.get("op").and_then(Value::as_str) == Some("ping") {
        return Some(json!({ "op": "pong", "at": now_ms() }));
    }

    let result = Request::from(&message).and_then(|req| shared.hub().apply(Who::Conn(id), &req));
    match (result, reference) {
        (Ok(()), Some(reference)) => Some(json!({ "op": "ack", "ref": reference })),
        (Ok(()), None) => None,
        (Err(e), reference) => Some(json!({ "op": "error", "ref": reference, "code": e.code, "message": e.message })),
    }
}

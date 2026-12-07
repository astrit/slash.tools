// The hub: every field's state and every open connection, behind one lock.
// Writes are checked (access, rate, shape), applied and broadcast while the
// lock is held, so everyone sees changes in the same order. Nothing in here
// awaits — sends go into each connection's bounded queue, and a connection
// that can't keep up with stored-field updates is dropped (it reconnects and
// gets a fresh welcome) rather than slowing everyone down.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tokio::sync::mpsc;

use crate::manifest::{field_summary, Access, Field, Kind, Manifest};

/// The largest frame a client may send.
pub const MESSAGE_BYTES_MAX: usize = 16 * 1024;
/// The largest value a field without a shape accepts.
const LOOSE_VALUE_BYTES_MAX: usize = 4 * 1024;
/// A counter with `perVisitor` remembers this many visitors at most.
const VISITORS_MAX: usize = 100_000;
/// Each connection's outgoing queue.
pub const QUEUE: usize = 512;

pub const COLORS: &[&str] = &[
    "#01E6CA", "#0584FF", "#44BEC7", "#FFC300", "#7745FF", "#FF5CA2", "#BDE161", "#F9E561", "#4361EE",
];

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Whole numbers go out as integers, not 3.0.
fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        Value::from(n as i64)
    } else {
        Value::from(n)
    }
}

pub enum Out {
    Text(Arc<str>),
    Close(u16, String),
}

/// Who wrote something, as everyone else sees it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    /// The connection id ("owner" for the owner).
    pub id: String,
    /// Stable across reconnects: "user:<sub>" for a token, "anon:<id>" for a
    /// page's own visitor id, else the connection.
    pub visitor: String,
    pub name: String,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    pub signed_in: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub at: u64,
    pub by: Author,
    pub value: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub at: u64,
    pub by: Author,
    pub value: Value,
}

pub enum FieldState {
    Value(Value),
    Counter { value: f64, by_visitor: HashMap<String, f64> },
    List { items: VecDeque<Item>, next: u64 },
    Map(HashMap<String, Entry>),
    Stream,
    Presence,
}

impl FieldState {
    fn fresh(field: &Field) -> FieldState {
        match field.kind {
            Kind::Value => FieldState::Value(field.initial.clone()),
            Kind::Counter => FieldState::Counter {
                value: field.initial.as_f64().unwrap_or(0.0),
                by_visitor: HashMap::new(),
            },
            Kind::List => FieldState::List { items: VecDeque::new(), next: 1 },
            Kind::Map => FieldState::Map(HashMap::new()),
            Kind::Stream => FieldState::Stream,
            Kind::Presence => FieldState::Presence,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            FieldState::Value(_) => Kind::Value,
            FieldState::Counter { .. } => Kind::Counter,
            FieldState::List { .. } => Kind::List,
            FieldState::Map(_) => Kind::Map,
            FieldState::Stream => Kind::Stream,
            FieldState::Presence => Kind::Presence,
        }
    }

    /// Fits kept state into a changed field definition.
    fn refit(&mut self, field: &Field) {
        match self {
            FieldState::Counter { value, .. } => *value = clamp(*value, field),
            FieldState::List { items, .. } => {
                while items.len() > field.keep {
                    items.pop_front();
                }
            }
            FieldState::Map(entries) => {
                while entries.len() > field.keep {
                    if let Some(oldest) = oldest_key(entries) {
                        entries.remove(&oldest);
                    }
                }
            }
            FieldState::Value(value) => {
                if let Some(shape) = &field.shape {
                    if !value.is_null() && shape.check(value).is_err() {
                        *value = field.initial.clone();
                    }
                }
            }
            _ => {}
        }
    }
}

fn clamp(n: f64, field: &Field) -> f64 {
    let n = field.min.map_or(n, |lo| n.max(lo));
    field.max.map_or(n, |hi| n.min(hi))
}

fn oldest_key(entries: &HashMap<String, Entry>) -> Option<String> {
    entries.iter().min_by_key(|(_, e)| e.at).map(|(k, _)| k.clone())
}

struct Bucket {
    tokens: f64,
    at: Instant,
}

pub struct Conn {
    pub author: Author,
    pub ip: Option<String>,
    pub origin: Option<String>,
    pub connected_at: u64,
    tx: mpsc::Sender<Out>,
    presence: Value,
    buckets: HashMap<String, Bucket>,
}

impl Conn {
    pub fn new(author: Author, ip: Option<String>, origin: Option<String>, tx: mpsc::Sender<Out>) -> Conn {
        Conn { author, ip, origin, connected_at: now_ms(), tx, presence: Value::Null, buckets: HashMap::new() }
    }

    /// A write against the field's rate; false when the bucket is empty.
    fn take(&mut self, field: &Field) -> bool {
        let capacity = (field.rate * 2.0).max(1.0);
        let now = Instant::now();
        let bucket = self
            .buckets
            .entry(field.name.clone())
            .or_insert(Bucket { tokens: capacity, at: now });
        let elapsed = now.duration_since(bucket.at).as_secs_f64();
        bucket.tokens = (bucket.tokens + elapsed * field.rate).min(capacity);
        bucket.at = now;
        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    fn member(&self) -> Value {
        let mut member = serde_json::to_value(&self.author).unwrap_or_default();
        if let Some(map) = member.as_object_mut() {
            map.insert("state".into(), self.presence.clone());
        }
        member
    }
}

#[derive(Debug)]
pub struct OpError {
    pub code: &'static str,
    pub message: String,
}

fn fail(code: &'static str, message: impl Into<String>) -> OpError {
    OpError { code, message: message.into() }
}

/// One write, from a page or the owner.
pub struct Request {
    pub op: String,
    pub field: Option<String>,
    pub value: Value,
    pub by: Option<f64>,
    /// map: whose entry (owner only).
    pub key: Option<String>,
    /// list: which item (owner only).
    pub id: Option<String>,
}

impl Request {
    pub fn from(message: &Value) -> Result<Request, OpError> {
        let op = message
            .get("op")
            .and_then(Value::as_str)
            .ok_or_else(|| fail("bad-request", "Every message needs an op."))?;
        let text = |key: &str| message.get(key).and_then(Value::as_str).map(str::to_string);
        Ok(Request {
            op: op.to_string(),
            field: text("field"),
            value: message.get("value").cloned().unwrap_or(Value::Null),
            by: match message.get("by") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_f64().ok_or_else(|| fail("invalid", "by must be a number."))?),
            },
            key: text("key"),
            id: text("id"),
        })
    }
}

pub enum Who<'a> {
    Conn(&'a str),
    Owner,
}

fn allowed(access: Access, signed_in: bool) -> bool {
    match access {
        Access::Anyone => true,
        Access::SignedIn => signed_in,
        Access::Owner => false,
    }
}

fn check_value(field: &Field, value: &Value) -> Result<(), OpError> {
    match &field.shape {
        Some(shape) => shape.check(value).map_err(|e| fail("invalid", e)),
        None if value.to_string().len() > LOOSE_VALUE_BYTES_MAX => Err(fail(
            "invalid",
            format!("Values without a shape are capped at {} bytes.", LOOSE_VALUE_BYTES_MAX),
        )),
        None => Ok(()),
    }
}

#[derive(Default)]
pub struct Stats {
    pub messages: u64,
    pub connections_total: u64,
    pub writes: HashMap<String, u64>,
}

pub struct Hub {
    pub manifest: Arc<Manifest>,
    fields: HashMap<String, FieldState>,
    conns: HashMap<String, Conn>,
    pub stats: Stats,
    /// Stored fields changed since the last save.
    pub dirty: bool,
    pub started_at: u64,
}

impl Hub {
    pub fn new(manifest: Manifest) -> Hub {
        let fields = manifest.fields.iter().map(|f| (f.name.clone(), FieldState::fresh(f))).collect();
        Hub {
            manifest: Arc::new(manifest),
            fields,
            conns: HashMap::new(),
            stats: Stats::default(),
            dirty: false,
            started_at: now_ms(),
        }
    }

    pub fn connection_count(&self) -> usize {
        self.conns.len()
    }

    pub fn owner(&self) -> Author {
        Author {
            id: "owner".into(),
            visitor: "owner".into(),
            name: self.manifest.title.clone().unwrap_or_else(|| self.manifest.name.clone()),
            color: "#7745FF".into(),
            avatar: None,
            signed_in: true,
        }
    }

    // ── Sending ─────────────────────────────────────────────────────────────

    /// Sends `message` to every connection that can read `read`, except one.
    /// Volatile messages (streams) are dropped for a full queue; anything else
    /// drops the connection, which reconnects with a fresh welcome.
    fn broadcast(&mut self, read: Access, message: &Value, except: Option<&str>, volatile: bool) {
        let text: Arc<str> = message.to_string().into();
        let mut slow = Vec::new();
        for (id, conn) in &self.conns {
            if except == Some(id.as_str()) || !allowed(read, conn.author.signed_in) {
                continue;
            }
            if let Err(mpsc::error::TrySendError::Full(_)) = conn.tx.try_send(Out::Text(text.clone())) {
                if !volatile {
                    slow.push(id.clone());
                }
            }
        }
        for id in slow {
            self.remove(&id, None);
        }
    }

    fn presence_field(&self) -> Option<Field> {
        self.manifest.fields.iter().find(|f| f.kind == Kind::Presence).cloned()
    }

    // ── Connections ─────────────────────────────────────────────────────────

    /// Adds a connection and answers its welcome.
    pub fn join(&mut self, conn: Conn) -> Value {
        let id = conn.author.id.clone();
        let signed_in = conn.author.signed_in;
        let member = conn.member();
        self.conns.insert(id.clone(), conn);
        self.stats.connections_total += 1;
        if let Some(presence) = self.presence_field() {
            if allowed(presence.write, signed_in) {
                let message = json!({ "op": "join", "field": presence.name, "member": member });
                self.broadcast(presence.read, &message, Some(&id), false);
            }
        }
        self.welcome(&id)
    }

    /// The connection went away (or is being dropped). Tells everyone else.
    pub fn leave(&mut self, id: &str) {
        self.remove(id, None);
    }

    /// Removes a connection, closing it with `close` when given. Answers its IP.
    pub fn remove(&mut self, id: &str, close: Option<(u16, &str)>) -> Option<Option<String>> {
        let conn = self.conns.remove(id)?;
        if let Some((code, reason)) = close {
            let _ = conn.tx.try_send(Out::Close(code, reason.to_string()));
        }
        let ip = conn.ip.clone();
        let was_member = self.presence_field().filter(|p| allowed(p.write, conn.author.signed_in));
        drop(conn);
        if let Some(presence) = was_member {
            let message = json!({ "op": "leave", "field": presence.name, "id": id });
            self.broadcast(presence.read, &message, None, false);
        }
        self.broadcast(Access::Anyone, &json!({ "op": "gone", "id": id }), None, true);
        Some(ip)
    }

    /// Closes every connection, e.g. when the manifest changes.
    pub fn close_all(&mut self, code: u16, reason: &str) {
        for (_, conn) in self.conns.drain() {
            let _ = conn.tx.try_send(Out::Close(code, reason.to_string()));
        }
    }

    pub fn ids_from_ip(&self, ip: &str) -> Vec<String> {
        self.conns
            .iter()
            .filter(|(_, c)| c.ip.as_deref() == Some(ip))
            .map(|(id, _)| id.clone())
            .collect()
    }

    // ── State out ───────────────────────────────────────────────────────────

    fn members(&self, presence: &Field) -> Value {
        let mut members: Vec<&Conn> = self
            .conns
            .values()
            .filter(|c| allowed(presence.write, c.author.signed_in))
            .collect();
        members.sort_by_key(|c| c.connected_at);
        Value::Array(members.into_iter().map(Conn::member).collect())
    }

    fn state_of(&self, field: &Field) -> Value {
        match self.fields.get(&field.name) {
            Some(FieldState::Value(v)) => v.clone(),
            Some(FieldState::Counter { value, .. }) => num(*value),
            Some(FieldState::List { items, .. }) => serde_json::to_value(items).unwrap_or_default(),
            Some(FieldState::Map(entries)) => serde_json::to_value(entries).unwrap_or_default(),
            Some(FieldState::Presence) => self.members(field),
            Some(FieldState::Stream) | None => Value::Null,
        }
    }

    fn describe(&self, field: &Field, with_state: bool) -> Value {
        let mut out = field_summary(field);
        if let Some(map) = out.as_object_mut() {
            if matches!(field.kind, Kind::List | Kind::Map) {
                map.insert("keep".into(), field.keep.into());
            }
            if with_state {
                map.insert("state".into(), self.state_of(field));
            }
        }
        out
    }

    fn welcome(&self, id: &str) -> Value {
        let conn = &self.conns[id];
        let mut fields = Map::new();
        for field in &self.manifest.fields {
            let readable = allowed(field.read, conn.author.signed_in);
            fields.insert(field.name.clone(), self.describe(field, readable));
        }
        json!({
            "op": "welcome",
            "id": id,
            "you": conn.author,
            "server": {
                "name": self.manifest.name,
                "title": self.manifest.title,
                "version": env!("CARGO_PKG_VERSION"),
            },
            "fields": fields,
        })
    }

    /// Everything, for the owner: Slash Socket's Fields tab and `GET /admin/snapshot`.
    pub fn snapshot(&self) -> Value {
        let mut fields = Map::new();
        for field in &self.manifest.fields {
            let mut described = self.describe(field, true);
            if let Some(map) = described.as_object_mut() {
                map.insert("writes".into(), self.stats.writes.get(&field.name).copied().unwrap_or(0).into());
            }
            fields.insert(field.name.clone(), described);
        }
        let mut connections: Vec<&Conn> = self.conns.values().collect();
        connections.sort_by_key(|c| c.connected_at);
        let connections: Vec<Value> = connections
            .into_iter()
            .map(|c| {
                json!({
                    "id": c.author.id,
                    "visitor": c.author.visitor,
                    "name": c.author.name,
                    "color": c.author.color,
                    "avatar": c.author.avatar,
                    "signedIn": c.author.signed_in,
                    "ip": c.ip,
                    "origin": c.origin,
                    "connectedAt": c.connected_at,
                    "presence": c.presence,
                })
            })
            .collect();
        json!({
            "manifest": self.manifest.raw,
            "server": { "version": env!("CARGO_PKG_VERSION"), "startedAt": self.started_at },
            "stats": {
                "connections": self.conns.len(),
                "connectionsTotal": self.stats.connections_total,
                "messages": self.stats.messages,
            },
            "connections": connections,
            "fields": fields,
        })
    }

    // ── Writes ──────────────────────────────────────────────────────────────

    pub fn apply(&mut self, who: Who, req: &Request) -> Result<(), OpError> {
        let manifest = self.manifest.clone();
        let name = req.field.as_deref().ok_or_else(|| fail("bad-request", "Which field? Send field."))?;
        let field = manifest
            .field(name)
            .ok_or_else(|| fail("unknown-field", format!("There's no field called {}.", name)))?;
        let owner = matches!(who, Who::Owner);

        let author = match who {
            Who::Owner => self.owner(),
            Who::Conn(id) => {
                let conn = self.conns.get_mut(id).ok_or_else(|| fail("gone", "This connection has closed."))?;
                if !allowed(field.write, conn.author.signed_in) {
                    let why = match field.write {
                        Access::SignedIn => "Only signed-in visitors can write to this field.",
                        _ => "Only the owner can write to this field.",
                    };
                    return Err(fail("forbidden", why));
                }
                if !conn.take(field) {
                    // A stream drops what's over the rate quietly; it's sent again next frame anyway.
                    if field.kind == Kind::Stream {
                        return Ok(());
                    }
                    return Err(fail("rate", "Slow down — that's over this field's rate."));
                }
                conn.author.clone()
            }
        };

        self.stats.messages += 1;
        *self.stats.writes.entry(field.name.clone()).or_insert(0) += 1;
        let at = now_ms();

        match (field.kind, req.op.as_str()) {
            (Kind::Value, "set") => {
                check_value(field, &req.value)?;
                self.fields.insert(field.name.clone(), FieldState::Value(req.value.clone()));
                self.dirty = true;
                let message = json!({ "op": "value", "field": field.name, "value": req.value });
                self.broadcast(field.read, &message, None, false);
            }

            (Kind::Counter, "incr") => {
                let by = req.by.unwrap_or(1.0);
                if !by.is_finite() || by == 0.0 {
                    return Err(fail("invalid", "by must be a number other than 0."));
                }
                if !owner && by.abs() > 100.0 {
                    return Err(fail("invalid", "by must be between -100 and 100."));
                }
                let Some(FieldState::Counter { value, by_visitor }) = self.fields.get_mut(&field.name) else {
                    return Err(fail("invalid", "This counter has no state."));
                };
                let tracked = field.per_visitor.filter(|_| !owner);
                let mine = by_visitor.get(&author.visitor).copied().unwrap_or(0.0);
                if let Some(cap) = tracked {
                    if !by_visitor.contains_key(&author.visitor) && by_visitor.len() >= VISITORS_MAX {
                        return Err(fail("limit", "This counter has reached its visitor limit."));
                    }
                    if (mine + by).abs() > cap + 1e-9 {
                        return Err(fail("limit", "That's as far as one visitor can move this counter."));
                    }
                }
                let next = clamp(*value + by, field);
                if next == *value {
                    return Ok(());
                }
                if tracked.is_some() {
                    by_visitor.insert(author.visitor.clone(), mine + by);
                }
                *value = next;
                self.dirty = true;
                let message = json!({ "op": "counter", "field": field.name, "value": num(next) });
                self.broadcast(field.read, &message, None, false);
            }

            (Kind::List, "push") => {
                check_value(field, &req.value)?;
                let Some(FieldState::List { items, next }) = self.fields.get_mut(&field.name) else {
                    return Err(fail("invalid", "This list has no state."));
                };
                let item = Item { id: next.to_string(), at, by: author, value: req.value.clone() };
                *next += 1;
                items.push_back(item.clone());
                while items.len() > field.keep {
                    items.pop_front();
                }
                self.dirty = true;
                let message = json!({ "op": "push", "field": field.name, "item": item });
                self.broadcast(field.read, &message, None, false);
            }

            (Kind::Map, "put") => {
                check_value(field, &req.value)?;
                let key = if owner {
                    req.key.clone().filter(|k| !k.is_empty() && k.len() <= 160).ok_or_else(|| fail("invalid", "Send the entry's key."))?
                } else {
                    author.visitor.clone()
                };
                let Some(FieldState::Map(entries)) = self.fields.get_mut(&field.name) else {
                    return Err(fail("invalid", "This map has no state."));
                };
                let mut evicted = None;
                if !entries.contains_key(&key) && entries.len() >= field.keep {
                    evicted = oldest_key(entries);
                    if let Some(old) = &evicted {
                        entries.remove(old);
                    }
                }
                let entry = Entry { at, by: author, value: req.value.clone() };
                entries.insert(key.clone(), entry.clone());
                self.dirty = true;
                if let Some(old) = evicted {
                    self.broadcast(field.read, &json!({ "op": "drop", "field": field.name, "key": old }), None, false);
                }
                let message = json!({ "op": "put", "field": field.name, "key": key, "entry": entry });
                self.broadcast(field.read, &message, None, false);
            }

            (Kind::Map, "drop") => {
                let key = if owner {
                    req.key.clone().ok_or_else(|| fail("invalid", "Send the entry's key."))?
                } else {
                    author.visitor.clone()
                };
                let Some(FieldState::Map(entries)) = self.fields.get_mut(&field.name) else {
                    return Err(fail("invalid", "This map has no state."));
                };
                if entries.remove(&key).is_some() {
                    self.dirty = true;
                    let message = json!({ "op": "drop", "field": field.name, "key": key });
                    self.broadcast(field.read, &message, None, false);
                }
            }

            (Kind::Stream, "send") => {
                check_value(field, &req.value)?;
                let except = (!owner).then(|| author.id.clone());
                let message = json!({ "op": "stream", "field": field.name, "from": author, "value": req.value });
                self.broadcast(field.read, &message, except.as_deref(), true);
            }

            (Kind::Presence, "set") if !owner => {
                check_value(field, &req.value)?;
                let Some(conn) = self.conns.get_mut(&author.id) else { return Ok(()) };
                conn.presence = req.value.clone();
                let message = json!({ "op": "member", "field": field.name, "member": conn.member() });
                self.broadcast(field.read, &message, None, false);
            }

            // ── Owner only ──
            (Kind::List, "remove") if owner => {
                let id = req.id.clone().ok_or_else(|| fail("invalid", "Send the item's id."))?;
                let Some(FieldState::List { items, .. }) = self.fields.get_mut(&field.name) else {
                    return Err(fail("invalid", "This list has no state."));
                };
                let before = items.len();
                items.retain(|item| item.id != id);
                if items.len() != before {
                    self.dirty = true;
                    let message = json!({ "op": "remove", "field": field.name, "id": id });
                    self.broadcast(field.read, &message, None, false);
                }
            }

            (Kind::Value | Kind::Counter | Kind::List | Kind::Map, "reset") if owner => {
                let mut state = FieldState::fresh(field);
                if let (FieldState::Counter { value, .. }, Some(n)) = (&mut state, req.value.as_f64()) {
                    *value = clamp(n, field);
                }
                self.fields.insert(field.name.clone(), state);
                self.dirty = true;
                let message = json!({ "op": "reset", "field": field.name, "state": self.state_of(field) });
                self.broadcast(field.read, &message, None, false);
            }

            (kind, op) => {
                return Err(fail(
                    "unsupported",
                    format!("{} isn't something a {} field does{}.", op, kind.name(), if owner { "" } else { " from a page" }),
                ))
            }
        }
        Ok(())
    }

    // ── Manifest changes ────────────────────────────────────────────────────

    /// Switches to a new manifest. Fields that kept their name and type keep
    /// their state (refitted); everyone reconnects to pick up the change.
    pub fn swap(&mut self, manifest: Manifest) {
        let mut old = std::mem::take(&mut self.fields);
        for field in &manifest.fields {
            let state = match old.remove(&field.name) {
                Some(mut state) if state.kind() == field.kind => {
                    state.refit(field);
                    state
                }
                _ => FieldState::fresh(field),
            };
            self.fields.insert(field.name.clone(), state);
        }
        self.manifest = Arc::new(manifest);
        self.dirty = true;
        self.close_all(4000, "manifest changed");
    }

    // ── Persistence ─────────────────────────────────────────────────────────

    /// The stored fields, for the data file.
    pub fn saved(&self) -> Value {
        let mut fields = Map::new();
        for field in &self.manifest.fields {
            let saved = match self.fields.get(&field.name) {
                Some(FieldState::Value(v)) => json!({ "type": "value", "value": v }),
                Some(FieldState::Counter { value, by_visitor }) => {
                    json!({ "type": "counter", "value": num(*value), "byVisitor": by_visitor })
                }
                Some(FieldState::List { items, next }) => json!({ "type": "list", "items": items, "next": next }),
                Some(FieldState::Map(entries)) => json!({ "type": "map", "entries": entries }),
                _ => continue,
            };
            fields.insert(field.name.clone(), saved);
        }
        json!({ "version": 1, "manifest": self.manifest.name, "savedAt": now_ms(), "fields": fields })
    }

    /// Restores what `saved` wrote; anything that no longer fits is skipped.
    pub fn restore(&mut self, saved: &Value) {
        let Some(fields) = saved.get("fields").and_then(Value::as_object) else { return };
        let manifest = self.manifest.clone();
        for field in &manifest.fields {
            let Some(data) = fields.get(&field.name) else { continue };
            if data.get("type").and_then(Value::as_str) != Some(field.kind.name()) {
                continue;
            }
            let state = match field.kind {
                Kind::Value => FieldState::Value(data.get("value").cloned().unwrap_or(Value::Null)),
                Kind::Counter => FieldState::Counter {
                    value: data.get("value").and_then(Value::as_f64).unwrap_or(0.0),
                    by_visitor: data
                        .get("byVisitor")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default(),
                },
                Kind::List => {
                    let items: VecDeque<Item> = data
                        .get("items")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default();
                    let next = data.get("next").and_then(Value::as_u64).unwrap_or(items.len() as u64 + 1);
                    FieldState::List { items, next }
                }
                Kind::Map => FieldState::Map(
                    data.get("entries")
                        .and_then(|v| serde_json::from_value(v.clone()).ok())
                        .unwrap_or_default(),
                ),
                _ => continue,
            };
            let mut state = state;
            state.refit(field);
            self.fields.insert(field.name.clone(), state);
        }
    }
}

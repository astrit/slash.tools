// The socket manifest: one JSON document that says what a socket holds and
// who may touch it. The runtime becomes whatever the manifest describes;
// there's no server code to write. slash-site validates the same rules
// (settings/socket/manifest.ts) and publishes them as a JSON Schema at
// https://slash.tools/socket/v1.json.
//
//   {
//     "name": "portfolio-live",
//     "origins": ["https://astrit.co"],
//     "fields": {
//       "presence": { "type": "presence" },
//       "cursor":   { "type": "stream",  "shape": { "x": "number", "y": "number" } },
//       "chat":     { "type": "list",    "shape": { "text": "string(500)" }, "keep": 200 },
//       "likes":    { "type": "counter", "perVisitor": 1 },
//       "status":   { "type": "value",   "shape": { "text": "string(140)" } }
//     }
//   }

use serde_json::{Map, Value};

use crate::shape::Shape;

pub const FIELDS_MAX: usize = 32;
pub const LIST_KEEP_MAX: usize = 10_000;
pub const MAP_KEEP_MAX: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One shared value: a status line, now playing, a page's settings.
    Value,
    /// A number everyone can bump: likes, votes, visits.
    Counter,
    /// An append-only feed, capped at `keep`: chat, a guestbook, comments.
    List,
    /// One entry per visitor: poll answers, reactions, high scores.
    Map,
    /// Broadcast only, never stored: cursors, typing, pointer trails.
    Stream,
    /// Who's here, with a little state each: name, page, status.
    Presence,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Value => "value",
            Kind::Counter => "counter",
            Kind::List => "list",
            Kind::Map => "map",
            Kind::Stream => "stream",
            Kind::Presence => "presence",
        }
    }

    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "value" => Kind::Value,
            "counter" => Kind::Counter,
            "list" => Kind::List,
            "map" => Kind::Map,
            "stream" => Kind::Stream,
            "presence" => Kind::Presence,
            _ => return None,
        })
    }

    /// Whether the field's state outlives a restart.
    pub fn stored(self) -> bool {
        matches!(self, Kind::Value | Kind::Counter | Kind::List | Kind::Map)
    }
}

/// Who may read or write a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Every connection, signed in or not.
    Anyone,
    /// Connections that presented a token signed with the server's secret.
    SignedIn,
    /// Only the owner: the Slash Socket app and the admin API.
    Owner,
}

impl Access {
    pub fn name(self) -> &'static str {
        match self {
            Access::Anyone => "anyone",
            Access::SignedIn => "signed-in",
            Access::Owner => "owner",
        }
    }

    fn parse(s: &str) -> Option<Access> {
        Some(match s {
            "anyone" => Access::Anyone,
            "signed-in" => Access::SignedIn,
            "owner" => Access::Owner,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub kind: Kind,
    pub label: Option<String>,
    pub description: Option<String>,
    pub read: Access,
    pub write: Access,
    /// None: any JSON (up to the message size).
    pub shape: Option<Shape>,
    /// Writes per second, per connection.
    pub rate: f64,
    /// value: the starting value; counter: the starting number.
    pub initial: Value,
    /// list / map: how many items or entries are kept.
    pub keep: usize,
    /// counter bounds.
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// counter: how far one visitor's total may move it, either way.
    pub per_visitor: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Auth {
    /// Connections without a token are let in.
    pub anonymous: bool,
    /// Connections may present a token (HS256, signed with the server's
    /// token secret) to count as signed in.
    pub tokens: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Limits {
    /// Open connections at once; None leaves it to the server's default.
    pub connections: Option<u32>,
    /// New connections per IP per minute; None leaves it to the server's default.
    pub connections_per_minute: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Manifest {
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    /// Page origins allowed to connect; empty lets any page in.
    pub origins: Vec<String>,
    pub auth: Auth,
    pub limits: Limits,
    pub fields: Vec<Field>,
    /// The document as written, for echoing back.
    pub raw: Value,
}

impl Manifest {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    /// Parses and validates; every problem found comes back, not just the first.
    pub fn parse(text: &str) -> Result<Manifest, Vec<String>> {
        let value: Value = serde_json::from_str(text).map_err(|e| vec![format!("Not valid JSON: {}", e)])?;
        Self::from_value(value)
    }

    pub fn from_value(raw: Value) -> Result<Manifest, Vec<String>> {
        let mut errors = Vec::new();
        let Some(root) = raw.as_object() else {
            return Err(vec!["The manifest must be a JSON object.".into()]);
        };
        unknown_keys(
            root,
            &["$schema", "name", "title", "description", "origins", "auth", "limits", "fields"],
            "",
            &mut errors,
        );

        let name = match root.get("name").and_then(Value::as_str) {
            Some(name) if slug_ok(name) => name.to_string(),
            Some(_) => {
                errors.push("name: use 1–40 lowercase letters, digits and hyphens, like \"portfolio-live\".".into());
                String::new()
            }
            None => {
                errors.push("name is required.".into());
                String::new()
            }
        };
        let title = text(root, "title", 80, "", &mut errors);
        let description = text(root, "description", 500, "", &mut errors);

        let mut origins = Vec::new();
        match root.get("origins") {
            None | Some(Value::Null) => {}
            Some(Value::Array(list)) => {
                for entry in list {
                    match entry.as_str().map(normalize_origin) {
                        Some(Some(origin)) => origins.push(origin),
                        _ => errors.push(format!(
                            "origins: {} isn't an origin like \"https://example.com\" (scheme and host, no path).",
                            entry
                        )),
                    }
                }
            }
            Some(_) => errors.push("origins must be a list of origins.".into()),
        }

        let mut auth = Auth { anonymous: true, tokens: false };
        match root.get("auth") {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => {
                unknown_keys(map, &["anonymous", "tokens"], "auth.", &mut errors);
                auth.anonymous = flag(map, "anonymous", true, "auth.", &mut errors);
                auth.tokens = flag(map, "tokens", false, "auth.", &mut errors);
                if !auth.anonymous && !auth.tokens {
                    errors.push("auth: with anonymous and tokens both off, nobody can connect.".into());
                }
            }
            Some(_) => errors.push("auth must be an object.".into()),
        }

        let mut limits = Limits::default();
        match root.get("limits") {
            None | Some(Value::Null) => {}
            Some(Value::Object(map)) => {
                unknown_keys(map, &["connections", "connectionsPerMinute"], "limits.", &mut errors);
                limits.connections = count(map, "connections", 1_000_000, "limits.", &mut errors).map(|n| n as u32);
                limits.connections_per_minute =
                    count(map, "connectionsPerMinute", 10_000, "limits.", &mut errors).map(|n| n as u32);
            }
            Some(_) => errors.push("limits must be an object.".into()),
        }

        let mut fields = Vec::new();
        match root.get("fields") {
            Some(Value::Object(map)) if !map.is_empty() => {
                if map.len() > FIELDS_MAX {
                    errors.push(format!("A manifest has at most {} fields.", FIELDS_MAX));
                }
                for (key, spec) in map {
                    if let Some(field) = parse_field(key, spec, &mut errors) {
                        fields.push(field);
                    }
                }
                if fields.iter().filter(|f| f.kind == Kind::Presence).count() > 1 {
                    errors.push("Only one field can be a presence field.".into());
                }
            }
            Some(Value::Object(_)) => errors.push("fields needs at least one field.".into()),
            Some(_) => errors.push("fields must be an object of fields.".into()),
            None => errors.push("fields is required.".into()),
        }

        if errors.is_empty() {
            Ok(Manifest { name, title, description, origins, auth, limits, fields, raw })
        } else {
            Err(errors)
        }
    }
}

/// "https://Example.com/" → "https://example.com"; None for anything with a path.
pub fn normalize_origin(origin: &str) -> Option<String> {
    let origin = origin.trim().trim_end_matches('/').to_ascii_lowercase();
    let rest = origin.strip_prefix("https://").or_else(|| origin.strip_prefix("http://"))?;
    let ok = !rest.is_empty()
        && rest.len() <= 253
        && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    ok.then_some(origin)
}

fn slug_ok(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && name.len() <= 40
}

fn field_name_ok(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name.len() <= 40
}

fn unknown_keys(map: &Map<String, Value>, known: &[&str], prefix: &str, errors: &mut Vec<String>) {
    for key in map.keys() {
        if !known.contains(&key.as_str()) {
            errors.push(format!("{}{} isn't a manifest key.", prefix, key));
        }
    }
}

fn text(map: &Map<String, Value>, key: &str, max: usize, prefix: &str, errors: &mut Vec<String>) -> Option<String> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.chars().count() <= max => Some(s.clone()),
        Some(Value::String(_)) => {
            errors.push(format!("{}{} is longer than {} characters.", prefix, key, max));
            None
        }
        Some(_) => {
            errors.push(format!("{}{} must be text.", prefix, key));
            None
        }
    }
}

fn flag(map: &Map<String, Value>, key: &str, default: bool, prefix: &str, errors: &mut Vec<String>) -> bool {
    match map.get(key) {
        None | Some(Value::Null) => default,
        Some(Value::Bool(b)) => *b,
        Some(_) => {
            errors.push(format!("{}{} must be true or false.", prefix, key));
            default
        }
    }
}

fn count(map: &Map<String, Value>, key: &str, max: u64, prefix: &str, errors: &mut Vec<String>) -> Option<u64> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_u64() {
            Some(n) if n <= max => Some(n),
            _ => {
                errors.push(format!("{}{} must be a whole number from 0 to {}.", prefix, key, max));
                None
            }
        },
    }
}

fn number(map: &Map<String, Value>, key: &str, prefix: &str, errors: &mut Vec<String>) -> Option<f64> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_f64().filter(|n| n.is_finite()) {
            Some(n) => Some(n),
            None => {
                errors.push(format!("{}{} must be a number.", prefix, key));
                None
            }
        },
    }
}

fn parse_field(name: &str, spec: &Value, errors: &mut Vec<String>) -> Option<Field> {
    let at = format!("fields.{}.", name);
    if !field_name_ok(name) {
        errors.push(format!(
            "fields.{}: field names start with a letter and use letters, digits and _ (up to 40).",
            name
        ));
        return None;
    }
    let Some(map) = spec.as_object() else {
        errors.push(format!("fields.{} must be an object with a type.", name));
        return None;
    };
    let kind = match map.get("type").and_then(Value::as_str) {
        Some(t) => match Kind::parse(t) {
            Some(kind) => kind,
            None => {
                errors.push(format!(
                    "{}type: \"{}\" isn't a field type (value, counter, list, map, stream, presence).",
                    at, t
                ));
                return None;
            }
        },
        None => {
            errors.push(format!("{}type is required.", at));
            return None;
        }
    };

    let mut known = vec!["type", "label", "description", "read", "write", "rate"];
    match kind {
        Kind::Value => known.extend(["shape", "initial"]),
        Kind::Counter => known.extend(["initial", "min", "max", "perVisitor"]),
        Kind::List | Kind::Map => known.extend(["shape", "keep"]),
        Kind::Stream | Kind::Presence => known.push("shape"),
    }
    for key in map.keys() {
        if !known.contains(&key.as_str()) {
            errors.push(format!("{}{} doesn't apply to a {} field.", at, key, kind.name()));
        }
    }

    let access = |key: &str, default: Access, errors: &mut Vec<String>| match map.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => match v.as_str().and_then(Access::parse) {
            Some(a) => a,
            None => {
                errors.push(format!("{}{} must be \"anyone\", \"signed-in\" or \"owner\".", at, key));
                default
            }
        },
    };
    let read = access("read", Access::Anyone, errors);
    let write = access("write", if kind == Kind::Value { Access::Owner } else { Access::Anyone }, errors);

    let shape = match map.get("shape") {
        None | Some(Value::Null) => None,
        Some(v) => match Shape::parse(v) {
            Ok(shape) => Some(shape),
            Err(e) => {
                errors.push(format!("{}shape: {}", at, e));
                None
            }
        },
    };

    let default_rate = match kind {
        Kind::Stream => 60.0,
        Kind::Presence => 10.0,
        Kind::List => 2.0,
        _ => 5.0,
    };
    let rate = match number(map, "rate", &at, errors) {
        Some(r) if r > 0.0 && r <= 120.0 => r,
        Some(_) => {
            errors.push(format!("{}rate must be above 0 and at most 120 per second.", at));
            default_rate
        }
        None => default_rate,
    };

    let keep_max = if kind == Kind::List { LIST_KEEP_MAX } else { MAP_KEEP_MAX };
    let keep = count(map, "keep", keep_max as u64, &at, errors)
        .map(|n| (n as usize).max(1))
        .unwrap_or(if kind == Kind::List { 100 } else { 1000 });

    let min = number(map, "min", &at, errors);
    let max = number(map, "max", &at, errors);
    if let (Some(lo), Some(hi)) = (min, max) {
        if lo > hi {
            errors.push(format!("{}min is above max.", at));
        }
    }
    let per_visitor = number(map, "perVisitor", &at, errors);
    if per_visitor.is_some_and(|n| n <= 0.0) {
        errors.push(format!("{}perVisitor must be above 0.", at));
    }

    let initial = match kind {
        Kind::Counter => match map.get("initial") {
            None | Some(Value::Null) => Value::from(0),
            Some(v) if v.as_f64().is_some_and(f64::is_finite) => v.clone(),
            Some(_) => {
                errors.push(format!("{}initial must be a number.", at));
                Value::from(0)
            }
        },
        Kind::Value => {
            let initial = map.get("initial").cloned().unwrap_or(Value::Null);
            if let (Some(shape), false) = (&shape, initial.is_null()) {
                if let Err(e) = shape.check(&initial) {
                    errors.push(format!("{}initial: {}", at, e));
                }
            }
            initial
        }
        _ => Value::Null,
    };

    Some(Field {
        name: name.to_string(),
        kind,
        label: text(map, "label", 80, &at, errors),
        description: text(map, "description", 500, &at, errors),
        read,
        write,
        shape,
        rate,
        initial,
        keep,
        min,
        max,
        per_visitor,
    })
}

/// What `GET /` and the welcome message say about a field.
pub fn field_summary(field: &Field) -> Value {
    let mut out = Map::new();
    out.insert("type".into(), field.kind.name().into());
    if let Some(label) = &field.label {
        out.insert("label".into(), label.clone().into());
    }
    out.insert("read".into(), field.read.name().into());
    out.insert("write".into(), field.write.name().into());
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_starter() {
        let m = Manifest::parse(include_str!("../templates/starter.json")).expect("starter is valid");
        assert_eq!(m.name, "starter");
        assert!(m.field("chat").is_some());
    }

    #[test]
    fn reports_every_problem() {
        let errors = Manifest::parse(r#"{ "name": "Bad Name", "fields": { "x": { "type": "lst" } }, "extra": 1 }"#)
            .unwrap_err();
        assert_eq!(errors.len(), 3, "{:?}", errors);
    }
}

// Shapes: the small type language a field's `shape` is written in.
//
//   "string"          up to 1000 characters      "string(140)"  up to 140
//   "number"          any finite number          "number(0..1)" within a range
//   "integer"         a whole number             "integer(1..5)"
//   "boolean"
//   "url"             http(s), up to 2048 characters
//   "color"           #rgb, #rgba, #rrggbb or #rrggbbaa
//   "enum(a|b|c)"     one of the listed strings
//   "any"             any JSON
//
// A trailing `?` makes it optional ("string(80)?"): it may be left out or
// null. An object of shapes describes an object, nested up to four deep:
//
//   { "x": "number", "y": "number", "label": "string(40)?" }
//
// Every incoming value is checked against its field's shape before it's
// stored or broadcast, so a page can only ever send what the manifest says.

use serde_json::Value;

const STRING_DEFAULT: usize = 1000;
const STRING_MAX: usize = 100_000;
const URL_MAX: usize = 2048;
const ENUM_OPTIONS_MAX: usize = 100;
const DEPTH_MAX: usize = 4;
const KEYS_MAX: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Leaf {
    String(usize),
    Number(Option<f64>, Option<f64>),
    Integer(Option<i64>, Option<i64>),
    Boolean,
    Url,
    Color,
    Enum(Vec<String>),
    Any,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Leaf { leaf: Leaf, optional: bool },
    Object(Vec<(String, Shape)>),
}

fn key_ok(key: &str) -> bool {
    let mut chars = key.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && key.len() <= 40
}

/// "0..1" / "..10" / "5.." → bounds; either side may be empty.
fn range<T: std::str::FromStr + PartialOrd + Copy>(args: &str) -> Result<(Option<T>, Option<T>), String> {
    let (lo, hi) = args
        .split_once("..")
        .ok_or_else(|| format!("expected a range like 0..10, got \"{}\"", args))?;
    let parse = |s: &str| -> Result<Option<T>, String> {
        let s = s.trim();
        if s.is_empty() {
            Ok(None)
        } else {
            s.parse::<T>().map(Some).map_err(|_| format!("\"{}\" isn't a number", s))
        }
    };
    let (lo, hi) = (parse(lo)?, parse(hi)?);
    if let (Some(a), Some(b)) = (lo, hi) {
        if a > b {
            return Err("the range's low end is above its high end".into());
        }
    }
    Ok((lo, hi))
}

fn parse_leaf(expr: &str) -> Result<Shape, String> {
    let expr = expr.trim();
    let (expr, optional) = match expr.strip_suffix('?') {
        Some(rest) => (rest.trim_end(), true),
        None => (expr, false),
    };
    let (name, args) = match expr.split_once('(') {
        Some((name, rest)) => {
            let args = rest
                .strip_suffix(')')
                .ok_or_else(|| format!("\"{}\" is missing its closing )", expr))?;
            (name.trim(), Some(args.trim()))
        }
        None => (expr, None),
    };

    let leaf = match (name, args) {
        ("string", None) => Leaf::String(STRING_DEFAULT),
        ("string", Some(n)) => {
            let n: usize = n.parse().map_err(|_| format!("string({}) needs a whole number", n))?;
            if n == 0 || n > STRING_MAX {
                return Err(format!("string length must be 1–{}", STRING_MAX));
            }
            Leaf::String(n)
        }
        ("number", None) => Leaf::Number(None, None),
        ("number", Some(r)) => {
            let (lo, hi) = range::<f64>(r)?;
            Leaf::Number(lo, hi)
        }
        ("integer", None) => Leaf::Integer(None, None),
        ("integer", Some(r)) => {
            let (lo, hi) = range::<i64>(r)?;
            Leaf::Integer(lo, hi)
        }
        ("boolean", None) => Leaf::Boolean,
        ("url", None) => Leaf::Url,
        ("color", None) => Leaf::Color,
        ("any", None) => Leaf::Any,
        ("enum", Some(list)) => {
            let options: Vec<String> = list.split('|').map(|s| s.trim().to_string()).collect();
            if options.iter().any(|o| o.is_empty() || o.len() > 64) {
                return Err("enum options must be 1–64 characters".into());
            }
            if options.len() > ENUM_OPTIONS_MAX {
                return Err(format!("enum allows up to {} options", ENUM_OPTIONS_MAX));
            }
            Leaf::Enum(options)
        }
        ("boolean" | "url" | "color" | "any", Some(_)) => {
            return Err(format!("{} doesn't take arguments", name))
        }
        ("enum", None) => return Err("enum needs its options, like enum(a|b)".into()),
        _ => {
            return Err(format!(
                "unknown type \"{}\" (string, number, integer, boolean, url, color, enum, any)",
                name
            ))
        }
    };
    Ok(Shape::Leaf { leaf, optional })
}

impl Shape {
    pub fn parse(value: &Value) -> Result<Shape, String> {
        Self::parse_at(value, 0)
    }

    fn parse_at(value: &Value, depth: usize) -> Result<Shape, String> {
        match value {
            Value::String(expr) => parse_leaf(expr),
            Value::Object(map) => {
                if depth >= DEPTH_MAX {
                    return Err(format!("shapes nest at most {} deep", DEPTH_MAX));
                }
                if map.is_empty() {
                    return Err("an object shape needs at least one key".into());
                }
                if map.len() > KEYS_MAX {
                    return Err(format!("an object shape has at most {} keys", KEYS_MAX));
                }
                let mut keys = Vec::with_capacity(map.len());
                for (key, inner) in map {
                    if !key_ok(key) {
                        return Err(format!("\"{}\" isn't a valid key (letters, digits, _)", key));
                    }
                    let shape = Self::parse_at(inner, depth + 1).map_err(|e| format!("{}: {}", key, e))?;
                    keys.push((key.clone(), shape));
                }
                Ok(Shape::Object(keys))
            }
            _ => Err("a shape is a type like \"string(80)\" or an object of them".into()),
        }
    }

    fn optional(&self) -> bool {
        matches!(self, Shape::Leaf { optional: true, .. })
    }

    /// Checks `value` against the shape; the error names the path that failed.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        self.check_at(value, "value")
    }

    fn check_at(&self, value: &Value, path: &str) -> Result<(), String> {
        match self {
            Shape::Leaf { leaf, optional } => {
                if value.is_null() {
                    return if *optional { Ok(()) } else { Err(format!("{} is required", path)) };
                }
                check_leaf(leaf, value).map_err(|e| format!("{} {}", path, e))
            }
            Shape::Object(keys) => {
                let map = value.as_object().ok_or_else(|| format!("{} must be an object", path))?;
                for key in map.keys() {
                    if !keys.iter().any(|(k, _)| k == key) {
                        return Err(format!("{}.{} isn't in the shape", path, key));
                    }
                }
                for (key, shape) in keys {
                    let inner = map.get(key).unwrap_or(&Value::Null);
                    if inner.is_null() && shape.optional() {
                        continue;
                    }
                    shape.check_at(inner, &format!("{}.{}", path, key))?;
                }
                Ok(())
            }
        }
    }

    /// The TypeScript type for this shape (`GET /types.d.ts`).
    pub fn typescript(&self) -> String {
        self.typescript_at_indent(0)
    }

    pub fn typescript_at_indent(&self, indent: usize) -> String {
        match self {
            Shape::Leaf { leaf, optional } => {
                let ty = match leaf {
                    Leaf::String(_) | Leaf::Url | Leaf::Color => "string".to_string(),
                    Leaf::Number(..) | Leaf::Integer(..) => "number".to_string(),
                    Leaf::Boolean => "boolean".to_string(),
                    Leaf::Any => "unknown".to_string(),
                    Leaf::Enum(options) => options
                        .iter()
                        .map(|o| serde_json::to_string(o).unwrap_or_default())
                        .collect::<Vec<_>>()
                        .join(" | "),
                };
                if *optional {
                    format!("{} | null", ty)
                } else {
                    ty
                }
            }
            Shape::Object(keys) => {
                let pad = "  ".repeat(indent + 1);
                let mut out = String::from("{\n");
                for (key, shape) in keys {
                    let mark = if shape.optional() { "?" } else { "" };
                    out.push_str(&format!("{}{}{}: {}\n", pad, key, mark, shape.typescript_at_indent(indent + 1)));
                }
                out.push_str(&"  ".repeat(indent));
                out.push('}');
                out
            }
        }
    }
}

fn is_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else { return false };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn check_leaf(leaf: &Leaf, value: &Value) -> Result<(), String> {
    match leaf {
        Leaf::Any => Ok(()),
        Leaf::Boolean => value.as_bool().map(|_| ()).ok_or_else(|| "must be true or false".into()),
        Leaf::String(max) => {
            let s = value.as_str().ok_or("must be a string")?;
            if s.chars().count() > *max {
                return Err(format!("is longer than {} characters", max));
            }
            Ok(())
        }
        Leaf::Url => {
            let s = value.as_str().ok_or("must be a URL string")?;
            if s.len() > URL_MAX || !(s.starts_with("https://") || s.starts_with("http://")) {
                return Err("must be an http(s) URL".into());
            }
            Ok(())
        }
        Leaf::Color => {
            let s = value.as_str().ok_or("must be a color string")?;
            if !is_color(s) {
                return Err("must be a hex color like #7745ff".into());
            }
            Ok(())
        }
        Leaf::Enum(options) => {
            let s = value.as_str().ok_or("must be a string")?;
            if !options.iter().any(|o| o == s) {
                return Err(format!("must be one of {}", options.join(", ")));
            }
            Ok(())
        }
        Leaf::Number(lo, hi) => {
            let n = value.as_f64().filter(|n| n.is_finite()).ok_or("must be a number")?;
            within(n, *lo, *hi)
        }
        Leaf::Integer(lo, hi) => {
            let n = value.as_i64().ok_or("must be a whole number")?;
            within(n as f64, lo.map(|v| v as f64), hi.map(|v| v as f64))
        }
    }
}

fn within(n: f64, lo: Option<f64>, hi: Option<f64>) -> Result<(), String> {
    if lo.is_some_and(|lo| n < lo) || hi.is_some_and(|hi| n > hi) {
        let show = |b: Option<f64>| b.map(|v| v.to_string()).unwrap_or_default();
        return Err(format!("must be within {}..{}", show(lo), show(hi)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn checks_objects() {
        let shape = Shape::parse(&json!({ "x": "number(0..1)", "label": "string(3)?" })).unwrap();
        assert!(shape.check(&json!({ "x": 0.5 })).is_ok());
        assert!(shape.check(&json!({ "x": 0.5, "label": null })).is_ok());
        assert!(shape.check(&json!({ "x": 2 })).is_err());
        assert!(shape.check(&json!({ "x": 0.5, "label": "long" })).is_err());
        assert!(shape.check(&json!({ "x": 0.5, "extra": 1 })).is_err());
    }

    #[test]
    fn parses_leaves() {
        assert!(Shape::parse(&json!("enum(a|b)")).is_ok());
        assert!(Shape::parse(&json!("nope")).is_err());
        assert!(Shape::parse(&json!("number(5..1)")).is_err());
        assert!(Shape::parse(&json!("color")).unwrap().check(&json!("#fff")).is_ok());
    }
}

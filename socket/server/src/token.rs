// Visitor tokens. A page whose manifest turns on `auth.tokens` gets them from
// its own backend: an HS256 JWT signed with the server's token secret
// (SOCKET_TOKEN_SECRET), carrying who the visitor is.
//
//   { "sub": "user_123", "name": "Ada", "avatar": "https://…", "exp": 1767225600 }
//
// The runtime checks it offline — no call to slash.tools or anyone else —
// and the visitor counts as signed in for `"signed-in"` fields. `sub` is the
// visitor's stable id (map entries, counter limits); `exp` is required.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

pub struct Claims {
    pub sub: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn json_part(part: &str) -> Result<Value, &'static str> {
    let bytes = URL_SAFE_NO_PAD.decode(part).map_err(|_| "token isn't base64url")?;
    serde_json::from_slice(&bytes).map_err(|_| "token isn't JSON")
}

pub fn verify(token: &str, secret: &str) -> Result<Claims, &'static str> {
    if token.len() > 4096 {
        return Err("token is too long");
    }
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("token isn't a JWT");
    };

    let head = json_part(header)?;
    if head.get("alg").and_then(Value::as_str) != Some("HS256") {
        return Err("token must be signed with HS256");
    }

    let signature = URL_SAFE_NO_PAD.decode(signature).map_err(|_| "token signature isn't base64url")?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(|_| "bad token secret")?;
    mac.update(header.as_bytes());
    mac.update(b".");
    mac.update(payload.as_bytes());
    mac.verify_slice(&signature).map_err(|_| "token signature doesn't match")?;

    let claims = json_part(payload)?;
    let exp = claims.get("exp").and_then(Value::as_u64).ok_or("token has no exp")?;
    if exp <= now_secs() {
        return Err("token has expired");
    }
    let sub = claims
        .get("sub")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .ok_or("token has no sub")?
        .to_string();
    let text = |key: &str, max: usize| {
        claims
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= max)
            .map(str::to_string)
    };
    Ok(Claims {
        sub,
        name: text("name", 80),
        avatar: text("avatar", 512).filter(|a| a.starts_with("https://") || a.starts_with("http://")),
    })
}

/// Signs a token — for tests and for the Socket app's "test token" helper.
pub fn sign(claims: &Value, secret: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes any key length");
    mac.update(header.as_bytes());
    mac.update(b".");
    mac.update(payload.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    format!("{}.{}.{}", header, payload, signature)
}

/// Compares secrets without leaking where they differ.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trips() {
        let token = sign(&json!({ "sub": "ada", "name": "Ada", "exp": now_secs() + 60 }), "secret");
        let claims = verify(&token, "secret").unwrap();
        assert_eq!(claims.sub, "ada");
        assert!(verify(&token, "other").is_err());
        let expired = sign(&json!({ "sub": "ada", "exp": 1 }), "secret");
        assert!(verify(&expired, "secret").is_err());
    }
}

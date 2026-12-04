//! The login a Codex run receives (issue #23).
//!
//! A run cannot renew its ChatGPT login: `auth.openai.com`, where Codex sends a refresh
//! (openai/codex b016cd1847 `codex-rs/login/src/auth/manager.rs:241`, `REFRESH_TOKEN_URL`),
//! is not in the Codex egress allowlist (`harness_adapters::codex`), and the run's copy of the
//! login is discarded afterwards. So the run's copy carries no refresh token, and a run whose
//! access token would expire before it can finish is refused before it starts.

use std::time::Duration;

/// Codex refreshes a ChatGPT access token once it is this close to its `exp` (openai/codex
/// b016cd1847 `codex-rs/login/src/auth/manager.rs:233`,
/// `CHATGPT_ACCESS_TOKEN_REFRESH_WINDOW_MINUTES = 5`, used by `proactive_refresh_reason`).
pub(crate) const CODEX_REFRESH_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Time between the expiry check and the spawn the run deadline counts from, with room for
/// clock skew.
pub(crate) const START_SLACK: Duration = Duration::from_secs(60);

/// Why a login cannot be handed to a run. Neither variant carries any part of a token.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RunLoginError {
    /// Not the shape `codex login` writes; the login is never copied raw instead.
    Malformed(&'static str),
    /// The access token's `exp` (Unix seconds) falls before the run could finish without a
    /// refresh.
    Expiring { exp: i64 },
}

/// The last Unix second the login must stay usable for a run of `deadline` started at
/// `now`: Codex would try to refresh from `exp - CODEX_REFRESH_WINDOW` on.
pub(crate) fn needed_until(now_unix: i64, deadline: Duration) -> i64 {
    let extra = deadline
        .saturating_add(CODEX_REFRESH_WINDOW)
        .saturating_add(START_SLACK);
    now_unix.saturating_add(i64::try_from(extra.as_secs()).unwrap_or(i64::MAX))
}

/// The latest `exp` accepted (the end of year 9999). Codex reads `exp` with
/// `DateTime::from_timestamp`, which gives up on far larger values and then falls back to a
/// schedule this module does not model; refusing them keeps the check exact.
const MAX_EXP: i64 = 253_402_300_799;

/// The run's copy of the `auth.json` bytes `src`, for a run that needs its login until the
/// Unix second `needed_until` (see [`needed_until`]).
///
/// - A ChatGPT login (`tokens` is an object) must have a string `refresh_token`, which the copy
///   replaces with `""`, and a string `access_token` that is a JWT with an integer `exp`, read
///   as Codex reads it (openai/codex b016cd1847 `codex-rs/login/src/token_data.rs`
///   `decode_jwt_payload`: three non-empty dot-separated parts, unpadded base64url payload).
///   If `exp <= needed_until`, Codex would try to refresh during the run, which cannot work,
///   so the run is refused. Everything else in the file is kept as it is.
/// - A login without `tokens` (or with `"tokens": null`, an API-key login) has nothing to
///   remove and nothing that expires: the copy is `src` unchanged.
/// - Anything else is [`RunLoginError::Malformed`].
pub(crate) fn run_login(src: &[u8], needed_until: i64) -> Result<Vec<u8>, RunLoginError> {
    use serde_json::Value;
    let mut login: Value =
        serde_json::from_slice(src).map_err(|_| RunLoginError::Malformed("not JSON"))?;
    let Some(fields) = login.as_object_mut() else {
        return Err(RunLoginError::Malformed("not a JSON object"));
    };
    let tokens = match fields.get_mut("tokens") {
        None | Some(Value::Null) => return Ok(src.to_vec()),
        Some(Value::Object(tokens)) => tokens,
        Some(_) => return Err(RunLoginError::Malformed("tokens is not an object")),
    };
    let Some(Value::String(access)) = tokens.get("access_token") else {
        return Err(RunLoginError::Malformed("no access_token string"));
    };
    let exp = jwt_exp(access).ok_or(RunLoginError::Malformed("access_token has no exp"))?;
    if exp <= needed_until {
        return Err(RunLoginError::Expiring { exp });
    }
    match tokens.get_mut("refresh_token") {
        Some(Value::String(refresh)) => *refresh = String::new(),
        _ => return Err(RunLoginError::Malformed("no refresh_token string")),
    }
    let mut out = serde_json::to_vec_pretty(&login)
        .map_err(|_| RunLoginError::Malformed("cannot serialise"))?;
    out.push(b'\n');
    Ok(out)
}

/// The integer `exp` claim of `jwt`, read as Codex reads it, or `None`.
fn jwt_exp(jwt: &str) -> Option<i64> {
    let mut parts = jwt.split('.');
    let (Some(header), Some(payload), Some(signature)) = (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if header.is_empty() || payload.is_empty() || signature.is_empty() {
        return None;
    }
    let claims: serde_json::Value = serde_json::from_slice(&b64url_decode(payload)?).ok()?;
    claims
        .as_object()?
        .get("exp")?
        .as_i64()
        .filter(|exp| *exp <= MAX_EXP)
}

/// Unpadded base64url, as Codex decodes a JWT payload (`URL_SAFE_NO_PAD`); `None` on any other
/// character or an impossible length.
fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
    }
    (s.len() % 4 != 1).then_some(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// Unpadded base64url, for building test JWTs.
    fn b64url(bytes: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |acc, (i, &b)| acc | u32::from(b) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            }
        }
        out
    }

    /// An unsigned, made-up JWT with the given payload.
    fn jwt(payload: &Value) -> String {
        format!(
            "{}.{}.{}",
            b64url(br#"{"alg":"none","typ":"JWT"}"#),
            b64url(payload.to_string().as_bytes()),
            "c2lnLWNhbmFyeQ"
        )
    }

    const NOW: i64 = 1_800_000_000;
    const RT: &str = "rt-canary-0123456789abcdefghij";

    /// The shape `codex login` writes (openai/codex b016cd1847 `login/src/auth/storage.rs`
    /// `AuthDotJson`, `login/src/token_data.rs` `TokenData`), with canary values.
    fn login(access_exp: Value) -> Value {
        json!({
            "OPENAI_API_KEY": null,
            "tokens": {
                "id_token": jwt(&json!({"email": "canary@example.invalid", "exp": NOW + 3600})),
                "access_token": jwt(&json!({"sub": "canary", "exp": access_exp})),
                "refresh_token": RT,
                "account_id": "00000000-0000-0000-0000-000000000000",
                "login_owner_id": "owner-canary"
            },
            "last_refresh": "2026-12-01T00:00:00Z",
            "some_future_field": {"kept": [1, 2, 3]}
        })
    }

    fn bytes(v: &Value) -> Vec<u8> {
        serde_json::to_vec_pretty(v).unwrap()
    }

    #[test]
    fn the_run_copy_has_no_refresh_token_and_keeps_everything_else() {
        let src = login(json!(NOW + 10 * 3600));
        let out = run_login(&bytes(&src), NOW + 3600).unwrap();
        assert!(
            !String::from_utf8_lossy(&out).contains(RT),
            "the refresh token reached the run"
        );
        let mut expected = src.clone();
        expected["tokens"]["refresh_token"] = json!("");
        assert_eq!(serde_json::from_slice::<Value>(&out).unwrap(), expected);
    }

    #[test]
    fn a_login_expiring_before_the_run_can_finish_is_refused() {
        let need = NOW + 3600;
        let at = |exp: i64| run_login(&bytes(&login(json!(exp))), need);
        assert_eq!(at(need), Err(RunLoginError::Expiring { exp: need }));
        assert_eq!(at(NOW - 1), Err(RunLoginError::Expiring { exp: NOW - 1 }));
        assert!(at(need + 1).is_ok());
    }

    #[test]
    fn needed_until_covers_the_deadline_codex_refresh_window_and_start_slack() {
        assert_eq!(
            needed_until(NOW, Duration::from_secs(600)),
            NOW + 600 + 5 * 60 + 60
        );
        assert_eq!(needed_until(NOW, Duration::MAX), i64::MAX);
    }

    /// Anything other than the shape Codex writes is refused, never copied raw.
    #[test]
    fn unexpected_shapes_fail_closed() {
        let future = json!(NOW + 10 * 3600);
        let with = |f: &dyn Fn(&mut Value)| {
            let mut v = login(future.clone());
            f(&mut v);
            bytes(&v)
        };
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("not json", b"not json".to_vec()),
            ("array", b"[]".to_vec()),
            ("tokens is a string", with(&|v| v["tokens"] = json!("x"))),
            (
                "no refresh_token",
                with(&|v| {
                    v["tokens"].as_object_mut().unwrap().remove("refresh_token");
                }),
            ),
            (
                "refresh_token null",
                with(&|v| v["tokens"]["refresh_token"] = Value::Null),
            ),
            (
                "no access_token",
                with(&|v| {
                    v["tokens"].as_object_mut().unwrap().remove("access_token");
                }),
            ),
            (
                "access_token not a jwt",
                with(&|v| v["tokens"]["access_token"] = json!("opaque-token-0123456789")),
            ),
            (
                "access_token with an empty signature",
                with(&|v| {
                    let t = jwt(&json!({"exp": NOW + 36000}));
                    let unsigned = &t[..t.rfind('.').unwrap() + 1];
                    v["tokens"]["access_token"] = json!(unsigned);
                }),
            ),
            (
                "payload not base64url",
                with(&|v| v["tokens"]["access_token"] = json!("eyJh.*not-b64*.sig")),
            ),
            (
                "no exp",
                with(&|v| v["tokens"]["access_token"] = json!(jwt(&json!({"sub": "x"})))),
            ),
            (
                "exp a string",
                with(&|v| {
                    v["tokens"]["access_token"] = json!(jwt(&json!({"exp": "1900000000"})));
                }),
            ),
            (
                "exp beyond year 9999",
                with(&|v| {
                    v["tokens"]["access_token"] = json!(jwt(&json!({"exp": 253_402_300_800_i64})));
                }),
            ),
            (
                "payload not an object",
                with(&|v| {
                    v["tokens"]["access_token"] = json!(jwt(&json!([NOW + 36000])));
                }),
            ),
            (
                "padded payload",
                with(&|v| {
                    let t = jwt(&json!({"exp": NOW + 36000}));
                    let mut parts: Vec<&str> = t.split('.').collect();
                    let padded = format!("{}==", parts[1]);
                    parts[1] = &padded;
                    v["tokens"]["access_token"] = json!(parts.join("."));
                }),
            ),
            (
                "exp a float",
                with(&|v| {
                    v["tokens"]["access_token"] = json!(jwt(&json!({"exp": 1.9e9})));
                }),
            ),
        ];
        for (name, src) in cases {
            assert!(
                matches!(run_login(&src, NOW), Err(RunLoginError::Malformed(_))),
                "{name}"
            );
        }
    }

    /// An API-key login has no token to strip and none that expires.
    #[test]
    fn a_login_without_tokens_is_copied_unchanged() {
        for src in [
            br#"{"OPENAI_API_KEY": "placeholder"}"#.to_vec(),
            br#"{"OPENAI_API_KEY": "placeholder", "tokens": null}"#.to_vec(),
        ] {
            assert_eq!(run_login(&src, NOW).unwrap(), src);
        }
    }

    #[test]
    fn errors_carry_no_part_of_a_token() {
        let err = run_login(&bytes(&login(json!(NOW))), NOW + 3600).unwrap_err();
        let shown = format!("{err:?}");
        assert!(
            !shown.contains("rt-canary") && !shown.contains("eyJ"),
            "{shown}"
        );
    }
}

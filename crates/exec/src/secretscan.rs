//! Token-shaped strings in the added lines of a unified diff.
//!
//! Only added lines are scanned: a secret that the candidate removes is not a leak. Lines are
//! classified by parsing hunk headers, so an added line whose own text starts with `++` is
//! content, not a `+++` file header.

/// One rule matched on one added line. `line` is the 1-based line in the new file, or 0 when
/// the `+` line was not inside a well-formed hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretHit {
    pub file: String,
    pub line: u32,
    pub rule: &'static str,
}

/// Minimum length of the token body after a known key prefix, and of a JSON token value.
const MIN_TOKEN_CHARS: usize = 20;

/// Key prefixes. OpenAI's and GitHub's are the ones Codex's own credential broker recognises
/// (openai/codex b016cd1847 `codex-rs/network-proxy/src/credential_broker/providers/`
/// `openai.rs` and `github.rs`); Anthropic API keys and Claude Code's OAuth tokens share
/// `sk-ant-`. Every `sk-…` prefix here is also listed in [`SK_SPECIFIC`].
const PREFIX_RULES: &[(&str, &str)] = &[
    ("sk-ant-", "anthropic-key"),
    ("sk-proj-", "openai-project-key"),
    ("sk-or-", "openrouter-key"),
    ("sk-svcacct-", "openai-key"),
    ("sk-admin-", "openai-key"),
    ("ghp_", "github-token"),
    ("gho_", "github-token"),
    ("ghu_", "github-token"),
    ("ghs_", "github-token"),
    ("ghr_", "github-token"),
    ("github_pat_", "github-token"),
];

/// `sk-…` prefixes with a rule of their own: a bare `sk-` key (OpenAI's legacy and user keys)
/// is reported only where none of these starts, so one key is one hit.
const SK_SPECIFIC: &[&str] = &["sk-ant-", "sk-proj-", "sk-or-", "sk-svcacct-", "sk-admin-"];

/// Endings of a key name (lowercased, `_`, `-` and `.` removed) whose assigned value is a
/// credential: `OPENAI_API_KEY`, `apiKey`, `experimental_bearer_token`, `client_secret`,
/// `aws_secret_access_key`, `JWT_SIGNING_KEY`, `db.password`. A bare `key` is not one
/// (`cache_key`, `primary_key`).
const SECRET_KEY_ENDINGS: &[&str] = &[
    "apikey",
    "token",
    "secret",
    "secretkey",
    "accesskey",
    "privatekey",
    "authkey",
    "signingkey",
    "password",
    "passwd",
];

/// JSON keys whose string value is a credential. camelCase as Claude Code stores them;
/// snake_case as Codex's `auth.json` stores them (openai/codex
/// `codex-rs/login/src/token_data.rs`, `TokenData`).
const JSON_TOKEN_KEYS: &[&str] = &[
    "accessToken",
    "refreshToken",
    "access_token",
    "refresh_token",
    "id_token",
];

/// Minimum length of a JWT header and of its payload. Both are base64url JSON objects, so
/// both start with `eyJ` (`{"`); a real header alone is over 30 characters.
const MIN_JWT_SEGMENT_CHARS: usize = 10;

/// Every rule hit on every added line of `diff`, in diff order (one hit per rule per line).
pub fn scan_for_secrets(diff: &str) -> Vec<SecretHit> {
    let mut hits = Vec::new();
    let mut file = String::new();
    let (mut old_left, mut new_left, mut new_line) = (0u32, 0u32, 0u32);

    for line in diff.split('\n') {
        if old_left > 0 || new_left > 0 {
            match line.as_bytes().first() {
                Some(b'+') => {
                    record(&mut hits, &file, new_line, &line[1..]);
                    new_left = new_left.saturating_sub(1);
                    new_line = new_line.saturating_add(1);
                    continue;
                }
                Some(b'-') => {
                    old_left = old_left.saturating_sub(1);
                    continue;
                }
                // An empty line is a context line whose trailing space was stripped.
                Some(b' ') | None => {
                    old_left = old_left.saturating_sub(1);
                    new_left = new_left.saturating_sub(1);
                    new_line = new_line.saturating_add(1);
                    continue;
                }
                Some(b'\\') => continue, // "\ No newline at end of file"
                // Malformed hunk: fall through and treat the line as a header.
                Some(_) => {
                    old_left = 0;
                    new_left = 0;
                }
            }
        }
        if line.starts_with("diff ") {
            file.clear();
        } else if let Some(name) = line.strip_prefix("+++ ") {
            file = header_path(name);
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            if let Some((old, new)) = hunk_ranges(rest) {
                old_left = old.1;
                new_left = new.1;
                new_line = new.0;
            }
        } else if let Some(text) = line.strip_prefix('+') {
            // Outside any hunk: still an added line as far as we can tell; fail towards finding.
            record(&mut hits, &file, 0, text);
        }
    }
    hits
}

/// Every check below is linear in the length of `text`: the diff is agent-controlled, so a
/// check that re-reads the rest of the line from every match would let one long line stall
/// the scan. A threshold check stops at its first match whose run is long enough, so it reads
/// fewer than the threshold for each match that fails. A check that can fail after a long run
/// (an assignment, a JWT) skips the matches inside a run it has already read, which would end
/// the same way.
fn record(hits: &mut Vec<SecretHit>, file: &str, line: u32, text: &str) {
    let mut push = |rule: &'static str| {
        // This line's hits are the last ones pushed.
        if !hits
            .iter()
            .rev()
            .take_while(|h| h.line == line && h.file == file)
            .any(|h| h.rule == rule)
        {
            hits.push(SecretHit {
                file: file.to_owned(),
                line,
                rule,
            });
        }
    };
    let bytes = text.as_bytes();
    for &(prefix, rule) in PREFIX_RULES {
        let found = text.match_indices(prefix).any(|(at, _)| {
            at_word_start(bytes, at)
                && token_run(&bytes[at + prefix.len()..], is_token_char) >= MIN_TOKEN_CHARS
        });
        if found {
            push(rule);
        }
    }
    if text.match_indices("AKIA").any(|(at, _)| {
        token_run(&bytes[at + 4..], |c| {
            c.is_ascii_digit() || c.is_ascii_uppercase()
        }) >= 16
    }) {
        push("aws-access-key");
    }
    if text
        .find("-----BEGIN ")
        .is_some_and(|at| text[at..].contains("PRIVATE KEY-----"))
    {
        push("private-key");
    }
    if text.match_indices("sk-").any(|(at, _)| {
        at_word_start(bytes, at)
            && !SK_SPECIFIC.iter().any(|p| text[at..].starts_with(p))
            && token_run(&bytes[at + 3..], is_token_char) >= MIN_TOKEN_CHARS
    }) {
        push("openai-key");
    }
    if JSON_TOKEN_KEYS.iter().any(|key| {
        text.match_indices(key).any(|(at, _)| {
            at_word_start(bytes, at) && json_value_len(&bytes[at + key.len()..]) >= MIN_TOKEN_CHARS
        })
    }) {
        push("json-token");
    }
    let mut i = 0;
    while i < bytes.len() {
        if !matches!(bytes[i], b'=' | b':') {
            i += 1;
            continue;
        }
        let (found, resume) = assignment_at(bytes, i);
        match found {
            Some(Assignment::QuotedKeyColon) => push("json-token"),
            Some(Assignment::Other) => push("assigned-secret"),
            None => {}
        }
        i = resume;
    }
    let mut read_to = 0;
    if text.match_indices("eyJ").any(|(at, _)| {
        if at < read_to {
            return false;
        }
        let (jwt, header_end) = jwt_at(bytes, at);
        read_to = header_end;
        jwt
    }) {
        push("jwt");
    }
}

/// Whether a JWT starts at `at`: `<header>.<payload>`, where the header and the payload each
/// start with `eyJ` and have at least [`MIN_JWT_SEGMENT_CHARS`] base64url characters. The
/// signature is not required, so a token with its signature cut off still counts. Not
/// anchored to a word start, so a character glued in front of the token does not hide it.
/// Also returns where the header run ends: an `eyJ` inside that run has the same end, `.` and
/// payload and a shorter header, so it is a JWT only if this one is.
fn jwt_at(bytes: &[u8], at: usize) -> (bool, usize) {
    let header = token_run(&bytes[at..], is_token_char);
    let end = at + header;
    if header < MIN_JWT_SEGMENT_CHARS || bytes.get(end) != Some(&b'.') {
        return (false, end);
    }
    let rest = &bytes[end + 1..];
    let jwt = rest.starts_with(b"eyJ") && token_run(rest, is_token_char) >= MIN_JWT_SEGMENT_CHARS;
    (jwt, end)
}

enum Assignment {
    /// `"key": "value"`: JSON, reported as `json-token`.
    QuotedKeyColon,
    /// `KEY=value`, `key = "value"`, `key: value`, `key := "value"`.
    Other,
}

/// Whether the separator at `sep` (`=` or `:`) assigns a credential-shaped value to a key
/// ending in one of [`SECRET_KEY_ENDINGS`]. Comparisons (`==`, `!=`, `<=`, `>=`) and `=>`
/// are not assignments. The value is a quoted string that is entirely
/// [`credential_shaped`], or an unquoted one ending the line or followed by whitespace or
/// `,;#)]}`, so `token = read_token_v2(…)` and `token = cfg.value` are not values.
///
/// Also returns where to look for the next separator. After an unquoted value it skips the
/// separators inside the value but its last character: such a separator's value is the rest
/// of this one, with the same end and no more characters, so it can match only if this one
/// did. The last character is kept because its value starts after this one and may be quoted.
/// Quoted values need no skip: they start after a quote and contain none, so no two overlap.
fn assignment_at(bytes: &[u8], sep: usize) -> (Option<Assignment>, usize) {
    let resume = sep + 1;
    match assignment_value(bytes, sep) {
        Some((found, Some(bare_end))) => (found, bare_end.saturating_sub(1).max(resume)),
        Some((found, None)) => (found, resume),
        None => (None, resume),
    }
}

/// [`assignment_at`] without the resume point: `None` if no value was read, else whether it
/// matched and, for an unquoted value, where it ends.
fn assignment_value(bytes: &[u8], sep: usize) -> Option<(Option<Assignment>, Option<usize>)> {
    let next = bytes.get(sep + 1).copied();
    let prev = sep.checked_sub(1).map(|p| bytes[p]);
    let mut key_end = sep;
    // A `:` separator needs no check: the name before the second `:` of `::` or `:=` is
    // empty, and an unquoted value never contains `:`.
    if bytes[sep] == b'=' {
        if matches!(next, Some(b'=' | b'>')) || matches!(prev, Some(b'=' | b'!' | b'<' | b'>')) {
            return None;
        }
        if prev == Some(b':') {
            key_end -= 1; // Go's `:=`
        }
    }
    // The key: optional whitespace, an optional closing quote, then a name.
    let mut k = key_end;
    while k > 0 && matches!(bytes[k - 1], b' ' | b'\t') {
        k -= 1;
    }
    let quote = match k.checked_sub(1).map(|p| bytes[p]) {
        Some(q @ (b'"' | b'\'')) => {
            k -= 1;
            Some(q)
        }
        _ => None,
    };
    let name_end = k;
    while k > 0 && is_key_char(bytes[k - 1]) {
        k -= 1;
    }
    if k == name_end {
        return None;
    }
    match quote {
        Some(q) => {
            if k == 0 || bytes[k - 1] != q {
                return None;
            }
        }
        None => {
            if k > 0 && matches!(bytes[k - 1], b'"' | b'\'') {
                return None;
            }
        }
    }
    let name: String = bytes[k..name_end]
        .iter()
        .filter(|c| !matches!(c, b'_' | b'-' | b'.'))
        .map(|c| char::from(c.to_ascii_lowercase()))
        .collect();
    if !SECRET_KEY_ENDINGS.iter().any(|e| name.ends_with(e)) {
        return None;
    }
    // The value.
    let mut v = sep + 1;
    while bytes.get(v).is_some_and(|c| *c == b' ' || *c == b'\t') {
        v += 1;
    }
    let (shaped, bare_end) = match bytes.get(v) {
        Some(&q @ (b'"' | b'\'')) => {
            let body = &bytes[v + 1..];
            let len = token_run(body, |c| is_token_char(c) || b"./+=~:".contains(&c));
            (
                body.get(len) == Some(&q) && credential_shaped(&body[..len]),
                None,
            )
        }
        _ => {
            let body = &bytes[v..];
            let len = token_run(body, |c| is_token_char(c) || b"/+=~".contains(&c));
            let ends = body
                .get(len)
                .is_none_or(|c| c.is_ascii_whitespace() || b",;#)]}".contains(c));
            (ends && credential_shaped(&body[..len]), Some(v + len))
        }
    };
    let found = shaped.then(|| match (quote, bytes[sep]) {
        (Some(_), b':') => Assignment::QuotedKeyColon,
        _ => Assignment::Other,
    });
    Some((found, bare_end))
}

/// At least [`MIN_TOKEN_CHARS`] characters with a letter and a digit, so a placeholder such as
/// `your-api-key-goes-here` is not a credential.
fn credential_shaped(v: &[u8]) -> bool {
    v.len() >= MIN_TOKEN_CHARS
        && v.iter().any(u8::is_ascii_digit)
        && v.iter().any(u8::is_ascii_alphabetic)
}

fn is_key_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')
}

fn is_token_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn at_word_start(bytes: &[u8], at: usize) -> bool {
    at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_')
}

fn token_run(bytes: &[u8], ok: impl Fn(u8) -> bool) -> usize {
    bytes.iter().take_while(|&&c| ok(c)).count()
}

/// After a key name: optional closing quote, `:`, then a double-quoted value. Returns the
/// value's length in bytes (to the closing quote or end of line), or 0 if the shape differs.
fn json_value_len(rest: &[u8]) -> usize {
    let mut i = 0;
    if rest.first() == Some(&b'"') {
        i += 1;
    }
    let skip_ws = |mut i: usize| {
        while rest.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
            i += 1;
        }
        i
    };
    i = skip_ws(i);
    if rest.get(i) != Some(&b':') {
        return 0;
    }
    i = skip_ws(i + 1);
    if rest.get(i) != Some(&b'"') {
        return 0;
    }
    let value = &rest[i + 1..];
    let mut len = 0;
    while len < value.len() {
        match value[len] {
            b'\\' => len += 2,
            b'"' => break,
            _ => len += 1,
        }
    }
    len.min(value.len())
}

/// `-a,b +c,d @@ ...` => ((a, b), (c, d)); a missing count is 1.
type Range = (u32, u32);
fn hunk_ranges(rest: &str) -> Option<(Range, Range)> {
    let mut parts = rest.split(' ');
    let old = range(parts.next()?.strip_prefix('-')?)?;
    let new = range(parts.next()?.strip_prefix('+')?)?;
    Some((old, new))
}

fn range(s: &str) -> Option<Range> {
    match s.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((s.parse().ok()?, 1)),
    }
}

/// `b/path`, `"b/quoted\tpath"` or `/dev/null` (Git appends a tab to names with spaces).
fn header_path(name: &str) -> String {
    let name = name.strip_suffix('\t').unwrap_or(name);
    let name = match name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) {
        Some(quoted) => unquote(quoted),
        None => name.to_owned(),
    };
    match name.strip_prefix("b/") {
        Some(path) => path.to_owned(),
        None => name,
    }
}

/// Git's C-style path quoting: `\\`, `\"`, `\t`, `\n`, and `\ooo` octal bytes.
fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 == b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        let c = b[i + 1];
        let octal = b
            .get(i + 1..i + 4)
            .filter(|d| d.iter().all(|x| (b'0'..=b'7').contains(x)));
        if let Some(d) = octal {
            let v = d.iter().fold(0u16, |acc, x| acc * 8 + u16::from(x - b'0'));
            out.push(u8::try_from(v).unwrap_or(b'?'));
            i += 4;
            continue;
        }
        out.push(match c {
            b't' => b'\t',
            b'n' => b'\n',
            b'r' => b'\r',
            other => other,
        });
        i += 2;
    }
    String::from_utf8_lossy(&out).into_owned()
}

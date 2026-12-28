pub const API_VERSION: &str = "5.207";
pub const API_HOST: &str = "https://api.vk.ru/method/";
pub const REQUEST_TIMEOUT_SECS: u64 = 20;
pub const PLAY_MAX_BYTES: usize = 40 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: u64 = 16 * 1024 * 1024;
pub const DEFAULT_ANDROID_UA: &str = "VKAndroidApp/8.154-99999 (Android 12; SDK 32; arm64-v8a; Pixel 6; ru; 2960x1440)";
// Authorize URL from HromasDev/vkord (Tauri VK player), verified for this project.
pub const AUTH_URL: &str = "https://oauth.vk.com/authorize?client_id=6287487&scope=1073737727&redirect_uri=https://oauth.vk.com/blank.html&display=page&response_type=token";

use anyhow::{anyhow, Context, Result};

use serde::Deserialize;
use serde_json::Value;
use std::fmt;
use std::time::Duration;

#[derive(Debug, Deserialize)]
pub struct VkResponse<T> {
    pub response: Option<T>,
    pub error: Option<VkError>,
}

#[derive(Debug, Deserialize)]
pub struct AudioGetResponse {
    pub count: Option<u64>,
    pub items: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
pub struct PlaylistsGetResponse {
    pub count: Option<u64>,
    pub items: Option<Vec<Value>>,
}

#[derive(Debug, Deserialize)]
pub struct VkError {
    pub error_code: Option<i64>,
    pub error_msg: Option<String>,
}

#[derive(Debug)]
pub struct VkApiError {
    pub code: i64,
    pub msg: String,
}

impl fmt::Display for VkApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} VK API {}: {}", self.code, self.msg)
    }
}

impl std::error::Error for VkApiError {}

pub fn is_auth_error(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<VkApiError>()
            .map(|e| e.code == 5 || e.code == 15)
            .unwrap_or(false)
    })
}

#[derive(Clone, Debug)]
pub struct Track {
    pub owner_id: i64,
    pub id: i64,
    pub access_key: Option<String>,
    pub artist: String,
    pub title: String,
    pub duration_secs: Option<u64>,
    pub url: Option<String>,
    pub fallback_url: Option<String>,
    pub cover_small: Option<String>,
    pub cover_medium: Option<String>,
}

impl Track {
    pub fn from_value(item: &Value) -> Self {
        let access_key = match item.get("access_key") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let thumb = item.get("album").and_then(|album| album.get("thumb"));
        Self {
            owner_id: item.get("owner_id").and_then(Value::as_i64).unwrap_or(0),
            id: item.get("id").and_then(Value::as_i64).unwrap_or(0),
            access_key,
            artist: string_field(item, "artist"),
            title: string_field(item, "title"),
            duration_secs: duration_secs(item, "duration"),
            url: item.get("url").and_then(Value::as_str).map(|s| s.to_string()),
            fallback_url: item.get("audio_streams").and_then(Value::as_array).and_then(|streams| {
                streams.iter()
                    .filter(|s| s.get("type").and_then(Value::as_str) == Some("mp3"))
                    .find_map(|s| s.get("url").and_then(Value::as_str).filter(|u| !u.is_empty()))
                    .map(str::to_string)
            }),
            cover_small: thumb.and_then(|t| thumb_url(t, &["photo_135", "photo_68", "photo_270"]))
                .or_else(|| flat_url(item, "cover_small")),
            cover_medium: thumb.and_then(|t| thumb_url(t, &["photo_300", "photo_270", "photo_135"]))
                .or_else(|| flat_url(item, "cover_medium")),
        }
    }

    pub fn is_playable(&self) -> bool {
        self.url.as_deref().map(|u| !u.trim().is_empty()).unwrap_or(false)
    }
}

#[derive(Clone, Debug)]
pub struct Playlist {
    pub owner_id: i64,
    pub id: i64,
    pub access_key: Option<String>,
    pub title: String,
    pub count: Option<u64>,
    pub cover_small: Option<String>,
    pub cover_medium: Option<String>,
}

impl Playlist {
    pub fn from_value(item: &Value) -> Option<Self> {
        let owner_id = item.get("owner_id").and_then(Value::as_i64)?;
        let id = item.get("id").and_then(Value::as_i64)?;
        let title = string_field(item, "title");
        let count = match item.get("count") {
            Some(Value::Number(n)) => n.as_u64(),
            _ => None,
        };
        let access_key = match item.get("access_key") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        };
        let photo = item.get("photo");
        let cover_small = photo.and_then(|p| thumb_url(p, &["photo_135", "photo_68", "photo_270"]))
            .or_else(|| flat_url(item, "cover_small"));
        let cover_medium = photo.and_then(|p| thumb_url(p, &["photo_300", "photo_270", "photo_135"]))
            .or_else(|| flat_url(item, "cover_medium"));
        Some(Self { owner_id, id, access_key, title, count, cover_small, cover_medium })
    }
}

fn thumb_url(container: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| match container.get(*key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    })
}

fn flat_url(item: &Value, key: &str) -> Option<String> {
    match item.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        _ => None,
    }
}

pub fn build_client(user_agent: &str) -> Result<reqwest::blocking::Client> {
    static CLIENT: std::sync::Mutex<Option<(String, reqwest::blocking::Client)>> = std::sync::Mutex::new(None);
    let mut guard = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((ua, client)) = guard.as_ref()
        && ua == user_agent {
            return Ok(client.clone());
        }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .user_agent(user_agent)
        .build()
        .context("\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{0441}\u{043e}\u{0437}\u{0434}\u{0430}\u{0442}\u{044c} HTTP-\u{043a}\u{043b}\u{0438}\u{0435}\u{043d}\u{0442}")?;
    *guard = Some((user_agent.to_string(), client.clone()));
    Ok(client)
}

pub fn vk_call<T: for<'de> Deserialize<'de>>(
    client: &reqwest::blocking::Client,
    token: &str,
    method: &str,
    params: &[(&str, &str)],
) -> Result<T> {
    let mut query: Vec<(&str, &str)> = Vec::with_capacity(params.len() + 2);
    query.push(("access_token", token));
    query.push(("v", API_VERSION));
    query.extend_from_slice(params);
    let url = reqwest::Url::parse_with_params(&format!("{API_HOST}{method}"), &query)
        .context("\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{0441}\u{043e}\u{0431}\u{0440}\u{0430}\u{0442}\u{044c} URL VK API")?;
    let response = send_with_retry(|| client.get(url.clone()))
        .with_context(|| format!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430}: {method}"))?;
    let status = response.status();
    if !status.is_success() {
        let code = status.as_u16();
        return Err(anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043a}\u{043e}\u{0434} {code})"));
    }
    if response.content_length().map(|len| len > MAX_RESPONSE_BYTES).unwrap_or(false) {
        return Err(anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})"));
    }
    let body: Value = response
        .json()
        .map_err(map_reqwest_error)
        .with_context(|| format!("\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{0440}\u{0430}\u{0437}\u{043e}\u{0431}\u{0440}\u{0430}\u{0442}\u{044c} JSON: {method}"))?;
    let parsed: VkResponse<T> = serde_json::from_value(body)
        .with_context(|| format!("\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{043f}\u{0440}\u{043e}\u{0447}\u{0438}\u{0442}\u{0430}\u{0442}\u{044c} \u{043e}\u{0442}\u{0432}\u{0435}\u{0442}: {method}"))?;
    if let Some(err) = parsed.error {
        if err.error_code == Some(14) {
            return Err(anyhow!("VK \u{0442}\u{0440}\u{0435}\u{0431}\u{0443}\u{0435}\u{0442} \u{043a}\u{0430}\u{043f}\u{0447}\u{0443}, \u{043f}\u{043e}\u{043f}\u{0440}\u{043e}\u{0431}\u{0443}\u{0439}\u{0442}\u{0435} \u{043f}\u{043e}\u{0437}\u{0436}\u{0435}"));
        }
        let code = err.error_code.unwrap_or(0);
        let msg = err.error_msg.unwrap_or_else(|| "<missing>".to_string());
        return Err(anyhow::Error::new(VkApiError { code, msg: sanitize_output(&msg) }));
    }
    parsed
        .response
        .ok_or_else(|| anyhow!("\u{0412} \u{043e}\u{0442}\u{0432}\u{0435}\u{0442}\u{0435} VK API \u{043d}\u{0435}\u{0442} \u{043f}\u{043e}\u{043b}\u{044f} response: {method}"))
}

pub fn send_with_retry(build: impl Fn() -> reqwest::blocking::RequestBuilder) -> Result<reqwest::blocking::Response> {
    let mut attempt: u64 = 0;
    loop {
        match build().send() {
            Ok(resp) => return Ok(resp),
            Err(e) => {
                if attempt >= 2 || !(e.is_timeout() || e.is_connect()) {
                    return Err(map_reqwest_error(e));
                }
                attempt += 1;
                std::thread::sleep(Duration::from_millis(400 * attempt));
            }
        }
    }
}

pub fn map_reqwest_error(err: reqwest::Error) -> anyhow::Error {
    let err = err.without_url();
    if let Some(status) = err.status() {
        anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043a}\u{043e}\u{0434} {})", status.as_u16())

    } else if err.is_timeout() {
        anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0442}\u{0430}\u{0439}\u{043c}\u{0430}\u{0443}\u{0442})")
    } else if err.is_connect() {
        anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043d}\u{0435}\u{0442} \u{0441}\u{043e}\u{0435}\u{0434}\u{0438}\u{043d}\u{0435}\u{043d}\u{0438}\u{044f})")
    } else if err.is_decode() {
        anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})")
    } else {
        anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430}")
    }
}

pub fn sanitize_output(input: &str) -> String {
    let mut out = redact_urls(input);
    if let Ok(token) = std::env::var("VK_TOKEN") {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            out = out.replace(trimmed, "<redacted>");
        }
    }
    if let Some(token) = crate::storage::saved_token_for_redaction() {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            out = out.replace(trimmed, "<redacted>");
        }
    }
    out
}

pub fn redact_urls(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        if rest.starts_with("http://") || rest.starts_with("https://") {
            out.push_str("<url>");
            let end = rest
                .char_indices()
                .find(|&(_, ch)| {
                    ch.is_whitespace() || matches!(ch, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | ',')
                })
                .map(|(idx, _)| idx)
                .unwrap_or(rest.len());
            rest = &rest[end..];
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

pub fn string_field(item: &Value, key: &str) -> String {
    match item.get(key) {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(Value::String(_)) => "<empty>".to_string(),
        Some(_) => "<invalid>".to_string(),
        None => "<missing>".to_string(),
    }
}

pub fn duration_secs(item: &Value, key: &str) -> Option<u64> {
    match item.get(key) {
        Some(Value::Number(n)) => {
            if let Some(secs) = n.as_u64() {
                Some(secs)
            } else if let Some(secs) = n.as_i64() {
                if secs >= 0 { Some(secs as u64) } else { None }
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn format_mm_ss(total_secs: u64) -> String {
    let minutes = total_secs / 60;
    let seconds = total_secs % 60;
    format!("{minutes:02}:{seconds:02}")
}

pub fn extract_access_token(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(url) = reqwest::Url::parse(trimmed) {
        if let Some((_, v)) = url.query_pairs().find(|(k, _)| k == "access_token") {
            let t = v.to_string();
            if !t.is_empty() {
                return Some(t);
            }
        }
        if let Some(fragment) = url.fragment() {
            for part in fragment.split('&') {
                let mut kv = part.splitn(2, '=');
                if let (Some(k), Some(v)) = (kv.next(), kv.next())
                    && k == "access_token" && !v.is_empty() {
                        return Some(v.to_string());
                    }
            }
        }
    }
    if trimmed.contains("access_token=") {
        for part in trimmed.split(['?', '#', '&']) {
            let mut kv = part.splitn(2, '=');
            if let (Some(k), Some(v)) = (kv.next(), kv.next())
                && k == "access_token" && !v.is_empty() {
                    return Some(v.to_string());
                }
        }
    }
    let looks_like_token = trimmed.len() >= 20
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if looks_like_token {
        return Some(trimmed.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{extract_access_token, redact_urls, Track};

    #[test]
    fn track_keeps_only_the_first_mp3_fallback() {
        let with = serde_json::json!({"id": 1, "owner_id": 2, "audio_streams": [
            {"type": "hls", "url": "h"}, {"type": "mp3", "url": ""}, {"type": "mp3", "url": "m"}
        ]});
        assert_eq!(super::Track::from_value(&with).fallback_url.as_deref(), Some("m"));
        let without = serde_json::json!({"id": 1, "owner_id": 2});
        assert_eq!(super::Track::from_value(&without).fallback_url, None);
    }

    #[test]
    fn parses_track_covers_from_album_thumb() {
        let item = serde_json::json!({
            "owner_id": 1,
            "id": 2,
            "artist": "A",
            "title": "T",
            "album": {
                "thumb": {
                    "photo_68": "http://s68",
                    "photo_135": "http://s135",
                    "photo_270": "http://m270",
                    "photo_300": "http://m300"
                }
            }
        });
        let track = Track::from_value(&item);
        assert_eq!(track.cover_small.as_deref(), Some("http://s135"));
        assert_eq!(track.cover_medium.as_deref(), Some("http://m300"));
    }

    #[test]
    fn parses_track_without_album_thumb() {
        let item = serde_json::json!({
            "owner_id": 1,
            "id": 2,
            "artist": "A",
            "title": "T"
        });
        let track = Track::from_value(&item);
        assert_eq!(track.cover_small, None);
        assert_eq!(track.cover_medium, None);
    }

    #[test]
    fn extracts_token_from_query_url() {
        assert_eq!(
            extract_access_token("https://oauth.vk.com/blank.html#access_token=vk1.a.abc&expires_in=0"),
            Some("vk1.a.abc".to_string())
        );
        assert_eq!(
            extract_access_token("https://x/?access_token=shorttoken"),
            Some("shorttoken".to_string())
        );
    }

    #[test]
    fn extracts_plain_token_only_when_valid() {
        let token = "vk1.a.abcdefghijklmnopqrstuvwxyz0123456789_-";
        assert_eq!(extract_access_token(token), Some(token.to_string()));
        assert_eq!(extract_access_token("abc"), None);
        assert_eq!(extract_access_token("not a token"), None);
        assert_eq!(extract_access_token("https://example.com/abc"), None);
        assert_eq!(extract_access_token("garbage/with/slashes/and/more"), None);
    }

    #[test]
    fn redacts_urls_without_panicking_on_utf8() {
        assert_eq!(redact_urls("see https://example.com/a?b=1 now"), "see <url> now");
        assert_eq!(
            redact_urls("https://example.com/\u{043f}\u{0443}\u{0442}\u{044c}?x=1 rest"),
            "<url> rest"
        );
        assert_eq!(
            redact_urls("\u{041f}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442} https://x.y/\u{4e2d}\u{6587}"),
            "\u{041f}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442} <url>"
        );
    }
}

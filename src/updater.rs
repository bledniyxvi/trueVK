use reqwest::blocking::{Client, ClientBuilder};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const REPO: &str = "bledniyxvi/trueVK";
pub const OLD_PID_ENV: &str = "TRUEVK_OLD_PID";
pub const RELEASES_URL: &str = "https://github.com/bledniyxvi/trueVK/releases/latest";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UPDATE_ERROR_PREFIX: &str = "\u{041E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{044F}: ";
const NO_WRITE_PREFIX: &str = "\u{041D}\u{0435}\u{0442} \u{043F}\u{0440}\u{0430}\u{0432} \u{043D}\u{0430} \u{0437}\u{0430}\u{043F}\u{0438}\u{0441}\u{044C}: ";
const NO_SUITABLE_ASSET: &str = "\u{041D}\u{0435}\u{0442} \u{043F}\u{043E}\u{0434}\u{0445}\u{043E}\u{0434}\u{044F}\u{0449}\u{0435}\u{0433}\u{043E} \u{0444}\u{0430}\u{0439}\u{043B}\u{0430}. \u{041E}\u{0442}\u{043A}\u{0440}\u{044B}\u{0442}\u{0430} \u{0441}\u{0442}\u{0440}\u{0430}\u{043D}\u{0438}\u{0446}\u{0430} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043A}\u{0438}.";
const INVALID_DOWNLOAD: &str = "\u{0421}\u{043A}\u{0430}\u{0447}\u{0430}\u{043D}\u{043D}\u{044B}\u{0439} \u{0444}\u{0430}\u{0439}\u{043B} \u{043F}\u{043E}\u{0432}\u{0440}\u{0435}\u{0436}\u{0434}\u{0451}\u{043D}, \u{043F}\u{043E}\u{043F}\u{0440}\u{043E}\u{0431}\u{0443}\u{0439}\u{0442}\u{0435} \u{0435}\u{0449}\u{0451} \u{0440}\u{0430}\u{0437}.";
const HASH_MISMATCH: &str = "\u{041E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{044F}: \u{043D}\u{0435}\u{0432}\u{0435}\u{0440}\u{043D}\u{0430}\u{044F} \u{043A}\u{043E}\u{043D}\u{0442}\u{0440}\u{043E}\u{043B}\u{044C}\u{043D}\u{0430}\u{044F} \u{0441}\u{0443}\u{043C}\u{043C}\u{0430} SHA-256";

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim();
    let unsigned = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = unsigned.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() { return None; }
    Some((major, minor, patch))
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(remote), Some(current)) => remote > current,
        _ => false,
    }
}

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub setup_url: Option<String>,
    pub setup_digest: Option<String>,
    pub exe_url: Option<String>,
    pub exe_digest: Option<String>,
    pub release_url: String,
}

fn parse_asset_digest(asset: &serde_json::Value) -> Result<Option<String>, String> {
    let Some(raw) = asset.get("digest").and_then(serde_json::Value::as_str) else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let Some((algorithm, hex)) = raw.split_once(':') else {
        return Err(format!("{UPDATE_ERROR_PREFIX}unsupported digest"));
    };
    if !algorithm.eq_ignore_ascii_case("sha256")
        || hex.len() != 64
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(format!("{UPDATE_ERROR_PREFIX}unsupported digest"));
    }
    Ok(Some(hex.to_ascii_lowercase()))
}

fn build_api_client(version: &str) -> Result<Client, String> {
    ClientBuilder::new()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("trueVK/{version}"))
        .build()
        .map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))
}

fn build_download_client(version: &str) -> Result<Client, String> {
    // Blocking reqwest has no separate read_timeout: streaming Read applies `timeout` per read (idle).
    ClientBuilder::new()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .user_agent(format!("trueVK/{version}"))
        .build()
        .map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))
}

pub fn check_latest_release(current_version: &str) -> Result<Option<UpdateInfo>, String> {
    let client = build_api_client(current_version)?;
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let response = client
        .get(&url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    if !response.status().is_success() {
        return Err(format!("{UPDATE_ERROR_PREFIX}HTTP {}", response.status().as_u16()));
    }
    let json: serde_json::Value = response.json().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    let tag = json.get("tag_name").and_then(serde_json::Value::as_str).unwrap_or_default();
    if !is_newer(tag, current_version) {
        return Ok(None);
    }
    let release_url = json
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/latest"));
    let mut setup_url = None;
    let mut setup_digest = None;
    let mut exe_url = None;
    let mut exe_digest = None;
    if let Some(assets) = json.get("assets").and_then(serde_json::Value::as_array) {
        for asset in assets {
            let name = asset.get("name").and_then(serde_json::Value::as_str).unwrap_or_default();
            let download = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            if download.is_empty() { continue; }
            if setup_url.is_none() && name.starts_with("trueVK-Setup-") && name.ends_with(".exe") {
                setup_digest = parse_asset_digest(asset)?;
                setup_url = Some(download.to_string());
            }
            if exe_url.is_none() && name == "truevk.exe" {
                exe_digest = parse_asset_digest(asset)?;
                exe_url = Some(download.to_string());
            }
        }
    }
    Ok(Some(UpdateInfo {
        version: tag.to_string(),
        setup_url,
        setup_digest,
        exe_url,
        exe_digest,
        release_url,
    }))
}

pub fn is_installed_mode() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("unins000.exe")))
        .map(|path| path.exists())
        .unwrap_or(false)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{:02x}", *b)).collect()
}

fn verify_digest(bytes: &[u8], expected: Option<&str>) -> Result<(), String> {
    let Some(expected) = expected else {
        return Ok(());
    };
    if sha256_hex(bytes).eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(HASH_MISMATCH.to_string())
    }
}

fn fetch_asset(version: &str, url: &str, expected_digest: Option<&str>) -> Result<Vec<u8>, String> {
    let client = build_download_client(version)?;
    let mut response = client.get(url).send().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    if !response.status().is_success() {
        return Err(format!("{UPDATE_ERROR_PREFIX}HTTP {}", response.status().as_u16()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if content_type.contains("text/html") {
        return Err(INVALID_DOWNLOAD.to_string());
    }
    let mut bytes = Vec::new();
    response.read_to_end(&mut bytes).map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    if bytes.len() < 1_000_000 || !bytes.starts_with(b"MZ") {
        return Err(INVALID_DOWNLOAD.to_string());
    }
    verify_digest(&bytes, expected_digest)?;
    Ok(bytes)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn restore_old_executable(current: &Path, old_path: &Path) -> Result<(), String> {
    if current.exists() {
        fs::remove_file(current).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
    }
    fs::rename(old_path, current).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))
}

fn swap_new_executable(current: &Path, new_path: &Path, old_path: &Path) -> Result<(), String> {
    if old_path.exists() {
        fs::remove_file(old_path).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
    }
    fs::rename(current, old_path).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
    if let Err(rename_err) = fs::rename(new_path, current) {
        let rollback = restore_old_executable(current, old_path);
        let _ = fs::remove_file(new_path);
        return match rollback {
            Ok(()) => Err(format!("{UPDATE_ERROR_PREFIX}{rename_err}")),
            Err(rollback_err) => Err(format!("{UPDATE_ERROR_PREFIX}{rename_err}; {rollback_err}")),
        };
    }
    Ok(())
}

pub fn cleanup_old_executable() {
    if let Ok(current) = std::env::current_exe() {
        let _ = fs::remove_file(with_suffix(&current, ".old"));
    }
}

fn safe_version(version: &str) -> String {
    version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect()
}

fn open_release(url: &str) -> Result<(), String> {
    let mut command = Command::new("rundll32");
    command.arg("url.dll,FileProtocolHandler").arg(url);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command.spawn().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    Ok(())
}

fn hidden(command: &mut Command) {
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
}

pub fn open_release_page(url: &str) -> Result<(), String> {
    open_release(url)
}

pub fn download_and_launch_update(info: &UpdateInfo) -> Result<(), String> {
    if is_installed_mode()
        && let Some(url) = info.setup_url.as_deref() {
            let bytes = fetch_asset(&info.version, url, info.setup_digest.as_deref())?;
            let path = std::env::temp_dir().join(format!("trueVK-Setup-{}.exe", safe_version(&info.version)));
            fs::write(&path, bytes).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
            let mut command = Command::new(&path);
            command.args(["/SILENT", "/CLOSEAPPLICATIONS"]);
            command.env(OLD_PID_ENV, std::process::id().to_string());
            hidden(&mut command);
            command.spawn().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
            return Ok(());
        }
    if let Some(url) = info.exe_url.as_deref() {
        let current = std::env::current_exe().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
        let new_path = with_suffix(&current, ".new");
        let old_path = with_suffix(&current, ".old");
        let bytes = fetch_asset(&info.version, url, info.exe_digest.as_deref())?;
        if let Err(write_err) = fs::write(&new_path, bytes) {
            let _ = fs::remove_file(&new_path);
            return Err(format!("{NO_WRITE_PREFIX}{write_err}"));
        }
        if let Err(swap_err) = swap_new_executable(&current, &new_path, &old_path) {
            let _ = fs::remove_file(&new_path);
            return Err(swap_err);
        }
        let mut command = Command::new(&current);
        command.env(OLD_PID_ENV, std::process::id().to_string());
        hidden(&mut command);
        if let Err(spawn_err) = command.spawn() {
            let rollback = restore_old_executable(&current, &old_path);
            return match rollback {
                Ok(()) => Err(format!("{UPDATE_ERROR_PREFIX}{spawn_err}")),
                Err(rollback_err) => Err(format!("{UPDATE_ERROR_PREFIX}{spawn_err}; {rollback_err}")),
            };
        }
        return Ok(());
    }
    open_release(&info.release_url)?;
    Err(NO_SUITABLE_ASSET.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semver() {
        assert_eq!(parse_semver("v0.4.1"), Some((0, 4, 1)));
        assert_eq!(parse_semver("0.4.0"), Some((0, 4, 0)));
        assert_eq!(parse_semver("V0.10.0-beta.1"), Some((0, 10, 0)));
        assert_eq!(parse_semver("garbage"), None);
        assert_eq!(parse_semver("v1.2"), None);
        assert_eq!(parse_semver("v1.2.3.4"), None);
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.4.1", "0.4.0"));
        assert!(!is_newer("0.4.0", "v0.4.0"));
        assert!(is_newer("0.10.0", "0.4.9"));
        assert!(!is_newer("garbage", "0.4.0"));
        assert!(!is_newer("0.4.1", "garbage"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "truevk-updater-test-{}-{}-{}",
            name,
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn swaps_executable_and_keeps_old() {
        let dir = temp_dir("swap");
        let current = dir.join("truevk.exe");
        let new_path = dir.join("truevk.exe.new");
        let old_path = dir.join("truevk.exe.old");
        fs::write(&current, b"old").unwrap();
        fs::write(&new_path, b"new").unwrap();
        swap_new_executable(&current, &new_path, &old_path).unwrap();
        assert_eq!(fs::read(&current).unwrap(), b"new");
        assert_eq!(fs::read(&old_path).unwrap(), b"old");
        assert!(!new_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rolls_back_when_new_missing() {
        let dir = temp_dir("rollback");
        let current = dir.join("truevk.exe");
        let new_path = dir.join("truevk.exe.new");
        let old_path = dir.join("truevk.exe.old");
        fs::write(&current, b"old").unwrap();
        assert!(swap_new_executable(&current, &new_path, &old_path).is_err());
        assert_eq!(fs::read(&current).unwrap(), b"old");
        assert!(!old_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restores_old_executable() {
        let dir = temp_dir("restore");
        let current = dir.join("truevk.exe");
        let old_path = dir.join("truevk.exe.old");
        fs::write(&current, b"new").unwrap();
        fs::write(&old_path, b"old").unwrap();
        restore_old_executable(&current, &old_path).unwrap();
        assert_eq!(fs::read(&current).unwrap(), b"old");
        assert!(!old_path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn verifies_sha256_digest() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(verify_digest(b"abc", None).is_ok());
        assert!(verify_digest(
            b"abc",
            Some("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD")
        ).is_ok());
        assert!(verify_digest(b"abc", Some(&sha256_hex(b"other"))).is_err());
    }

    #[test]
    fn parses_asset_digest() {
        assert!(parse_asset_digest(&serde_json::json!({ "digest": "sha256:ABC" })).is_err());
        assert_eq!(parse_asset_digest(&serde_json::json!({})).unwrap(), None);
        let valid = serde_json::json!({
            "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        });
        assert_eq!(
            parse_asset_digest(&valid).unwrap().as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }
}

use reqwest::blocking::{Client, ClientBuilder};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const REPO: &str = "bledniyxvi/trueVK";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const UPDATE_ERROR_PREFIX: &str = "\u{041E}\u{0448}\u{0438}\u{0431}\u{043A}\u{0430} \u{043E}\u{0431}\u{043D}\u{043E}\u{0432}\u{043B}\u{0435}\u{043D}\u{0438}\u{044F}: ";
const NO_WRITE_PREFIX: &str = "\u{041D}\u{0435}\u{0442} \u{043F}\u{0440}\u{0430}\u{0432} \u{043D}\u{0430} \u{0437}\u{0430}\u{043F}\u{0438}\u{0441}\u{044C}: ";
const NO_SUITABLE_ASSET: &str = "\u{041D}\u{0435}\u{0442} \u{043F}\u{043E}\u{0434}\u{0445}\u{043E}\u{0434}\u{044F}\u{0449}\u{0435}\u{0433}\u{043E} \u{0444}\u{0430}\u{0439}\u{043B}\u{0430}. \u{041E}\u{0442}\u{043A}\u{0440}\u{044B}\u{0442}\u{0430} \u{0441}\u{0442}\u{0440}\u{0430}\u{043D}\u{0438}\u{0446}\u{0430} \u{0437}\u{0430}\u{0433}\u{0440}\u{0443}\u{0437}\u{043A}\u{0438}.";
const INVALID_DOWNLOAD: &str = "\u{0421}\u{043A}\u{0430}\u{0447}\u{0430}\u{043D}\u{043D}\u{044B}\u{0439} \u{0444}\u{0430}\u{0439}\u{043B} \u{043F}\u{043E}\u{0432}\u{0440}\u{0435}\u{0436}\u{0434}\u{0451}\u{043D}, \u{043F}\u{043E}\u{043F}\u{0440}\u{043E}\u{0431}\u{0443}\u{0439}\u{0442}\u{0435} \u{0435}\u{0449}\u{0451} \u{0440}\u{0430}\u{0437}.";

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
    pub exe_url: Option<String>,
    pub release_url: String,
}

fn build_client(version: &str) -> Result<Client, String> {
    ClientBuilder::new()
        .timeout(Duration::from_secs(10))
        .user_agent(format!("trueVK/{version}"))
        .build()
        .map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))
}

pub fn check_latest_release(current_version: &str) -> Result<Option<UpdateInfo>, String> {
    let client = build_client(current_version)?;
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
    let mut exe_url = None;
    if let Some(assets) = json.get("assets").and_then(serde_json::Value::as_array) {
        for asset in assets {
            let name = asset.get("name").and_then(serde_json::Value::as_str).unwrap_or_default();
            let download = asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            if download.is_empty() { continue; }
            if setup_url.is_none() && name.starts_with("trueVK-Setup-") && name.ends_with(".exe") {
                setup_url = Some(download.to_string());
            }
            if exe_url.is_none() && name == "truevk.exe" {
                exe_url = Some(download.to_string());
            }
        }
    }
    Ok(Some(UpdateInfo {
        version: tag.to_string(),
        setup_url,
        exe_url,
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

fn fetch_asset(version: &str, url: &str) -> Result<Vec<u8>, String> {
    let client = build_client(version)?;
    let response = client.get(url).send().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    if !response.status().is_success() {
        return Err(format!("{UPDATE_ERROR_PREFIX}HTTP {}", response.status().as_u16()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bytes = response.bytes().map(|b| b.to_vec()).map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
    if content_type.contains("text/html") {
        return Err(INVALID_DOWNLOAD.to_string());
    }
    if bytes.len() < 1_000_000 || !bytes.starts_with(b"MZ") {
        return Err(INVALID_DOWNLOAD.to_string());
    }
    Ok(bytes)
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

pub fn download_and_launch_update(info: &UpdateInfo) -> Result<(), String> {
    if is_installed_mode() {
        if let Some(url) = info.setup_url.as_deref() {
            let bytes = fetch_asset(&info.version, url)?;
            let path = std::env::temp_dir().join(format!("trueVK-Setup-{}.exe", safe_version(&info.version)));
            fs::write(&path, bytes).map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
            let mut command = Command::new(&path);
            command.args(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"]);
            hidden(&mut command);
            command.spawn().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
            return Ok(());
        }
    }
    if let Some(url) = info.exe_url.as_deref() {
        let current = std::env::current_exe().map_err(|e| format!("{UPDATE_ERROR_PREFIX}{e}"))?;
        let mut name = current.as_os_str().to_os_string();
        name.push(".new");
        let new_path = PathBuf::from(name);
        if current.to_string_lossy().contains('"') || new_path.to_string_lossy().contains('"') {
            return Err(format!("{UPDATE_ERROR_PREFIX}invalid path"));
        }
        let bytes = fetch_asset(&info.version, url)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&new_path)
            .map_err(|e| format!("{NO_WRITE_PREFIX}{e}"))?;
        if let Err(e) = file.write_all(&bytes) {
            let _ = fs::remove_file(&new_path);
            return Err(format!("{NO_WRITE_PREFIX}{e}"));
        }
        drop(file);
        let cmd = format!(
            "/C timeout /t 2 /nobreak >nul & move /y \"{}\" \"{}\" & start \"\" \"{}\"",
            new_path.display(),
            current.display(),
            current.display()
        );
        let mut command = Command::new("cmd.exe");
        command.arg(&cmd);
        hidden(&mut command);
        if command.spawn().is_err() {
            let _ = fs::remove_file(&new_path);
            return Err(format!("{UPDATE_ERROR_PREFIX}cmd.exe"));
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
}

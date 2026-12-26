use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const SERVICE: &str = "vkmusic";
const TOKEN_USER: &str = "vk_token";
const UA_USER: &str = "vk_ua";

static REDACTION_TOKEN: OnceLock<Mutex<Option<Option<String>>>> = OnceLock::new();

fn redaction_cache() -> &'static Mutex<Option<Option<String>>> {
    REDACTION_TOKEN.get_or_init(|| Mutex::new(None))
}

fn set_redaction_token(token: Option<String>) {
    let mut guard = redaction_cache().lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(token);
}

type SettingsUpdate = Box<dyn FnOnce(&mut Settings) + Send>;
type CacheUpdate = Box<dyn FnOnce(&mut serde_json::Value) + Send>;

enum WriteJob {
    Settings(SettingsUpdate),
    Cache(CacheUpdate),
    Flush(std::sync::mpsc::Sender<()>),
}

static WRITER: OnceLock<std::sync::mpsc::Sender<WriteJob>> = OnceLock::new();

fn writer() -> &'static std::sync::mpsc::Sender<WriteJob> {
    WRITER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<WriteJob>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut batch = vec![first];
                while let Ok(job) = rx.try_recv() {
                    batch.push(job);
                }
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let sp = settings_path();
                    let cp = cache_path();
                    process_write_batch(batch, sp.as_deref(), cp.as_deref());
                }));
            }
        });
        tx
    })
}

fn process_write_batch(batch: Vec<WriteJob>, settings_file: Option<&Path>, cache_file: Option<&Path>) {
    let mut settings: Option<Settings> = None;
    let mut cache: Option<serde_json::Value> = None;
    for job in batch {
        match job {
            WriteJob::Settings(f) => {
                if let Some(path) = settings_file {
                    let s = settings.get_or_insert_with(|| load_settings_from(path));
                    f(s);
                }
            }
            WriteJob::Cache(f) => {
                if let Some(path) = cache_file {
                    let c = cache.get_or_insert_with(|| read_cache_from(path));
                    if !c.is_object() { *c = serde_json::json!({}); }
                    f(c);
                }
            }
            WriteJob::Flush(done) => {
                commit_pending(&mut settings, &mut cache, settings_file, cache_file);
                let _ = done.send(());
            }
        }
    }
    commit_pending(&mut settings, &mut cache, settings_file, cache_file);
}

fn commit_pending(
    settings: &mut Option<Settings>,
    cache: &mut Option<serde_json::Value>,
    settings_file: Option<&Path>,
    cache_file: Option<&Path>,
) {
    if let (Some(s), Some(path)) = (settings.take(), settings_file) {
        let _ = save_settings_to(path, &s);
    }
    if let (Some(c), Some(path)) = (cache.take(), cache_file) {
        write_cache_to(path, &c);
    }
}

fn read_cache_from(path: &Path) -> serde_json::Value {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn update_settings(f: impl FnOnce(&mut Settings) + Send + 'static) {
    let _ = writer().send(WriteJob::Settings(Box::new(f)));
}

pub fn update_cache(f: impl FnOnce(&mut serde_json::Value) + Send + 'static) {
    let _ = writer().send(WriteJob::Cache(Box::new(f)));
}

pub fn flush() {
    let (tx, rx) = std::sync::mpsc::channel();
    if writer().send(WriteJob::Flush(tx)).is_ok() {
        let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct SavedTrack {
    pub owner_id: i64,
    pub audio_id: i64,
    #[serde(default)]
    pub access_key: Option<String>,
    pub artist: String,
    pub title: String,
    #[serde(default)]
    pub duration: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    volume: Option<f32>,
    #[serde(default)]
    last_track: Option<SavedTrack>,
    #[serde(default)]
    recent: Vec<SavedTrack>,
    #[serde(default)]
    repeat: Option<String>,
    #[serde(default)]
    shuffle: bool,
    #[serde(default)]
    window_x: Option<f32>,
    #[serde(default)]
    window_y: Option<f32>,
    #[serde(default)]
    window_w: Option<f32>,
    #[serde(default)]
    window_h: Option<f32>,
}

pub fn load_saved_credentials() -> (Option<String>, Option<String>) {
    let token = read_secret(TOKEN_USER);
    let ua = read_secret(UA_USER);
    let result = match (token, ua) {
        (Some(t), Some(u)) if !t.trim().is_empty() && !u.trim().is_empty() => (Some(t), Some(u)),
        _ => (None, None),
    };
    set_redaction_token(result.0.clone());
    result
}

pub fn saved_token_for_redaction() -> Option<String> {
    {
        let guard = redaction_cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = guard.as_ref() {
            return cached.clone();
        }
    }
    let value = read_secret(TOKEN_USER);
    set_redaction_token(value.clone());
    value
}

pub fn save_credentials(token: &str, ua: &str) -> Result<()> {
    if token.trim().is_empty() || ua.trim().is_empty() {
        return Ok(());
    }
    write_secret(TOKEN_USER, token)?;
    write_secret(UA_USER, ua)?;
    set_redaction_token(Some(token.to_string()));
    Ok(())
}

pub fn delete_credentials() {
    let _ = delete_secret(TOKEN_USER);
    let _ = delete_secret(UA_USER);
    set_redaction_token(None);
}

pub fn load_volume() -> f32 {
    load_settings().volume.unwrap_or(1.0).clamp(0.0, 1.0)
}

pub fn save_volume(volume: f32) {
    let volume = volume.clamp(0.0, 1.0);
    update_settings(move |settings| settings.volume = Some(volume));
}

pub fn load_last_track() -> Option<SavedTrack> {
    load_settings().last_track
}

pub fn record_played(track: &crate::api::Track) {
    let saved = track_to_saved(track);
    update_settings(move |settings| {
        settings.last_track = Some(saved.clone());
        push_recent_into(&mut settings.recent, &saved);
    });
}

pub const RECENT_MAX: usize = 20;

pub fn load_recent() -> Vec<SavedTrack> {
    load_settings().recent
}

fn push_recent_into(recent: &mut Vec<SavedTrack>, track: &SavedTrack) {
    recent.retain(|t| t.owner_id != track.owner_id || t.audio_id != track.audio_id);
    recent.insert(0, track.clone());
    recent.truncate(RECENT_MAX);
}

pub fn saved_to_track(t: &SavedTrack) -> crate::api::Track {
    crate::api::Track {
        artist: t.artist.clone(),
        title: t.title.clone(),
        duration_secs: t.duration,
        url: None,
        owner_id: t.owner_id,
        id: t.audio_id,
        access_key: t.access_key.clone(),
        audio_streams: None,
        cover_small: None,
        cover_medium: None,
    }
}

pub fn saved_tracks_to_tracks(tracks: &[SavedTrack]) -> Vec<crate::api::Track> {
    tracks.iter().map(saved_to_track).collect()
}

pub fn track_to_saved(t: &crate::api::Track) -> SavedTrack {
    SavedTrack {
        owner_id: t.owner_id,
        audio_id: t.id,
        access_key: t.access_key.clone(),
        artist: t.artist.clone(),
        title: t.title.clone(),
        duration: t.duration_secs,
    }
}

pub fn load_repeat() -> String {
    load_settings().repeat.unwrap_or_else(|| "off".to_string())
}

pub fn save_repeat(repeat: &str) {
    let repeat = repeat.to_string();
    update_settings(move |settings| settings.repeat = Some(repeat));
}

pub fn load_shuffle() -> bool {
    load_settings().shuffle
}

pub fn save_shuffle(shuffle: bool) {
    update_settings(move |settings| settings.shuffle = shuffle);
}

pub fn load_window_geometry() -> Option<(f32, f32, f32, f32)> {
    let s = load_settings();
    Some((s.window_x?, s.window_y?, s.window_w?, s.window_h?))
}

pub fn save_window_geometry(x: f32, y: f32, w: f32, h: f32) {
    update_settings(move |settings| {
        settings.window_x = Some(x);
        settings.window_y = Some(y);
        settings.window_w = Some(w);
        settings.window_h = Some(h);
    });
}

fn cache_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("vkmusic").join("cache.json"))
}

pub fn load_cache() -> Option<serde_json::Value> {
    let path = cache_path()?;
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice::<serde_json::Value>(&bytes).ok()
}

fn write_cache_to(path: &Path, value: &serde_json::Value) {
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err() {
            return;
        }
    let Ok(data) = serde_json::to_vec(value) else { return; };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, data).is_err() {
        let _ = fs::remove_file(&tmp);
        return;
    }
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
        let _ = fs::write(path, serde_json::to_vec(value).unwrap_or_default());
    }
}

fn read_secret(user: &str) -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, user).ok()?;
    match entry.get_password() {
        Ok(v) if !v.trim().is_empty() => Some(v),
        _ => None,
    }
}

fn write_secret(user: &str, value: &str) -> Result<()> {
    let entry = keyring::Entry::new(SERVICE, user).context("keyring entry")?;
    entry.set_password(value).context("keyring set")?;
    Ok(())
}

fn delete_secret(user: &str) -> Result<()> {
    let entry = keyring::Entry::new(SERVICE, user).context("keyring entry")?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("keyring delete"),
    }
}

fn settings_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("vkmusic").join("settings.json"))
}

fn load_settings() -> Settings {
    let Some(path) = settings_path() else { return Settings::default(); };
    load_settings_from(&path)
}

fn load_settings_from(path: &Path) -> Settings {
    let Ok(bytes) = fs::read(path) else { return Settings::default(); };
    match serde_json::from_slice::<Settings>(&bytes) {
        Ok(settings) => settings,
        Err(_) => {
            let backup = path.with_extension("json.bak");
            let _ = fs::rename(path, &backup);
            Settings::default()
        }
    }
}

fn save_settings_to(path: &Path, settings: &Settings) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("create settings dir")?;
    }
    let data = serde_json::to_vec(settings).context("serialize settings")?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, data).context("write settings temp")?;
    if let Err(e) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(e).context("replace settings");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("vkmusic-test-{}-{}", std::process::id(), n))
    }

    fn sample_settings() -> Settings {
        Settings {
            volume: Some(0.42),
            last_track: Some(SavedTrack {
                owner_id: 1,
                audio_id: 2,
                access_key: Some("key".to_string()),
                artist: "Artist".to_string(),
                title: "Title".to_string(),
                duration: Some(123),
            }),
            recent: Vec::new(),
            repeat: Some("one".to_string()),
            shuffle: true,
            window_x: Some(10.0),
            window_y: Some(20.0),
            window_w: Some(800.0),
            window_h: Some(600.0),
        }
    }

    #[test]
    fn settings_roundtrip() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        save_settings_to(&path, &sample_settings()).unwrap();
        let loaded = load_settings_from(&path);
        assert_eq!(loaded.volume, Some(0.42));
        assert_eq!(loaded.repeat.as_deref(), Some("one"));
        assert!(loaded.shuffle);
        assert_eq!(loaded.window_w, Some(800.0));
        let track = loaded.last_track.unwrap();
        assert_eq!(track.owner_id, 1);
        assert_eq!(track.audio_id, 2);
        assert_eq!(track.access_key.as_deref(), Some("key"));
        assert_eq!(track.title, "Title");
        assert_eq!(track.duration, Some(123));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_settings_are_backed_up() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, b"{not json").unwrap();
        let loaded = load_settings_from(&path);
        assert!(loaded.volume.is_none());
        assert!(loaded.last_track.is_none());
        assert!(!path.exists());
        assert!(path.with_extension("json.bak").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writer_batch_merges_in_order_and_flushes() {
        let dir = temp_dir();
        fs::create_dir_all(&dir).unwrap();
        let sp = dir.join("settings.json");
        let cp = dir.join("cache.json");
        save_settings_to(&sp, &Settings { volume: Some(0.2), ..Default::default() }).unwrap();
        let (done_tx, _done_rx) = std::sync::mpsc::channel::<()>();
        let batch = vec![
            WriteJob::Settings(Box::new(|s: &mut Settings| s.volume = Some(0.7))),
            WriteJob::Settings(Box::new(|s: &mut Settings| s.shuffle = true)),
            WriteJob::Cache(Box::new(|c: &mut serde_json::Value| c["a"] = serde_json::json!(1))),
            WriteJob::Cache(Box::new(|c: &mut serde_json::Value| c["b"] = serde_json::json!(2))),
            WriteJob::Flush(done_tx),
            WriteJob::Settings(Box::new(|s: &mut Settings| s.repeat = Some("all".to_string()))),
        ];
        process_write_batch(batch, Some(&sp), Some(&cp));
        let s = load_settings_from(&sp);
        assert_eq!(s.volume, Some(0.7));
        assert!(s.shuffle);
        assert_eq!(s.repeat.as_deref(), Some("all"));
        let c: serde_json::Value = serde_json::from_slice(&fs::read(&cp).unwrap()).unwrap();
        assert_eq!(c["a"], serde_json::json!(1));
        assert_eq!(c["b"], serde_json::json!(2));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn push_recent_caps_at_20_without_duplicates() {
        let mut recent: Vec<SavedTrack> = Vec::new();
        for i in 0..25 {
            let t = SavedTrack {
                owner_id: 1,
                audio_id: i,
                access_key: None,
                artist: "A".to_string(),
                title: format!("T{i}"),
                duration: Some(100),
            };
            push_recent_into(&mut recent, &t);
        }
        assert_eq!(recent.len(), RECENT_MAX);
        assert_eq!(recent[0].audio_id, 24);
        assert_eq!(recent[19].audio_id, 5);
        let dup = SavedTrack {
            owner_id: 1,
            audio_id: 10,
            access_key: None,
            artist: "A".to_string(),
            title: "T10".to_string(),
            duration: Some(100),
        };
        push_recent_into(&mut recent, &dup);
        assert_eq!(recent.len(), RECENT_MAX);
        assert_eq!(recent[0].audio_id, 10);
        assert_eq!(recent.iter().filter(|t| t.audio_id == 10).count(), 1);
    }
}

use crate::api::{map_reqwest_error, sanitize_output, Track, PLAY_MAX_BYTES};
use anyhow::{anyhow, Result};
use rodio::{Decoder, DeviceSinkBuilder, Player, Source};
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, Receiver, Sender},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;

pub enum PlayerCmd {
    PlayTrack { track: Track },
    Preload { track: Track },
    PauseResume,
    Stop,
    SetVolume(f32),
    Seek(u64),
    SaveCurrent { path: PathBuf },
    Shutdown,
}

struct PreloadEntry {
    owner_id: i64,
    id: i64,
    bytes: Arc<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    Downloading { artist: String, title: String, generation: u64 },
    Playing { artist: String, title: String, duration_secs: Option<u64>, generation: u64 },
    Paused { artist: String, title: String, position_secs: u64, duration_secs: Option<u64> },
    Resumed { artist: String, title: String, position_secs: u64, duration_secs: Option<u64> },
    Stopped,
    Ended { generation: u64 },
    Volume(f32),
    Saved { path: String },
    SaveError(String),
    Error(String),
}

enum WorkerMsg {
    Cmd(PlayerCmd),
    Downloaded {
        generation: u64,
        track: Track,
        result: std::result::Result<Arc<Vec<u8>>, String>,
    },
    OutputStalled {
        generation: u64,
        position_secs: u64,
        drained: bool,
    },
}

struct DownloadTask {
    generation: u64,
    cancel: Arc<AtomicBool>,
}

pub fn spawn_player_worker(
    client: reqwest::blocking::Client,
    cmd_rx: Receiver<PlayerCmd>,
    evt_tx: Sender<PlayerEvent>,
    ctx: eframe::egui::Context,
) -> thread::JoinHandle<()> {
    let (msg_tx, msg_rx) = mpsc::channel::<WorkerMsg>();
    let bridge_tx = msg_tx.clone();
    thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            if bridge_tx.send(WorkerMsg::Cmd(cmd)).is_err() {
                break;
            }
        }
    });
    thread::spawn(move || worker_loop(client, msg_rx, msg_tx, evt_tx, ctx))
}

fn send_evt(evt_tx: &Sender<PlayerEvent>, ctx: &eframe::egui::Context, evt: PlayerEvent) {
    let _ = evt_tx.send(evt);
    ctx.request_repaint();
}

#[derive(Clone)]
struct WorkerLinks {
    evt_tx: Sender<PlayerEvent>,
    msg_tx: Sender<WorkerMsg>,
    ctx: eframe::egui::Context,
    current_generation: Arc<AtomicU64>,
}

#[derive(Clone, Default)]
struct MonitorFlags {
    stop_flag: Arc<AtomicBool>,
    seeking: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    // Added to get_pos(): a source built with skip_duration reports time from zero.
    offset_secs: Arc<AtomicU64>,
}

struct TrackAudio {
    bytes: Arc<Vec<u8>>,
    artist: String,
    title: String,
    duration_secs: Option<u64>,
}

struct PlayingState {
    _stream: rodio::MixerDeviceSink,
    player: Arc<Player>,
    artist: String,
    title: String,
    duration_secs: Option<u64>,
    paused: bool,
    stop_flag: Arc<AtomicBool>,
    seeking: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    offset_secs: Arc<AtomicU64>,
    wake_tx: Sender<()>,
    monitor: Option<thread::JoinHandle<()>>,
    bytes: Arc<Vec<u8>>,
}

impl PlayingState {
    fn stop(mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        let _ = self.wake_tx.send(());
        self.player.stop();
        if let Some(h) = self.monitor.take() {
            let _ = h.join();
        }
    }
}

fn worker_loop(
    client: reqwest::blocking::Client,
    msg_rx: Receiver<WorkerMsg>,
    msg_tx: Sender<WorkerMsg>,
    evt_tx: Sender<PlayerEvent>,
    ctx: eframe::egui::Context,
) {
    let mut state: Option<PlayingState> = None;
    let mut volume: f32 = 1.0;
    let current_generation = Arc::new(AtomicU64::new(0));
    let preload_slot: Arc<Mutex<Option<PreloadEntry>>> = Arc::new(Mutex::new(None));
    let preload_req = Arc::new(AtomicU64::new(0));
    let links = WorkerLinks {
        evt_tx: evt_tx.clone(),
        msg_tx: msg_tx.clone(),
        ctx: ctx.clone(),
        current_generation: Arc::clone(&current_generation),
    };
    let mut download_task: Option<DownloadTask> = None;
    let mut last_drain: Option<(u64, u64)> = None;
    let (preload_tx, preload_rx) = mpsc::channel::<(u64, Track)>();
    spawn_preload_worker(
        client.clone(),
        preload_rx,
        Arc::clone(&preload_slot),
        Arc::clone(&preload_req),
    );

    while let Ok(msg) = msg_rx.recv() {
        let cmd = match msg {
            WorkerMsg::Cmd(cmd) => cmd,
            WorkerMsg::Downloaded { generation, track, result } => {
                if download_task.as_ref().map(|t| t.generation) != Some(generation) {
                    continue;
                }
                download_task = None;
                if current_generation.load(Ordering::Relaxed) != generation {
                    continue;
                }
                match result {
                    Ok(bytes) => {
                        match play_bytes(track, bytes, &links, volume, generation) {
                            Ok(s) => state = Some(s),
                            Err(e) => send_evt(&evt_tx, &ctx, PlayerEvent::Error(sanitize_output(&format!("{e:#}")))),
                        }
                    }
                    Err(msg) => {
                        if !msg.is_empty() {
                            send_evt(&evt_tx, &ctx, PlayerEvent::Error(msg));
                        }
                    }
                }
                continue;
            }
            WorkerMsg::OutputStalled { generation, position_secs, drained } => {
                if current_generation.load(Ordering::Relaxed) != generation {
                    continue;
                }
                let Some(s) = state.take() else { continue; };
                if s.paused {
                    state = Some(s);
                    continue;
                }
                if drained {
                    // The data ends before the declared duration: recovering again would loop forever.
                    let repeated = last_drain.is_some_and(|(g, p)| g == generation && position_secs <= p + 1);
                    last_drain = Some((generation, position_secs));
                    if repeated {
                        s.stop();
                        send_evt(&evt_tx, &ctx, PlayerEvent::Ended { generation });
                        continue;
                    }
                }
                let audio = TrackAudio {
                    bytes: Arc::clone(&s.bytes),
                    artist: s.artist.clone(),
                    title: s.title.clone(),
                    duration_secs: s.duration_secs,
                };
                s.stop();
                match recover_output(audio, position_secs, &links, volume, generation) {
                    Ok(s) => state = Some(s),
                    Err(e) => send_evt(&evt_tx, &ctx, PlayerEvent::Error(sanitize_output(&format!("{e:#}")))),
                }
                continue;
            }
        };
        match cmd {
            PlayerCmd::Shutdown => {
                if let Some(task) = download_task.take() {
                    task.cancel.store(true, Ordering::Relaxed);
                }
                current_generation.fetch_add(1, Ordering::Relaxed);
                preload_req.fetch_add(1, Ordering::Relaxed);
                *preload_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                if let Some(s) = state.take() {
                    if !s.paused {
                        fade_out(&s.player, s.player.volume());
                    }
                    s.stop();
                }
                break;
            }
            PlayerCmd::Stop => {
                if let Some(task) = download_task.take() {
                    task.cancel.store(true, Ordering::Relaxed);
                }
                current_generation.fetch_add(1, Ordering::Relaxed);
                preload_req.fetch_add(1, Ordering::Relaxed);
                *preload_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                if let Some(s) = state.take() {
                    if !s.paused {
                        fade_out(&s.player, s.player.volume());
                    }
                    s.stop();
                }
                send_evt(&evt_tx, &ctx, PlayerEvent::Stopped);
            }
            PlayerCmd::SetVolume(vol) => {
                volume = vol.clamp(0.0, 1.0);
                if let Some(s) = state.as_ref() {
                    s.player.set_volume(effective_volume(volume));
                }
                send_evt(&evt_tx, &ctx, PlayerEvent::Volume(volume));
            }
            PlayerCmd::SaveCurrent { path } => {
                if let Some(s) = state.as_ref() {
                    let bytes = Arc::clone(&s.bytes);
                    let evt_tx = evt_tx.clone();
                    let ctx = ctx.clone();
                    thread::spawn(move || {
                        match std::fs::write(&path, bytes.as_ref()) {
                            Ok(()) => send_evt(&evt_tx, &ctx, PlayerEvent::Saved { path: path.display().to_string() }),
                            Err(e) => send_evt(&evt_tx, &ctx, PlayerEvent::SaveError(format!("\u{041d}\u{0435} \u{0443}\u{0434}\u{0430}\u{043b}\u{043e}\u{0441}\u{044c} \u{0441}\u{043e}\u{0445}\u{0440}\u{0430}\u{043d}\u{0438}\u{0442}\u{044c} MP3: {e}"))),
                        }
                    });
                } else {
                    send_evt(&evt_tx, &ctx, PlayerEvent::SaveError("\u{041d}\u{0435}\u{0442} \u{0430}\u{043a}\u{0442}\u{0438}\u{0432}\u{043d}\u{043e}\u{0433}\u{043e} \u{0442}\u{0440}\u{0435}\u{043a}\u{0430}".to_string()));
                }
            }
            PlayerCmd::Seek(sec) => {
                if let Some(s) = state.as_mut() {
                    let target = Duration::from_secs(sec);
                    s.seeking.store(true, Ordering::Relaxed);
                    let pos = match s.player.try_seek(target) {
                        Ok(()) => {
                            s.offset_secs.store(0, Ordering::Relaxed);
                            target
                        }
                        Err(_) => {
                            crate::log_status_error("try_seek failed");
                            let decoder = match make_decoder(Arc::clone(&s.bytes)) {
                                Ok(d) => d,
                                Err(_) => {
                                    s.seeking.store(false, Ordering::Relaxed);
                                    send_evt(&evt_tx, &ctx, PlayerEvent::Error("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})".to_string()));
                                    continue;
                                }
                            };
                            let source = decoder.skip_duration(target);
                            s.player.clear();
                            s.offset_secs.store(sec, Ordering::Relaxed);
                            s.player.append(source);
                            if s.paused {
                                s.player.pause();
                            } else {
                                s.player.play();
                            }
                            target
                        }
                    };
                    s.seeking.store(false, Ordering::Relaxed);
                    let _ = s.wake_tx.send(());
                    if s.paused {
                        send_evt(&evt_tx, &ctx, PlayerEvent::Paused { artist: s.artist.clone(), title: s.title.clone(), position_secs: pos.as_secs(), duration_secs: s.duration_secs });
                    } else {
                        send_evt(&evt_tx, &ctx, PlayerEvent::Resumed { artist: s.artist.clone(), title: s.title.clone(), position_secs: pos.as_secs(), duration_secs: s.duration_secs });
                    }
                }
            }
            PlayerCmd::PauseResume => {
                if let Some(s) = state.as_mut() {
                    if s.paused {
                        s.player.set_volume(0.0);
                        s.player.play();
                        fade_in(&s.player, effective_volume(volume));
                        s.paused = false;
                        s.paused_flag.store(false, Ordering::Relaxed);
                        let _ = s.wake_tx.send(());
                        send_evt(
                            &evt_tx,
                            &ctx,
                            PlayerEvent::Resumed {
                                artist: s.artist.clone(),
                                title: s.title.clone(),
                                position_secs: position(&s.player, &s.offset_secs).as_secs(),
                                duration_secs: s.duration_secs,
                            },
                        );
                    } else {
                        fade_out(&s.player, s.player.volume());
                        s.player.pause();
                        s.player.set_volume(effective_volume(volume));
                        s.paused = true;
                        s.paused_flag.store(true, Ordering::Relaxed);
                        let _ = s.wake_tx.send(());
                        send_evt(
                            &evt_tx,
                            &ctx,
                            PlayerEvent::Paused {
                                artist: s.artist.clone(),
                                title: s.title.clone(),
                                position_secs: position(&s.player, &s.offset_secs).as_secs(),
                                duration_secs: s.duration_secs,
                            },
                        );
                    }
                }
            }
            PlayerCmd::PlayTrack { track } => {
                if let Some(s) = state.take() {
                    s.stop();
                }
                if let Some(task) = download_task.take() {
                    task.cancel.store(true, Ordering::Relaxed);
                }
                preload_req.fetch_add(1, Ordering::Relaxed);
                let preloaded = {
                    let mut slot = preload_slot.lock().unwrap_or_else(|e| e.into_inner());
                    match slot.as_ref() {
                        Some(entry) if entry.owner_id == track.owner_id && entry.id == track.id => {
                            let bytes = Arc::clone(&entry.bytes);
                            *slot = None;
                            Some(bytes)
                        }
                        _ => {
                            *slot = None;
                            None
                        }
                    }
                };
                let generation = current_generation.fetch_add(1, Ordering::Relaxed) + 1;
                send_evt(
                    &evt_tx,
                    &ctx,
                    PlayerEvent::Downloading {
                        artist: track.artist.clone(),
                        title: track.title.clone(),
                        generation,
                    },
                );
                if let Some(bytes) = preloaded {
                    match play_bytes(track, bytes, &links, volume, generation) {
                        Ok(s) => state = Some(s),
                        Err(e) => {
                            send_evt(&evt_tx, &ctx, PlayerEvent::Error(sanitize_output(&format!("{e:#}"))));
                        }
                    }
                } else {
                    let cancel = Arc::new(AtomicBool::new(false));
                    download_task = Some(DownloadTask { generation, cancel: Arc::clone(&cancel) });
                    let client2 = client.clone();
                    let tx = msg_tx.clone();
                    let gen_check = Arc::clone(&current_generation);
                    thread::spawn(move || {
                        let stale = || cancel.load(Ordering::Relaxed) || gen_check.load(Ordering::Relaxed) != generation;
                        let result = (|| -> Result<Arc<Vec<u8>>> {
                            if stale() { return Err(anyhow!("")); }
                            let url = select_play_url(&client2, &track)?;
                            let bytes = download_track_bytes_cancellable(&client2, &url, Some(&cancel))?;
                            Ok(Arc::new(bytes))
                        })();
                        if stale() {
                            return;
                        }
                        let result = result.map_err(|e| sanitize_output(&format!("{e:#}")));
                        let _ = tx.send(WorkerMsg::Downloaded { generation, track, result });
                    });
                }
            }
            PlayerCmd::Preload { track } => {
                let already = {
                    let slot = preload_slot.lock().unwrap_or_else(|e| e.into_inner());
                    slot.as_ref().map(|e| (e.owner_id, e.id)) == Some((track.owner_id, track.id))
                };
                if already {
                    continue;
                }
                let request = preload_req.fetch_add(1, Ordering::Relaxed) + 1;
                let _ = preload_tx.send((request, track));
            }
        }
    }
}

fn position(player: &Player, offset_secs: &AtomicU64) -> Duration {
    Duration::from_secs(offset_secs.load(Ordering::Relaxed)) + player.get_pos()
}

fn effective_volume(volume: f32) -> f32 {
    volume.clamp(0.0, 1.0).powf(2.0)
}

fn fade_out(player: &Player, start: f32) {
    let steps = 8u32;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        player.set_volume(start * (1.0 - t));
        thread::sleep(Duration::from_millis(5));
    }
    player.set_volume(0.0);
}

fn fade_in(player: &Player, target: f32) {
    let steps = 8u32;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        player.set_volume(target * t);
        thread::sleep(Duration::from_millis(5));
    }
    player.set_volume(target);
}

fn open_default_sink() -> Result<rodio::MixerDeviceSink> {
    for attempt in 0..3 {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut stream) => {
                stream.log_on_drop(false);
                return Ok(stream);
            }
            Err(_) if attempt < 2 => thread::sleep(Duration::from_millis(300)),
            Err(_) => break,
        }
    }
    Err(anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0430}\u{0443}\u{0434}\u{0438}\u{043e}\u{0443}\u{0441}\u{0442}\u{0440}\u{043e}\u{0439}\u{0441}\u{0442}\u{0432}\u{043e} \u{043d}\u{0435}\u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{043d}\u{043e})"))
}

fn play_bytes(
    track: Track,
    bytes: Arc<Vec<u8>>,
    links: &WorkerLinks,
    volume: f32,
    generation: u64,
) -> Result<PlayingState> {
    let decoder = make_decoder(Arc::clone(&bytes))?;
    let duration_secs = decoder.total_duration().map(|d| d.as_secs()).or(track.duration_secs);

    let stream = open_default_sink()?;
    let player = Arc::new(Player::connect_new(stream.mixer()));
    player.set_volume(0.0);
    player.append(decoder);
    player.play();

    send_evt(
        &links.evt_tx,
        &links.ctx,
        PlayerEvent::Playing {
            artist: track.artist.clone(),
            title: track.title.clone(),
            duration_secs,
            generation,
        },
    );
    fade_in(&player, effective_volume(volume));

    let audio = TrackAudio { bytes, artist: track.artist, title: track.title, duration_secs };
    Ok(start_playing(stream, player, audio, links, generation, 0))
}

fn start_playing(
    stream: rodio::MixerDeviceSink,
    player: Arc<Player>,
    audio: TrackAudio,
    links: &WorkerLinks,
    generation: u64,
    offset_secs: u64,
) -> PlayingState {
    let flags = MonitorFlags::default();
    flags.offset_secs.store(offset_secs, Ordering::Relaxed);
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    let monitor = spawn_monitor(
        Arc::clone(&player),
        flags.clone(),
        wake_rx,
        generation,
        audio.duration_secs,
        links.clone(),
    );

    PlayingState {
        _stream: stream,
        player,
        artist: audio.artist,
        title: audio.title,
        duration_secs: audio.duration_secs,
        paused: false,
        stop_flag: flags.stop_flag,
        seeking: flags.seeking,
        paused_flag: flags.paused_flag,
        offset_secs: flags.offset_secs,
        wake_tx,
        monitor: Some(monitor),
        bytes: audio.bytes,
    }
}

fn recover_output(
    audio: TrackAudio,
    position_secs: u64,
    links: &WorkerLinks,
    volume: f32,
    generation: u64,
) -> Result<PlayingState> {
    let stream = open_default_sink()?;
    let player = Arc::new(Player::connect_new(stream.mixer()));
    player.set_volume(0.0);
    let mut decoder = make_decoder(Arc::clone(&audio.bytes))?;
    let target = Duration::from_secs(position_secs);
    // Seek the decoder itself: skip_duration would shift every later try_seek by the skipped time.
    if decoder.try_seek(target).is_ok() {
        player.append(decoder);
    } else {
        player.append(decoder.skip_duration(target));
    }
    player.play();
    fade_in(&player, effective_volume(volume));

    send_evt(
        &links.evt_tx,
        &links.ctx,
        PlayerEvent::Resumed {
            artist: audio.artist.clone(),
            title: audio.title.clone(),
            position_secs,
            duration_secs: audio.duration_secs,
        },
    );

    Ok(start_playing(stream, player, audio, links, generation, position_secs))
}


fn spawn_preload_worker(
    client: reqwest::blocking::Client,
    rx: Receiver<(u64, Track)>,
    slot: Arc<Mutex<Option<PreloadEntry>>>,
    req: Arc<AtomicU64>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while let Ok((mut request, mut track)) = rx.recv() {
            while let Ok((next_request, next_track)) = rx.try_recv() {
                request = next_request;
                track = next_track;
            }
            let url = match select_play_url(&client, &track) {
                Ok(url) => url,
                Err(_) => continue,
            };
            let bytes = match download_track_bytes(&client, &url) {
                Ok(bytes) => Arc::new(bytes),
                Err(_) => continue,
            };
            if req.load(Ordering::Relaxed) != request {
                continue;
            }
            let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
            if req.load(Ordering::Relaxed) == request {
                *slot = Some(PreloadEntry { owner_id: track.owner_id, id: track.id, bytes });
            }
        }
    })
}

fn spawn_monitor(
    player: Arc<Player>,
    flags: MonitorFlags,
    wake_rx: Receiver<()>,
    generation: u64,
    duration_secs: Option<u64>,
    links: WorkerLinks,
) -> thread::JoinHandle<()> {
    let MonitorFlags { stop_flag, seeking, paused_flag, offset_secs } = flags;
    let WorkerLinks { evt_tx, msg_tx, ctx, current_generation } = links;
    thread::spawn(move || {
        let mut last_pos = position(&player, &offset_secs);
        let mut stall_ticks = 0u32;
        loop {
            if stop_flag.load(Ordering::Relaxed) || current_generation.load(Ordering::Relaxed) != generation {
                break;
            }
            if paused_flag.load(Ordering::Relaxed) {
                if wake_rx.recv().is_err() {
                    break;
                }
                last_pos = position(&player, &offset_secs);
                stall_ticks = 0;
                continue;
            }
            match wake_rx.recv_timeout(Duration::from_millis(750)) {
                Ok(()) => {
                    last_pos = position(&player, &offset_secs);
                    stall_ticks = 0;
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if stop_flag.load(Ordering::Relaxed) || current_generation.load(Ordering::Relaxed) != generation {
                break;
            }
            if seeking.load(Ordering::Relaxed) {
                last_pos = position(&player, &offset_secs);
                stall_ticks = 0;
                continue;
            }
            if paused_flag.load(Ordering::Relaxed) {
                continue;
            }
            if player.empty() {
                let pos = position(&player, &offset_secs);
                let ended = duration_secs.map(|d| pos.as_secs() + 2 >= d).unwrap_or(true);
                if ended {
                    let _ = evt_tx.send(PlayerEvent::Ended { generation });
                    ctx.request_repaint();
                } else {
                    let _ = msg_tx.send(WorkerMsg::OutputStalled { generation, position_secs: pos.as_secs(), drained: true });
                }
                break;
            }
            let pos = position(&player, &offset_secs);
            if pos == last_pos && pos.as_secs() > 1 {
                stall_ticks += 1;
                if stall_ticks >= 3 {
                    let _ = msg_tx.send(WorkerMsg::OutputStalled { generation, position_secs: pos.as_secs(), drained: false });
                    break;
                }
            } else {
                stall_ticks = 0;
            }
            last_pos = pos;
        }
    })
}

#[derive(Clone)]
struct SharedBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_ref()
    }
}

fn make_decoder(bytes: Arc<Vec<u8>>) -> Result<Decoder<Cursor<SharedBytes>>> {
    let len = bytes.len() as u64;
    Decoder::builder()
        .with_data(Cursor::new(SharedBytes(bytes)))
        .with_byte_len(len)
        .with_seekable(true)
        .build()
        .map_err(|_| anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})"))
}

fn select_play_url(client: &reqwest::blocking::Client, track: &Track) -> Result<String> {
    let main_url = track
        .url
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("\u{041d}\u{0435}\u{0442} \u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{043d}\u{043e}\u{0433}\u{043e} mp3"))?;
    match probe_first_bytes(client, main_url) {
        Ok(bytes) if is_mp3_bytes(&bytes) => Ok(main_url.to_string()),
        Ok(_) => track
            .fallback_url
            .clone()
            .ok_or_else(|| anyhow!("\u{041d}\u{0435}\u{0442} \u{0434}\u{043e}\u{0441}\u{0442}\u{0443}\u{043f}\u{043d}\u{043e}\u{0433}\u{043e} mp3")),
        Err(e) => track.fallback_url.clone().ok_or(e),
    }
}

fn probe_first_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    let mut resp = crate::api::send_with_retry(|| client.get(url).header(reqwest::header::RANGE, "bytes=0-15"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043a}\u{043e}\u{0434} {})", status.as_u16()));
    }
    let mut buf = [0u8; 16];
    let mut read_total = 0usize;
    loop {
        if read_total >= buf.len() {
            break;
        }
        let n = resp
            .read(&mut buf[read_total..])
            .map_err(|_| anyhow!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})"))?;
        if n == 0 {
            break;
        }
        read_total += n;
    }
    Ok(buf[..read_total].to_vec())
}

fn is_mp3_bytes(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"ID3") {
        return true;
    }
    bytes.len() >= 2 && bytes[0] == 0xFF && matches!(bytes[1], 0xE2..=0xFF)
}

struct DownloadFail {
    retryable: bool,
    msg: String,
}

fn download_track_bytes(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>> {
    download_track_bytes_cancellable(client, url, None)
}

fn download_track_bytes_cancellable(
    client: &reqwest::blocking::Client,
    url: &str,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>> {
    let mut attempt: u64 = 0;
    loop {
        match download_once(client, url, cancel) {
            Ok(bytes) => return Ok(bytes),
            Err(f) => {
                if cancelled(cancel) {
                    return Err(anyhow!(""));
                }
                if f.retryable && attempt < 2 {
                    attempt += 1;
                    std::thread::sleep(Duration::from_millis(400 * attempt));
                    continue;
                }
                return Err(anyhow!("{}", f.msg));
            }
        }
    }
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false)
}

fn cancelled_fail() -> DownloadFail {
    DownloadFail { retryable: false, msg: String::new() }
}

fn download_once(
    client: &reqwest::blocking::Client,
    url: &str,
    cancel: Option<&AtomicBool>,
) -> std::result::Result<Vec<u8>, DownloadFail> {
    if cancelled(cancel) {
        return Err(cancelled_fail());
    }
    let mut resp = client.get(url).send().map_err(|e| DownloadFail {
        retryable: e.is_timeout() || e.is_connect(),
        msg: format!("{:#}", map_reqwest_error(e)),
    })?;
    if cancelled(cancel) {
        return Err(cancelled_fail());
    }
    let status = resp.status();
    if !status.is_success() {
        return Err(DownloadFail {
            retryable: status.is_server_error(),
            msg: format!("\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043a}\u{043e}\u{0434} {})", status.as_u16()),
        });
    }
    let Some(len) = resp.content_length() else {
        return Err(DownloadFail {
            retryable: false,
            msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{043d}\u{0435}\u{0442} \u{0440}\u{0430}\u{0437}\u{043c}\u{0435}\u{0440}\u{0430})".to_string(),
        });
    };
    if len as usize > PLAY_MAX_BYTES {
        return Err(DownloadFail {
            retryable: false,
            msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})".to_string(),
        });
    }
    let mut buf: Vec<u8> = Vec::with_capacity(len as usize);
    let mut chunk = [0u8; 64 * 1024];
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        if cancelled(cancel) {
            return Err(cancelled_fail());
        }
        if std::time::Instant::now() >= deadline {
            return Err(DownloadFail {
                retryable: true,
                msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0442}\u{0430}\u{0439}\u{043c}\u{0430}\u{0443}\u{0442})".to_string(),
            });
        }
        let n = resp.read(&mut chunk).map_err(|_| DownloadFail {
            retryable: true,
            msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})".to_string(),
        })?;
        if n == 0 {
            break;
        }
        if buf.len().saturating_add(n) > PLAY_MAX_BYTES {
            return Err(DownloadFail {
                retryable: false,
                msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})".to_string(),
            });
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    if buf.len() != len as usize {
        return Err(DownloadFail {
            retryable: true,
            msg: "\u{041e}\u{0448}\u{0438}\u{0431}\u{043a}\u{0430} \u{0437}\u{0430}\u{043f}\u{0440}\u{043e}\u{0441}\u{0430} (\u{0434}\u{0430}\u{043d}\u{043d}\u{044b}\u{0435})".to_string(),
        });
    }
    Ok(buf)
}

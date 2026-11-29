#![allow(dead_code)]

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::RenderImage;

use crate::api::types::VoiceState;
use crate::platform;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaDevice {
    pub id: String,
    pub label: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenSource {
    pub id: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone)]
pub struct RecordedVoice {
    pub bytes: Vec<u8>,
    pub filename: String,
    pub content_type: String,
    pub duration_secs: f64,
}

// device enumeration

pub fn list_audio_inputs() -> Vec<MediaDevice> {
    let mut devices = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("pactl")
            .args(["list", "short", "sources"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    let cols: Vec<&str> = line.split('\t').collect();
                    if cols.len() >= 2 {
                        let name = cols[1].trim();
                        if name.is_empty() || name.ends_with(".monitor") {
                            continue;
                        }
                        let label = prettify_pulse_name(name);
                        devices.push(MediaDevice {
                            id: name.to_string(),
                            label,
                            is_default: devices.is_empty(),
                        });
                    }
                }
            }
        }
        if devices.is_empty() {
            if let Ok(out) = Command::new("arecord")
                .arg("-l")
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    for line in text.lines() {
                        if let Some(dev) = parse_alsa_card_line(line) {
                            devices.push(MediaDevice {
                                id: dev.0,
                                label: dev.1,
                                is_default: devices.is_empty(),
                            });
                        }
                    }
                }
            }
        }
    }

    if devices.is_empty() {
        devices.push(MediaDevice {
            id: "default".to_string(),
            label: "Default Microphone".to_string(),
            is_default: true,
        });
    } else if !devices.iter().any(|d| d.id == "default") {
        devices.insert(
            0,
            MediaDevice {
                id: "default".to_string(),
                label: "Default Microphone".to_string(),
                is_default: true,
            },
        );
        for d in devices.iter_mut().skip(1) {
            d.is_default = false;
        }
    }
    devices
}

pub fn list_audio_outputs() -> Vec<MediaDevice> {
    let mut devices = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("pactl")
            .args(["list", "short", "sinks"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    let cols: Vec<&str> = line.split('\t').collect();
                    if cols.len() >= 2 {
                        let name = cols[1].trim();
                        if name.is_empty() {
                            continue;
                        }
                        let label = prettify_pulse_name(name);
                        devices.push(MediaDevice {
                            id: name.to_string(),
                            label,
                            is_default: devices.is_empty(),
                        });
                    }
                }
            }
        }
        if devices.is_empty() {
            if let Ok(out) = Command::new("aplay")
                .arg("-l")
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    for line in text.lines() {
                        if let Some(dev) = parse_alsa_card_line(line) {
                            devices.push(MediaDevice {
                                id: dev.0,
                                label: dev.1,
                                is_default: devices.is_empty(),
                            });
                        }
                    }
                }
            }
        }
    }

    if devices.is_empty() {
        devices.push(MediaDevice {
            id: "default".to_string(),
            label: "Default Speakers".to_string(),
            is_default: true,
        });
    } else if !devices.iter().any(|d| d.id == "default") {
        devices.insert(
            0,
            MediaDevice {
                id: "default".to_string(),
                label: "Default Speakers".to_string(),
                is_default: true,
            },
        );
        for d in devices.iter_mut().skip(1) {
            d.is_default = false;
        }
    }
    devices
}

pub fn list_cameras() -> Vec<MediaDevice> {
    let mut devices = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let mut nodes: Vec<(u32, String)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/dev") {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if let Some(num_str) = fname.strip_prefix("video") {
                    if let Ok(num) = num_str.parse::<u32>() {
                        nodes.push((num, fname));
                    }
                }
            }
        }
        nodes.sort_by_key(|(n, _)| *n);
        for (_, fname) in nodes {
            let idx_path = format!("/sys/class/video4linux/{fname}/index");
            if let Ok(idx_raw) = std::fs::read_to_string(&idx_path) {
                if idx_raw.trim() != "0" {
                    continue;
                }
            }
            let name_path = format!("/sys/class/video4linux/{fname}/name");
            let label = std::fs::read_to_string(&name_path)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Camera ({fname})"));
            devices.push(MediaDevice {
                id: format!("/dev/{fname}"),
                label,
                is_default: devices.is_empty(),
            });
        }
    }

    if devices.is_empty() {
        devices.push(MediaDevice {
            id: "default".to_string(),
            label: "Default Camera".to_string(),
            is_default: true,
        });
    }
    devices
}

pub fn list_screen_sources() -> Vec<ScreenSource> {
    let mut sources = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("xrandr")
            .arg("--listmonitors")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines().skip(1) {
                    if let Some(src) = parse_xrandr_monitor_line(line) {
                        sources.push(src);
                    }
                }
            }
        }
    }

    if sources.is_empty() {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        sources.push(ScreenSource {
            id: "screen:0".to_string(),
            label: if is_wayland {
                "Full Screen (Wayland)".to_string()
            } else {
                "Primary Display".to_string()
            },
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
        });
    }
    sources
}

fn prettify_pulse_name(raw: &str) -> String {
    let stripped = raw
        .trim_start_matches("alsa_input.")
        .trim_start_matches("alsa_output.")
        .trim_start_matches("bluez_input.")
        .trim_start_matches("bluez_output.");
    let cleaned = stripped.replace(['_', '.'], " ");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        raw.to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn parse_alsa_card_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("card ") {
        return None;
    }
    let card_part = trimmed.strip_prefix("card ")?;
    let card_num = card_part.split(':').next()?.trim();
    let device_idx = trimmed.find("device ")?;
    let dev_part = &trimmed[device_idx + "device ".len()..];
    let dev_num = dev_part.split(':').next()?.trim();
    let label = trimmed
        .split_once(':')
        .map(|(_, rest)| rest.trim().to_string())
        .unwrap_or_else(|| trimmed.to_string());
    Some((format!("plughw:{card_num},{dev_num}"), label))
}

fn parse_xrandr_monitor_line(line: &str) -> Option<ScreenSource> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let geom = parts[2];
    let name = parts[3];
    let (dims_part, pos_part) = geom.split_once('+')?;
    let (w_part, h_part) = dims_part.split_once('x')?;
    let width: u32 = w_part.split('/').next()?.parse().ok()?;
    let height: u32 = h_part.split('/').next()?.parse().ok()?;
    let (x_str, y_str) = pos_part.split_once('+')?;
    let x: i32 = x_str.parse().unwrap_or(0);
    let y: i32 = y_str.parse().unwrap_or(0);
    Some(ScreenSource {
        id: format!("display:{name}"),
        label: format!("{name} ({width}x{height})"),
        width,
        height,
        x,
        y,
    })
}

fn temp_media_path(prefix: &str, ext: &str) -> PathBuf {
    let suffix = orangchat_e2ee::to_hex(&orangchat_e2ee::random_array::<8>());
    std::env::temp_dir().join(format!("orangchat_{prefix}_{suffix}.{ext}"))
}

fn terminate_child_gracefully(child: &mut Child) {
    #[cfg(unix)]
    {
        let pid = child.id().to_string();
        let _ = Command::new("kill")
            .args(["-INT", &pid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

// voice message recorder

pub struct VoiceRecorder {
    child: Option<Child>,
    temp_path: PathBuf,
    filename: String,
    content_type: String,
    started_at: Instant,
}

impl VoiceRecorder {
    pub fn start(input_device: Option<&str>) -> Result<Self, String> {
        let dev = input_device
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("default");

        let ogg_path = temp_media_path("voice", "ogg");
        let wav_path = temp_media_path("voice", "wav");

        #[cfg(target_os = "linux")]
        {
            if let Ok(child) = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-loglevel",
                    "quiet",
                    "-f",
                    "pulse",
                    "-i",
                    dev,
                    "-ac",
                    "1",
                    "-ar",
                    "48000",
                    "-c:a",
                    "libopus",
                    "-b:a",
                    "32k",
                ])
                .arg(&ogg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                return Ok(Self {
                    child: Some(child),
                    temp_path: ogg_path,
                    filename: "voice-message.ogg".to_string(),
                    content_type: "audio/ogg".to_string(),
                    started_at: Instant::now(),
                });
            }

            let mut pw_cmd = Command::new("pw-record");
            pw_cmd.args(["--channels", "1", "--rate", "48000"]);
            if dev != "default" {
                pw_cmd.args(["--target", dev]);
            }
            if let Ok(child) = pw_cmd
                .arg(&wav_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                return Ok(Self {
                    child: Some(child),
                    temp_path: wav_path,
                    filename: "voice-message.wav".to_string(),
                    content_type: "audio/wav".to_string(),
                    started_at: Instant::now(),
                });
            }

            let mut ar_cmd = Command::new("arecord");
            ar_cmd.args(["-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "wav"]);
            if dev != "default" && (dev.starts_with("hw:") || dev.starts_with("plughw:")) {
                ar_cmd.args(["-D", dev]);
            }
            if let Ok(child) = ar_cmd
                .arg(&wav_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                return Ok(Self {
                    child: Some(child),
                    temp_path: wav_path,
                    filename: "voice-message.wav".to_string(),
                    content_type: "audio/wav".to_string(),
                    started_at: Instant::now(),
                });
            }
        }

        #[cfg(target_os = "windows")]
        {
            let dshow_input = if dev == "default" {
                "audio=default".to_string()
            } else {
                format!("audio={dev}")
            };
            if let Ok(child) = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-loglevel",
                    "quiet",
                    "-f",
                    "dshow",
                    "-i",
                    &dshow_input,
                    "-ac",
                    "1",
                    "-ar",
                    "48000",
                    "-c:a",
                    "libopus",
                    "-b:a",
                    "32k",
                ])
                .arg(&ogg_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                return Ok(Self {
                    child: Some(child),
                    temp_path: ogg_path,
                    filename: "voice-message.ogg".to_string(),
                    content_type: "audio/ogg".to_string(),
                    started_at: Instant::now(),
                });
            }
        }

        Err("No audio recorder available (install ffmpeg, pipewire-utils, or alsa-utils).".into())
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    pub fn is_recording(&self) -> bool {
        self.child.is_some()
    }

    pub fn stop(mut self) -> Result<RecordedVoice, String> {
        let duration_secs = self.started_at.elapsed().as_secs_f64().max(0.1);
        if let Some(mut child) = self.child.take() {
            terminate_child_gracefully(&mut child);
        }
        let bytes = std::fs::read(&self.temp_path)
            .map_err(|e| format!("Failed to read recorded voice message: {e}"))?;
        let _ = std::fs::remove_file(&self.temp_path);
        if bytes.is_empty() {
            return Err("Recorded audio was empty.".into());
        }
        Ok(RecordedVoice {
            bytes,
            filename: self.filename.clone(),
            content_type: self.content_type.clone(),
            duration_secs,
        })
    }

    pub fn cancel(mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.temp_path);
    }
}

impl Drop for VoiceRecorder {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.temp_path);
    }
}


#[derive(Clone, Default)]
pub struct AudioPlayer {
    inner: Arc<AudioPlayerInner>,
}

#[derive(Default)]
struct AudioPlayerInner {
    child: Mutex<Option<Child>>,
    playing: AtomicBool,
    current_id: Mutex<Option<String>>,
    generation: AtomicU32,
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn play_url(&self, id: &str, url: &str, volume: f32) -> Result<(), String> {
        self.stop();
        let vol = (volume.clamp(0.0, 1.0) * 100.0).round() as u32;
        let child = spawn_audio_player_cmd(url, vol)?;
        self.attach_child(id.to_string(), child, None);
        Ok(())
    }

    pub fn play_bytes(
        &self,
        id: &str,
        bytes: &[u8],
        ext: &str,
        volume: f32,
    ) -> Result<(), String> {
        self.stop();
        let clean_ext = ext
            .trim_start_matches('.')
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>();
        let path = temp_media_path("play", if clean_ext.is_empty() { "ogg" } else { &clean_ext });
        std::fs::write(&path, bytes).map_err(|e| format!("Write temp audio failed: {e}"))?;
        let vol = (volume.clamp(0.0, 1.0) * 100.0).round() as u32;
        let path_str = path.to_string_lossy().to_string();
        match spawn_audio_player_cmd(&path_str, vol) {
            Ok(child) => {
                self.attach_child(id.to_string(), child, Some(path));
                Ok(())
            }
            Err(err) => {
                let _ = std::fs::remove_file(&path);
                Err(err)
            }
        }
    }

    fn attach_child(&self, id: String, child: Child, cleanup_path: Option<PathBuf>) {
        let gen = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *self.inner.child.lock().unwrap() = Some(child);
        *self.inner.current_id.lock().unwrap() = Some(id);
        self.inner.playing.store(true, Ordering::SeqCst);

        let inner = self.inner.clone();
        std::thread::Builder::new()
            .name("orangchat-audio-watch".into())
            .spawn(move || {
                loop {
                    if inner.generation.load(Ordering::SeqCst) != gen {
                        break;
                    }
                    let done = {
                        let mut slot = inner.child.lock().unwrap();
                        match slot.as_mut() {
                            Some(ch) => matches!(ch.try_wait(), Ok(Some(_)) | Err(_)),
                            None => true,
                        }
                    };
                    if done {
                        if inner.generation.load(Ordering::SeqCst) == gen {
                            *inner.child.lock().unwrap() = None;
                            *inner.current_id.lock().unwrap() = None;
                            inner.playing.store(false, Ordering::SeqCst);
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
                if let Some(p) = cleanup_path {
                    let _ = std::fs::remove_file(p);
                }
            })
            .ok();
    }

    pub fn stop(&self) {
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(mut ch) = self.inner.child.lock().unwrap().take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
        *self.inner.current_id.lock().unwrap() = None;
        self.inner.playing.store(false, Ordering::SeqCst);
    }

    pub fn is_playing(&self) -> bool {
        self.inner.playing.load(Ordering::SeqCst)
    }

    pub fn current_id(&self) -> Option<String> {
        self.inner.current_id.lock().unwrap().clone()
    }
}

impl Drop for AudioPlayerInner {
    fn drop(&mut self) {
        if let Some(mut ch) = self.child.lock().unwrap().take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

fn spawn_audio_player_cmd(target: &str, volume_pct: u32) -> Result<Child, String> {
    if let Ok(child) = Command::new("ffplay")
        .args([
            "-nodisp",
            "-autoexit",
            "-loglevel",
            "quiet",
            "-volume",
            &volume_pct.to_string(),
            target,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        return Ok(child);
    }
    if let Ok(child) = Command::new("mpv")
        .args([
            "--no-video",
            "--really-quiet",
            &format!("--volume={volume_pct}"),
            target,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        return Ok(child);
    }
    #[cfg(target_os = "linux")]
    if !target.starts_with("http://") && !target.starts_with("https://") {
        if let Ok(child) = Command::new("paplay")
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Ok(child);
        }
    }
    Err("No audio player found (install ffmpeg/ffplay or mpv).".into())
}


const VIDEO_W: u32 = 640;
const VIDEO_H: u32 = 360;
const FRAME_BYTES: usize = (VIDEO_W * VIDEO_H * 4) as usize;

#[derive(Clone)]
pub struct CallSession {
    pub channel_id: String,
    pub channel_name: String,
    pub is_dm: bool,
    pub livekit_url: String,
    pub livekit_token: String,
    pub connected: bool,
    pub muted: bool,
    pub deafened: bool,
    pub camera_on: bool,
    pub screen_sharing: bool,
    pub participants: Vec<VoiceState>,
    pub local_camera_frame: Option<Arc<RenderImage>>,
    pub local_screen_frame: Option<Arc<RenderImage>>,
    pub mic_level: f32,
    pub selected_input: Option<String>,
    pub selected_output: Option<String>,
    pub selected_camera: Option<String>,
    pub selected_screen: Option<String>,
    pub bridge_url: Option<String>,
}

struct CaptureWorker {
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
}

impl CaptureWorker {
    fn stop_and_kill(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(mut ch) = self.child.lock().unwrap().take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
}

impl Drop for CaptureWorker {
    fn drop(&mut self) {
        self.stop_and_kill();
    }
}

pub struct CallEngine {
    session: Option<CallSession>,
    camera_frame: Arc<Mutex<Option<Arc<RenderImage>>>>,
    screen_frame: Arc<Mutex<Option<Arc<RenderImage>>>>,
    mic_level_bits: Arc<AtomicU32>,
    muted_flag: Arc<AtomicBool>,
    mic_worker: Option<CaptureWorker>,
    camera_worker: Option<CaptureWorker>,
    screen_worker: Option<CaptureWorker>,
}

impl Default for CallEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CallEngine {
    pub fn new() -> Self {
        Self {
            session: None,
            camera_frame: Arc::new(Mutex::new(None)),
            screen_frame: Arc::new(Mutex::new(None)),
            mic_level_bits: Arc::new(AtomicU32::new(0)),
            muted_flag: Arc::new(AtomicBool::new(false)),
            mic_worker: None,
            camera_worker: None,
            screen_worker: None,
        }
    }

    pub fn is_in_call(&self) -> bool {
        self.session.is_some()
    }

    pub fn active_channel_id(&self) -> Option<&str> {
        self.session.as_ref().map(|s| s.channel_id.as_str())
    }

    pub fn join(
        &mut self,
        channel_id: String,
        channel_name: String,
        is_dm: bool,
        livekit_url: String,
        livekit_token: String,
        input_device: Option<String>,
        output_device: Option<String>,
    ) {
        self.leave();
        self.muted_flag.store(false, Ordering::SeqCst);
        self.mic_level_bits.store(0, Ordering::SeqCst);

        let bridge_url = build_livekit_validate_url(&livekit_url);
        self.session = Some(CallSession {
            channel_id,
            channel_name,
            is_dm,
            livekit_url,
            livekit_token,
            connected: true,
            muted: false,
            deafened: false,
            camera_on: false,
            screen_sharing: false,
            participants: Vec::new(),
            local_camera_frame: None,
            local_screen_frame: None,
            mic_level: 0.0,
            selected_input: input_device.clone(),
            selected_output: output_device,
            selected_camera: None,
            selected_screen: None,
            bridge_url,
        });

        self.start_mic_meter(input_device.as_deref());
    }

    pub fn leave(&mut self) {
        self.stop_camera_worker();
        self.stop_screen_worker();
        self.stop_mic_worker();
        *self.camera_frame.lock().unwrap() = None;
        *self.screen_frame.lock().unwrap() = None;
        self.mic_level_bits.store(0, Ordering::SeqCst);
        self.session = None;
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted_flag.store(muted, Ordering::SeqCst);
        if muted {
            self.mic_level_bits.store(0, Ordering::SeqCst);
        }
        if let Some(sess) = &mut self.session {
            sess.muted = muted;
        }
    }

    pub fn set_deafened(&mut self, deafened: bool) {
        if deafened {
            self.muted_flag.store(true, Ordering::SeqCst);
            self.mic_level_bits.store(0, Ordering::SeqCst);
        }
        if let Some(sess) = &mut self.session {
            sess.deafened = deafened;
            if deafened {
                sess.muted = true;
            }
        }
    }

    pub fn set_input_device(&mut self, device: Option<String>) {
        if let Some(sess) = &mut self.session {
            sess.selected_input = device.clone();
            self.stop_mic_worker();
            self.start_mic_meter(device.as_deref());
        }
    }

    pub fn set_output_device(&mut self, device: Option<String>) {
        if let Some(sess) = &mut self.session {
            sess.selected_output = device;
        }
    }

    pub fn set_camera(&mut self, enabled: bool, camera_device: Option<&str>) -> Result<(), String> {
        self.stop_camera_worker();
        *self.camera_frame.lock().unwrap() = None;
        if let Some(sess) = &mut self.session {
            sess.camera_on = enabled;
            sess.selected_camera = camera_device.map(str::to_string);
        }
        if !enabled {
            return Ok(());
        }

        let dev = camera_device
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "default")
            .unwrap_or("/dev/video0")
            .to_string();
        let stop = Arc::new(AtomicBool::new(false));
        let child_slot = Arc::new(Mutex::new(None));
        let frame_slot = self.camera_frame.clone();
        let stop_bg = stop.clone();
        let child_bg = child_slot.clone();

        std::thread::Builder::new()
            .name("orangchat-camera-grab".into())
            .spawn(move || {
                run_camera_grab_loop(&dev, stop_bg, child_bg, frame_slot);
            })
            .map_err(|e| format!("Failed to start camera capture thread: {e}"))?;

        self.camera_worker = Some(CaptureWorker {
            stop,
            child: child_slot,
        });
        Ok(())
    }

    pub fn set_screen_share(
        &mut self,
        enabled: bool,
        source: Option<&ScreenSource>,
    ) -> Result<(), String> {
        self.stop_screen_worker();
        *self.screen_frame.lock().unwrap() = None;
        if let Some(sess) = &mut self.session {
            sess.screen_sharing = enabled;
            sess.selected_screen = source.map(|s| s.id.clone());
        }
        if !enabled {
            return Ok(());
        }

        let src = source.cloned().unwrap_or_else(|| {
            list_screen_sources()
                .into_iter()
                .next()
                .unwrap_or(ScreenSource {
                    id: "screen:0".into(),
                    label: "Primary Display".into(),
                    width: 1920,
                    height: 1080,
                    x: 0,
                    y: 0,
                })
        });
        let stop = Arc::new(AtomicBool::new(false));
        let child_slot = Arc::new(Mutex::new(None));
        let frame_slot = self.screen_frame.clone();
        let stop_bg = stop.clone();
        let child_bg = child_slot.clone();

        std::thread::Builder::new()
            .name("orangchat-screen-grab".into())
            .spawn(move || {
                run_screen_grab_loop(&src, stop_bg, child_bg, frame_slot);
            })
            .map_err(|e| format!("Failed to start screen capture thread: {e}"))?;

        self.screen_worker = Some(CaptureWorker {
            stop,
            child: child_slot,
        });
        Ok(())
    }

    pub fn set_participants(&mut self, list: Vec<VoiceState>) {
        if let Some(sess) = &mut self.session {
            sess.participants = list;
        }
    }

    pub fn update_voice_state(&mut self, state: VoiceState) {
        let Some(sess) = &mut self.session else {
            return;
        };
        if state.channel_id != sess.channel_id {
            return;
        }
        if !state.joined {
            sess.participants.retain(|p| p.user_id != state.user_id);
        } else if let Some(existing) = sess
            .participants
            .iter_mut()
            .find(|p| p.user_id == state.user_id)
        {
            *existing = state;
        } else {
            sess.participants.push(state);
        }
    }

    pub fn snapshot(&self) -> Option<CallSession> {
        let mut sess = self.session.clone()?;
        sess.local_camera_frame = self.camera_frame.lock().unwrap().clone();
        sess.local_screen_frame = self.screen_frame.lock().unwrap().clone();
        sess.mic_level = f32::from_bits(self.mic_level_bits.load(Ordering::Relaxed));
        Some(sess)
    }

    pub fn open_webrtc_bridge(&self, app_base_url: &str) -> Result<(), String> {
        let Some(sess) = &self.session else {
            return Err("Not currently in a call.".into());
        };
        let base = app_base_url.trim_end_matches('/');
        let url = if sess.is_dm {
            format!("{base}/app/dm/{}", sess.channel_id)
        } else {
            format!("{base}/app")
        };
        platform::open_external_url(&url)
    }

    fn start_mic_meter(&mut self, input_device: Option<&str>) {
        let dev = input_device
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("default")
            .to_string();
        let stop = Arc::new(AtomicBool::new(false));
        let child_slot = Arc::new(Mutex::new(None));
        let level_bits = self.mic_level_bits.clone();
        let muted = self.muted_flag.clone();
        let stop_bg = stop.clone();
        let child_bg = child_slot.clone();

        if std::thread::Builder::new()
            .name("orangchat-mic-meter".into())
            .spawn(move || {
                run_mic_meter_loop(&dev, stop_bg, child_bg, level_bits, muted);
            })
            .is_ok()
        {
            self.mic_worker = Some(CaptureWorker {
                stop,
                child: child_slot,
            });
        }
    }

    fn stop_mic_worker(&mut self) {
        if let Some(w) = self.mic_worker.take() {
            w.stop_and_kill();
        }
    }

    fn stop_camera_worker(&mut self) {
        if let Some(w) = self.camera_worker.take() {
            w.stop_and_kill();
        }
    }

    fn stop_screen_worker(&mut self) {
        if let Some(w) = self.screen_worker.take() {
            w.stop_and_kill();
        }
    }
}

impl Drop for CallEngine {
    fn drop(&mut self) {
        self.leave();
    }
}

fn build_livekit_validate_url(livekit_url: &str) -> Option<String> {
    let trimmed = livekit_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let http_base = if let Some(rest) = trimmed.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        trimmed.to_string()
    };
    Some(format!("{http_base}/rtc/validate"))
}

fn bgra_to_render_image(width: u32, height: u32, pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    let img = image::RgbaImage::from_raw(width, height, pixels)?;
    let frame = image::Frame::new(img);
    Some(Arc::new(RenderImage::new(vec![frame])))
}

fn run_mic_meter_loop(
    device: &str,
    stop: Arc<AtomicBool>,
    child_slot: Arc<Mutex<Option<Child>>>,
    level_bits: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
) {
    #[cfg(target_os = "linux")]
    let spawned = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "quiet",
            "-f",
            "pulse",
            "-i",
            device,
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .or_else(|_| {
            let mut cmd = Command::new("parec");
            cmd.args(["--format=s16le", "--rate=16000", "--channels=1"]);
            if device != "default" {
                cmd.args(["--device", device]);
            }
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        });

    #[cfg(not(target_os = "linux"))]
    let spawned: std::io::Result<Child> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "unsupported platform",
    ));

    let Ok(mut child) = spawned else {
        return;
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    *child_slot.lock().unwrap() = Some(child);

    let mut buf = [0u8; 1600];
    while !stop.load(Ordering::SeqCst) {
        match stdout.read_exact(&mut buf) {
            Ok(()) => {
                if muted.load(Ordering::Relaxed) {
                    level_bits.store(0f32.to_bits(), Ordering::Relaxed);
                    continue;
                }
                let mut sum_sq: f64 = 0.0;
                let samples = buf.len() / 2;
                for chunk in buf.chunks_exact(2) {
                    let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32768.0;
                    sum_sq += s * s;
                }
                let rms = (sum_sq / samples as f64).sqrt() as f32;
                let level = (rms * 4.5).clamp(0.0, 1.0);
                level_bits.store(level.to_bits(), Ordering::Relaxed);
            }
            Err(_) => break,
        }
    }

    level_bits.store(0f32.to_bits(), Ordering::Relaxed);
    if let Some(mut ch) = child_slot.lock().unwrap().take() {
        let _ = ch.kill();
        let _ = ch.wait();
    }
}

fn run_camera_grab_loop(
    device: &str,
    stop: Arc<AtomicBool>,
    child_slot: Arc<Mutex<Option<Child>>>,
    frame_slot: Arc<Mutex<Option<Arc<RenderImage>>>>,
) {
    let filter = format!(
        "scale={VIDEO_W}:{VIDEO_H}:force_original_aspect_ratio=decrease,pad={VIDEO_W}:{VIDEO_H}:(ow-iw)/2:(oh-ih)/2,format=bgra"
    );

    #[cfg(target_os = "linux")]
    let spawned = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "quiet",
            "-f",
            "v4l2",
            "-framerate",
            "15",
            "-i",
            device,
            "-vf",
            &filter,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(target_os = "windows")]
    let spawned = {
        let input = format!("video={device}");
        Command::new("ffmpeg")
            .args([
                "-loglevel",
                "quiet",
                "-f",
                "dshow",
                "-framerate",
                "15",
                "-i",
                &input,
                "-vf",
                &filter,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    };

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let spawned: std::io::Result<Child> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "unsupported",
    ));

    let Ok(mut child) = spawned else {
        return;
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    *child_slot.lock().unwrap() = Some(child);

    let mut buf = vec![0u8; FRAME_BYTES];
    while !stop.load(Ordering::SeqCst) {
        match stdout.read_exact(&mut buf) {
            Ok(()) => {
                if let Some(img) = bgra_to_render_image(VIDEO_W, VIDEO_H, buf.clone()) {
                    *frame_slot.lock().unwrap() = Some(img);
                }
            }
            Err(_) => break,
        }
    }

    if let Some(mut ch) = child_slot.lock().unwrap().take() {
        let _ = ch.kill();
        let _ = ch.wait();
    }
}

fn run_screen_grab_loop(
    source: &ScreenSource,
    stop: Arc<AtomicBool>,
    child_slot: Arc<Mutex<Option<Child>>>,
    frame_slot: Arc<Mutex<Option<Arc<RenderImage>>>>,
) {
    let filter = format!(
        "scale={VIDEO_W}:{VIDEO_H}:force_original_aspect_ratio=decrease,pad={VIDEO_W}:{VIDEO_H}:(ow-iw)/2:(oh-ih)/2,format=bgra"
    );

    #[cfg(target_os = "linux")]
    {
        let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".to_string());
        let grab_input = format!("{display}+{},{}", source.x.max(0), source.y.max(0));
        let size_arg = format!("{}x{}", source.width.max(320), source.height.max(240));
        if let Ok(mut child) = Command::new("ffmpeg")
            .args([
                "-loglevel",
                "quiet",
                "-f",
                "x11grab",
                "-framerate",
                "10",
                "-video_size",
                &size_arg,
                "-i",
                &grab_input,
                "-vf",
                &filter,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdout) = child.stdout.take() {
                *child_slot.lock().unwrap() = Some(child);
                let mut buf = vec![0u8; FRAME_BYTES];
                let mut got_any = false;
                while !stop.load(Ordering::SeqCst) {
                    match stdout.read_exact(&mut buf) {
                        Ok(()) => {
                            got_any = true;
                            if let Some(img) = bgra_to_render_image(VIDEO_W, VIDEO_H, buf.clone()) {
                                *frame_slot.lock().unwrap() = Some(img);
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Some(mut ch) = child_slot.lock().unwrap().take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
                if got_any || stop.load(Ordering::SeqCst) {
                    return;
                }
            } else {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        while !stop.load(Ordering::SeqCst) {
            let tmp_png = temp_media_path("screen", "png");
            let grim_ok = Command::new("grim")
                .arg(&tmp_png)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !grim_ok {
                let _ = std::fs::remove_file(&tmp_png);
                break;
            }
            if let Ok(out) = Command::new("ffmpeg")
                .args(["-loglevel", "quiet", "-i"])
                .arg(&tmp_png)
                .args(["-vf", &filter, "-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output()
            {
                if out.stdout.len() == FRAME_BYTES {
                    if let Some(img) = bgra_to_render_image(VIDEO_W, VIDEO_H, out.stdout) {
                        *frame_slot.lock().unwrap() = Some(img);
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp_png);
            std::thread::sleep(Duration::from_millis(120));
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(mut child) = Command::new("ffmpeg")
            .args([
                "-loglevel",
                "quiet",
                "-f",
                "gdigrab",
                "-framerate",
                "10",
                "-i",
                "desktop",
                "-vf",
                &filter,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "bgra",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdout) = child.stdout.take() {
                *child_slot.lock().unwrap() = Some(child);
                let mut buf = vec![0u8; FRAME_BYTES];
                while !stop.load(Ordering::SeqCst) {
                    match stdout.read_exact(&mut buf) {
                        Ok(()) => {
                            if let Some(img) = bgra_to_render_image(VIDEO_W, VIDEO_H, buf.clone()) {
                                *frame_slot.lock().unwrap() = Some(img);
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Some(mut ch) = child_slot.lock().unwrap().take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
            } else {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xrandr_monitor_and_alsa_lines() {
        let m = parse_xrandr_monitor_line(" 0: +*DP-1 2560/597x1440/336+0+0  DP-1").unwrap();
        assert_eq!(m.id, "display:DP-1");
        assert_eq!(m.width, 2560);
        assert_eq!(m.height, 1440);
        assert_eq!((m.x, m.y), (0, 0));

        let alsa = parse_alsa_card_line(
            "card 1: Generic [HD-Audio Generic], device 0: ALC897 Analog [ALC897 Analog]",
        )
        .unwrap();
        assert_eq!(alsa.0, "plughw:1,0");
        assert!(alsa.1.contains("HD-Audio Generic"));
    }

    #[test]
    fn device_enumeration_never_returns_empty() {
        assert!(!list_audio_inputs().is_empty());
        assert!(!list_audio_outputs().is_empty());
        assert!(!list_cameras().is_empty());
        assert!(!list_screen_sources().is_empty());
    }
}
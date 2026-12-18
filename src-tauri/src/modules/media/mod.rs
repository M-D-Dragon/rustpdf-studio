use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::storage::TempWorkspace;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::RwLock;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

static GPU_CAPS_CACHE: RwLock<Option<GpuMediaCapabilities>> = RwLock::const_new(None);

pub async fn invalidate_gpu_cache() {
    *GPU_CAPS_CACHE.write().await = None;
}

fn apply_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuMediaCapabilities {
    pub detected_gpus: Vec<String>,
    pub h264_encoder: Option<String>,
    pub hevc_encoder: Option<String>,
    pub av1_encoder: Option<String>,
    pub available_encoders: Vec<String>,
    pub available_cpu_encoders: Vec<String>,
    pub hwaccel_decode: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub file_name: String,
    pub file_size: u64,
    pub format_name: String,
    pub duration_sec: f64,
    pub bit_rate: u64,
    pub streams: Vec<StreamInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub codec_type: String,
    pub codec_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub sample_rate: Option<String>,
    pub channels: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOptions {
    pub operation: String, // convert, trim, merge, extract, volume, normalize, effects
    pub output_format: String,
    pub bitrate_kbps: Option<u32>,
    pub start_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub volume_factor: Option<f32>,
    pub speed_factor: Option<f32>,
    pub reverse: Option<bool>,
    #[serde(default)]
    pub normalize: Option<bool>,
    #[serde(default)]
    pub fade_in_sec: Option<f64>,
    #[serde(default)]
    pub fade_out_sec: Option<f64>,
    #[serde(default)]
    pub noise_reduce: Option<bool>,
    #[serde(default)]
    pub voice_clarity: Option<bool>,
    #[serde(default)]
    pub bass_boost: Option<bool>,
    #[serde(default)]
    pub trim_silence: Option<bool>,
    #[serde(default)]
    pub channels: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoOptions {
    pub operation: String, // convert, compress, trim, frames, gif, extract_audio, resize, edit, mute, enhance, subtitles, merge
    pub output_format: String,
    pub crf: Option<u8>,
    pub codec: Option<String>,        // h264 | hevc
    pub hw_mode: Option<String>,      // auto | nvenc | amf | qsv | cpu
    pub speed_preset: Option<String>, // auto | ultrafast | balanced
    pub fast_trim: Option<bool>,
    pub start_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub target_height: Option<u32>,
    pub fps: Option<u32>,
    pub skip_if_larger: Option<bool>,
    #[serde(default)]
    pub compression_level: Option<String>, // light | balanced | strong | custom
    #[serde(default)]
    pub target_size_mb: Option<f64>,
    #[serde(default)]
    pub crop_aspect: Option<String>, // none | 16:9 | 9:16 | 1:1 | 4:3
    #[serde(default)]
    pub rotate_deg: Option<u16>, // 0 | 90 | 180 | 270
    #[serde(default)]
    pub flip_h: Option<bool>,
    #[serde(default)]
    pub flip_v: Option<bool>,
    #[serde(default)]
    pub playback_speed: Option<f32>, // 0.5..=2.0
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoCompressSampleResult {
    pub sample_duration_sec: f64,
    pub sample_source_bytes: u64,
    pub sample_output_bytes: u64,
    pub delta_percent: f64,
    pub estimated_final_bytes: u64,
    pub source_total_bytes: u64,
    pub estimated_saved_bytes: i64,
    pub target_width: Option<u32>,
    pub target_height: Option<u32>,
    pub encoder_used: String,
    pub warning_message: Option<String>,
    pub before_frame_data_url: Option<String>,
    pub after_frame_data_url: Option<String>,
}

pub fn resolve_ffmpeg(settings: &AppSettings) -> AppResult<PathBuf> {
    resolve_binary(settings.ffmpeg_path.as_deref(), &["ffmpeg"]).ok_or_else(|| {
        AppError::MissingEngine {
            engine: "FFmpeg".into(),
            install_hint:
                "winget install Gyan.FFmpeg  |  brew install ffmpeg  |  apt install ffmpeg".into(),
        }
    })
}

pub fn resolve_ffprobe(settings: &AppSettings) -> Option<PathBuf> {
    if let Ok(ffmpeg) = resolve_ffmpeg(settings) {
        if let Some(dir) = ffmpeg.parent() {
            let candidate = dir.join(if cfg!(windows) {
                "ffprobe.exe"
            } else {
                "ffprobe"
            });
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    resolve_binary(None, &["ffprobe"])
}

async fn probe_single_encoder(ffmpeg: &Path, encoder: &str) -> bool {
    let mut cmd = Command::new(ffmpeg);
    apply_no_window(&mut cmd);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=c=black:s=256x256:d=0.04",
        "-frames:v",
        "1",
        "-c:v",
        encoder,
        "-f",
        "null",
        "-",
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    matches!(
        tokio::time::timeout(Duration::from_secs(3), cmd.status()).await,
        Ok(Ok(s)) if s.success()
    )
}

async fn detect_gpu_names(has_nvenc: bool, has_amf: bool, has_qsv: bool) -> Vec<String> {
    let mut gpus = Vec::new();
    if has_nvenc {
        let mut cmd = Command::new("nvidia-smi");
        apply_no_window(&mut cmd);
        cmd.args(["--query-gpu=name", "--format=csv,noheader"]);
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        gpus.push(trimmed.to_string());
                    }
                }
            }
        }
        if gpus.is_empty() {
            gpus.push("NVIDIA GPU (NVENC)".to_string());
        }
    }
    if has_amf {
        gpus.push("AMD Radeon Graphics (AMF)".to_string());
    }
    if has_qsv {
        gpus.push("Intel Graphics (QuickSync)".to_string());
    }
    gpus
}

/// Lazily probes all available GPU (NVENC/AMF/QSV/VideoToolbox H.264/HEVC/AV1) & CPU encoders concurrently.
pub async fn probe_gpu_capabilities(settings: &AppSettings) -> GpuMediaCapabilities {
    if let Some(cached) = GPU_CAPS_CACHE.read().await.as_ref() {
        return cached.clone();
    }

    let Ok(ffmpeg) = resolve_ffmpeg(settings) else {
        return GpuMediaCapabilities {
            detected_gpus: vec![],
            h264_encoder: None,
            hevc_encoder: None,
            av1_encoder: None,
            available_encoders: vec![],
            available_cpu_encoders: vec![],
            hwaccel_decode: None,
        };
    };

    let gpu_candidates = [
        "h264_nvenc",
        "hevc_nvenc",
        "av1_nvenc",
        "h264_qsv",
        "hevc_qsv",
        "av1_qsv",
        "h264_amf",
        "hevc_amf",
        "av1_amf",
        "h264_videotoolbox",
        "hevc_videotoolbox",
    ];
    let cpu_candidates = [
        "libx264",
        "libx265",
        "libsvtav1",
        "libvpx-vp9",
        "libaom-av1",
    ];

    let mut gpu_set = tokio::task::JoinSet::new();
    for enc in gpu_candidates {
        let ff = ffmpeg.clone();
        gpu_set.spawn(async move { (enc, probe_single_encoder(&ff, enc).await) });
    }
    let mut cpu_set = tokio::task::JoinSet::new();
    for enc in cpu_candidates {
        let ff = ffmpeg.clone();
        cpu_set.spawn(async move { (enc, probe_single_encoder(&ff, enc).await) });
    }

    let mut available_set = std::collections::HashSet::new();
    while let Some(Ok((enc, ok))) = gpu_set.join_next().await {
        if ok {
            available_set.insert(enc.to_string());
        }
    }
    let mut cpu_set_res = std::collections::HashSet::new();
    while let Some(Ok((enc, ok))) = cpu_set.join_next().await {
        if ok {
            cpu_set_res.insert(enc.to_string());
        }
    }

    let available: Vec<String> = gpu_candidates
        .iter()
        .filter(|e| available_set.contains(**e))
        .map(|s| (*s).to_string())
        .collect();
    let available_cpu_encoders: Vec<String> = cpu_candidates
        .iter()
        .filter(|e| cpu_set_res.contains(**e))
        .map(|s| (*s).to_string())
        .collect();

    let h264_encoder = ["h264_nvenc", "h264_qsv", "h264_amf", "h264_videotoolbox"]
        .iter()
        .find(|c| available.iter().any(|a| a == *c))
        .map(|s| (*s).to_string());
    let hevc_encoder = ["hevc_nvenc", "hevc_qsv", "hevc_amf", "hevc_videotoolbox"]
        .iter()
        .find(|c| available.iter().any(|a| a == *c))
        .map(|s| (*s).to_string());
    let av1_encoder = ["av1_nvenc", "av1_qsv", "av1_amf"]
        .iter()
        .find(|c| available.iter().any(|a| a == *c))
        .map(|s| (*s).to_string());

    let has_nvenc = available.iter().any(|e| e.ends_with("_nvenc"));
    let has_amf = available.iter().any(|e| e.ends_with("_amf"));
    let has_qsv = available.iter().any(|e| e.ends_with("_qsv"));

    let detected_gpus = detect_gpu_names(has_nvenc, has_amf, has_qsv).await;
    let hwaccel_decode = if has_nvenc {
        Some("cuda / auto".to_string())
    } else if has_qsv {
        Some("qsv / auto".to_string())
    } else if has_amf {
        Some("AMF".to_string())
    } else if available.iter().any(|e| e.ends_with("_videotoolbox")) {
        Some("VideoToolbox".to_string())
    } else {
        None
    };

    let caps = GpuMediaCapabilities {
        detected_gpus,
        h264_encoder,
        hevc_encoder,
        av1_encoder,
        available_encoders: available,
        available_cpu_encoders,
        hwaccel_decode,
    };
    *GPU_CAPS_CACHE.write().await = Some(caps.clone());
    caps
}

pub fn pick_hw_encoder(caps: &GpuMediaCapabilities, codec: &str, hw_mode: &str) -> Option<String> {
    if hw_mode == "cpu" {
        return None;
    }
    let want_av1 = codec.eq_ignore_ascii_case("av1");
    let want_hevc = codec.eq_ignore_ascii_case("hevc") || codec.eq_ignore_ascii_case("h265");
    if codec.eq_ignore_ascii_case("vp9") {
        return None;
    }
    let order: &[&str] = if want_av1 {
        match hw_mode {
            "nvenc" => &["av1_nvenc"],
            "amf" => &["av1_amf"],
            "qsv" => &["av1_qsv"],
            _ => &["av1_nvenc", "av1_qsv", "av1_amf"],
        }
    } else {
        match (hw_mode, want_hevc) {
            ("nvenc", true) => &["hevc_nvenc"],
            ("nvenc", false) => &["h264_nvenc"],
            ("amf", true) => &["hevc_amf"],
            ("amf", false) => &["h264_amf"],
            ("qsv", true) => &["hevc_qsv"],
            ("qsv", false) => &["h264_qsv"],
            ("videotoolbox", true) => &["hevc_videotoolbox"],
            ("videotoolbox", false) => &["h264_videotoolbox"],
            (_, true) => &["hevc_nvenc", "hevc_qsv", "hevc_amf", "hevc_videotoolbox"],
            (_, false) => &["h264_nvenc", "h264_qsv", "h264_amf", "h264_videotoolbox"],
        }
    };
    order
        .iter()
        .find(|c| caps.available_encoders.iter().any(|a| a == *c))
        .map(|s| (*s).to_string())
}

pub async fn probe_media(input: &Path, settings: &AppSettings) -> AppResult<MediaInfo> {
    let ffprobe = resolve_ffprobe(settings).ok_or_else(|| AppError::MissingEngine {
        engine: "FFprobe".into(),
        install_hint: "Installez FFmpeg (inclut ffprobe).".into(),
    })?;

    let mut cmd = Command::new(ffprobe);
    apply_no_window(&mut cmd);
    let out = cmd
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(input)
        .output()
        .await
        .map_err(|e| AppError::Processing(format!("ffprobe échoué : {e}")))?;

    if !out.status.success() {
        return Err(AppError::Processing(
            "impossible d'analyser le fichier média".into(),
        ));
    }

    let val: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| AppError::Processing(format!("réponse ffprobe invalide : {e}")))?;

    let format_name = val["format"]["format_name"]
        .as_str()
        .unwrap_or("unknown")
        .to_string();
    let duration_sec = val["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);
    let bit_rate = val["format"]["bit_rate"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);

    let streams = val["streams"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|s| StreamInfo {
                    codec_type: s["codec_type"].as_str().unwrap_or("").to_string(),
                    codec_name: s["codec_name"].as_str().unwrap_or("").to_string(),
                    width: s["width"].as_u64().map(|n| n as u32),
                    height: s["height"].as_u64().map(|n| n as u32),
                    sample_rate: s["sample_rate"].as_str().map(str::to_string),
                    channels: s["channels"].as_u64().map(|n| n as u32),
                })
                .collect()
        })
        .unwrap_or_default();

    let file_size = std::fs::metadata(input)?.len();

    Ok(MediaInfo {
        file_name: input
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("media")
            .to_string(),
        file_size,
        format_name,
        duration_sec,
        bit_rate,
        streams,
    })
}

async fn run_ffmpeg_with_progress<F>(
    ffmpeg: &Path,
    args: Vec<String>,
    duration_sec: f64,
    label: &str,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<()>
where
    F: FnMut(u8, String),
{
    let mut cmd = Command::new(ffmpeg);
    apply_no_window(&mut cmd);
    cmd.args([
        "-y",
        "-nostdin",
        "-progress",
        "pipe:1",
        "-loglevel",
        "error",
    ]);
    cmd.args(&args);
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::Processing(format!("lancement FFmpeg échoué : {e}")))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stderr_task = tokio::spawn(async move {
        let mut msg = String::new();
        if let Some(err_stream) = stderr {
            let mut reader = BufReader::new(err_stream).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if !msg.is_empty() {
                    msg.push('\n');
                }
                msg.push_str(&line);
            }
        }
        msg
    });

    if let Some(out_stream) = stdout {
        let mut lines = BufReader::new(out_stream).lines();
        let mut cur_secs = 0.0f64;
        let mut cur_speed = String::new();
        let mut cur_bytes: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut last_pct: u8 = 0;

        while let Ok(Some(line)) = lines.next_line().await {
            if cancel.is_cancelled() {
                let _ = child.kill().await;
                return Err(AppError::Cancelled);
            }
            if let Some(v) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = v.trim().parse::<f64>() {
                    if us >= 0.0 {
                        cur_secs = us / 1_000_000.0;
                    }
                }
            } else if let Some(v) = line.strip_prefix("out_time_ms=") {
                if let Ok(us) = v.trim().parse::<f64>() {
                    if us >= 0.0 {
                        cur_secs = us / 1_000_000.0;
                    }
                }
            } else if let Some(v) = line.strip_prefix("speed=") {
                let s = v.trim();
                if s != "N/A" && !s.is_empty() {
                    cur_speed = s.to_string();
                }
            } else if let Some(v) = line.strip_prefix("total_size=") {
                if let Ok(b) = v.trim().parse::<u64>() {
                    cur_bytes = b;
                }
            } else if line.starts_with("progress=") {
                let pct = if duration_sec > 0.0 {
                    ((cur_secs / duration_sec) * 97.0).clamp(2.0, 99.0) as u8
                } else {
                    (last_pct + 2).clamp(6, 94)
                };
                if pct != last_pct || last_emit.elapsed() >= Duration::from_millis(250) {
                    last_pct = pct;
                    last_emit = Instant::now();
                    let mb = cur_bytes as f64 / (1024.0 * 1024.0);
                    let speed_part = if cur_speed.is_empty() {
                        String::new()
                    } else {
                        format!(" · {cur_speed}")
                    };
                    let time_part = if duration_sec > 0.0 {
                        format!("{cur_secs:.0}s / {duration_sec:.0}s")
                    } else {
                        format!("{cur_secs:.0}s")
                    };
                    on_progress(
                        pct,
                        format!("{label} ({time_part}{speed_part} · {mb:.1} Mo)"),
                    );
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| AppError::Processing(e.to_string()))?;
    let stderr_msg = stderr_task.await.unwrap_or_default();

    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }
    if !status.success() {
        return Err(AppError::Processing(if stderr_msg.is_empty() {
            "FFmpeg a retourné une erreur".into()
        } else {
            format!("FFmpeg : {stderr_msg}")
        }));
    }
    Ok(())
}

/// Builds audio filter chain supporting volume, speed (`atempo`), loudness normalization, fades, and reverse (`areverse`).
pub fn build_audio_filters(opts: &AudioOptions) -> Option<String> {
    build_audio_filters_with_duration(opts, 0.0)
}

pub fn build_audio_filters_with_duration(opts: &AudioOptions, clip_dur_sec: f64) -> Option<String> {
    let mut chain = Vec::new();
    if opts.operation == "normalize" || opts.normalize.unwrap_or(false) {
        chain.push("loudnorm=I=-16:TP=-1.5:LRA=11".to_string());
    }
    if let Some(vol) = opts.volume_factor.filter(|&v| (v - 1.0).abs() > 0.02) {
        chain.push(format!("volume={:.2}", vol.clamp(0.1, 5.0)));
    }
    if let Some(spd) = opts.speed_factor.filter(|&s| (s - 1.0).abs() > 0.02) {
        chain.push(format!("atempo={:.2}", spd.clamp(0.5, 2.0)));
    }
    if let Some(fi) = opts.fade_in_sec.filter(|&d| d > 0.05) {
        chain.push(format!("afade=t=in:st=0:d={:.2}", fi.clamp(0.1, 30.0)));
    }
    if let Some(fo) = opts.fade_out_sec.filter(|&d| d > 0.05) {
        let dur_eff = if clip_dur_sec > fo + 0.2 {
            clip_dur_sec
        } else {
            opts.duration_sec.unwrap_or(0.0)
        };
        if dur_eff > fo + 0.1 {
            let st = (dur_eff - fo).max(0.0);
            chain.push(format!(
                "afade=t=out:st={st:.2}:d={:.2}",
                fo.clamp(0.1, 30.0)
            ));
        }
    }
    if opts.reverse.unwrap_or(false) {
        chain.push("areverse".to_string());
    }
    if opts.noise_reduce.unwrap_or(false) {
        chain.push("afftdn=nf=-25".to_string());
    }
    if opts.voice_clarity.unwrap_or(false) {
        chain.push(
            "highpass=f=80,lowpass=f=12000,acompressor=threshold=-18dB:ratio=3:attack=10:release=120"
                .to_string(),
        );
    }
    if opts.bass_boost.unwrap_or(false) {
        chain.push("bass=g=5:f=110".to_string());
    }
    if opts.trim_silence.unwrap_or(false) {
        chain.push(
            "silenceremove=start_periods=1:start_threshold=-40dB:stop_periods=-1:stop_duration=0.6:stop_threshold=-40dB"
                .to_string(),
        );
    }
    if chain.is_empty() {
        None
    } else {
        Some(chain.join(","))
    }
}

pub async fn process_audio<F>(
    inputs: &[PathBuf],
    output_path: &Path,
    opts: &AudioOptions,
    settings: &AppSettings,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<u64>
where
    F: FnMut(u8, String),
{
    if inputs.is_empty() {
        return Err(AppError::Validation(
            "aucun fichier audio/vidéo sélectionné".into(),
        ));
    }
    on_progress(2, "Analyse audio FFprobe...".into());
    let ffmpeg = resolve_ffmpeg(settings)?;
    let duration = probe_media(&inputs[0], settings)
        .await
        .map(|m| m.duration_sec)
        .unwrap_or(0.0);

    let temp_base = PathBuf::from(&settings.temp_dir);
    let _ws_guard;
    let mut args: Vec<String> = Vec::new();

    if opts.operation == "merge" {
        if inputs.len() < 2 {
            return Err(AppError::Validation(
                "sélectionnez au moins 2 pistes pour la fusion".into(),
            ));
        }
        let ws = TempWorkspace::create(&temp_base, "ffconcat")?;
        let list_file = ws.child("concat.txt");
        let mut body = String::new();
        for p in inputs {
            let escaped = p.to_string_lossy().replace('\'', "'\\''");
            body.push_str(&format!("file '{escaped}'\n"));
        }
        std::fs::write(&list_file, body)?;
        args.extend([
            "-f".into(),
            "concat".into(),
            "-safe".into(),
            "0".into(),
            "-i".into(),
            list_file.to_string_lossy().to_string(),
        ]);
        _ws_guard = Some(ws);
    } else {
        _ws_guard = None;
        if let Some(start) = opts.start_sec.filter(|s| *s > 0.0) {
            args.extend(["-ss".into(), format!("{start:.3}")]);
        }
        args.extend(["-i".into(), inputs[0].to_string_lossy().to_string()]);
        if let Some(dur) = opts.duration_sec.filter(|d| *d > 0.0) {
            args.extend(["-t".into(), format!("{dur:.3}")]);
        }
    }

    if opts.operation == "extract" {
        args.push("-vn".into());
    }
    if let Some(af) = build_audio_filters_with_duration(opts, duration) {
        args.extend(["-af".into(), af]);
    }
    if let Some(ch) = opts.channels.filter(|&c| c == 1 || c == 2) {
        args.extend(["-ac".into(), ch.to_string()]);
    }

    if let Some(kbps) = opts.bitrate_kbps {
        args.extend(["-b:a".into(), format!("{}k", kbps.clamp(32, 512))]);
    }
    args.push(output_path.to_string_lossy().to_string());

    on_progress(5, "Traitement Audio FFmpeg...".into());
    run_ffmpeg_with_progress(
        &ffmpeg,
        args,
        duration,
        "Encodage Audio",
        cancel,
        on_progress,
    )
    .await?;
    Ok(std::fs::metadata(output_path)?.len())
}

pub fn compute_source_video_kbps(info: Option<&MediaInfo>) -> Option<u64> {
    let m = info?;
    let total_kbps = if m.duration_sec > 0.5 && m.file_size > 0 {
        ((m.file_size as f64 * 8.0) / m.duration_sec / 1000.0).round() as u64
    } else if m.bit_rate > 0 {
        m.bit_rate / 1000
    } else {
        return None;
    };
    Some(total_kbps.saturating_sub(128).max(80))
}

pub fn source_video_height(info: Option<&MediaInfo>) -> Option<u32> {
    info.and_then(|m| {
        m.streams
            .iter()
            .find(|s| s.codec_type == "video")
            .and_then(|s| s.height)
    })
}

/// Builds fast video compression/resize/edit FFmpeg arguments using GPU acceleration (NVENC/AMF/QSV) or CPU.
pub fn build_compress_args(
    input: &Path,
    output_path: &Path,
    opts: &VideoOptions,
    hw_encoder: Option<&str>,
    copy_audio: bool,
) -> Vec<String> {
    build_compress_args_tuned_with_dur(
        input,
        output_path,
        opts,
        hw_encoder,
        copy_audio,
        None,
        None,
        None,
    )
}

pub fn build_compress_args_tuned(
    input: &Path,
    output_path: &Path,
    opts: &VideoOptions,
    hw_encoder: Option<&str>,
    copy_audio: bool,
    source_height: Option<u32>,
    source_video_kbps: Option<u64>,
) -> Vec<String> {
    build_compress_args_tuned_with_dur(
        input,
        output_path,
        opts,
        hw_encoder,
        copy_audio,
        source_height,
        source_video_kbps,
        None,
    )
}

fn effective_crf(opts: &VideoOptions) -> u8 {
    match opts.compression_level.as_deref() {
        Some("light") => 21,
        Some("balanced") => 26,
        Some("strong") => 31,
        _ => opts.crf.unwrap_or(26).clamp(16, 40),
    }
}

fn build_video_filter_chain(
    opts: &VideoOptions,
    source_height: Option<u32>,
    is_webm: bool,
) -> String {
    let mut chain = Vec::new();
    match opts.crop_aspect.as_deref() {
        Some("16:9") => chain.push("crop='min(iw,ih*16/9)':'min(ih,iw*9/16)'".to_string()),
        Some("9:16") => chain.push("crop='min(iw,ih*9/16)':'min(ih,iw*16/9)'".to_string()),
        Some("1:1") => chain.push("crop='min(iw,ih)':'min(iw,ih)'".to_string()),
        Some("4:3") => chain.push("crop='min(iw,ih*4/3)':'min(ih,iw*3/4)'".to_string()),
        _ => {}
    }

    match opts.rotate_deg.unwrap_or(0) % 360 {
        90 => chain.push("transpose=1".to_string()),
        180 => chain.push("transpose=1,transpose=1".to_string()),
        270 => chain.push("transpose=2".to_string()),
        _ => {}
    }
    if opts.flip_h.unwrap_or(false) {
        chain.push("hflip".to_string());
    }
    if opts.flip_v.unwrap_or(false) {
        chain.push("vflip".to_string());
    }

    let prevent_upscale = opts.operation == "compress";
    let scale_filter = match opts.target_height.filter(|&h| h >= 144) {
        Some(h) => {
            let even_h = (h.clamp(144, 2160) / 2) * 2;
            match (prevent_upscale, source_height) {
                (true, Some(src_h)) if src_h > 0 && src_h <= even_h => {
                    "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string()
                }
                (true, None) => format!("scale=-2:'min({even_h},ih)':flags=fast_bilinear"),
                _ => format!("scale=-2:{even_h}:flags=fast_bilinear"),
            }
        }
        None => "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
    };
    chain.push(scale_filter);

    if let Some(spd) = opts
        .playback_speed
        .filter(|&s| (s - 1.0).abs() > 0.02)
        .map(|s| s.clamp(0.5, 2.0))
    {
        chain.push(format!("setpts=PTS/{spd:.3}"));
    }

    if !is_webm {
        chain.push("format=yuv420p".to_string());
    }
    chain.join(",")
}

#[allow(clippy::too_many_arguments)]
pub fn build_compress_args_tuned_with_dur(
    input: &Path,
    output_path: &Path,
    opts: &VideoOptions,
    hw_encoder: Option<&str>,
    copy_audio: bool,
    source_height: Option<u32>,
    source_video_kbps: Option<u64>,
    source_duration_sec: Option<f64>,
) -> Vec<String> {
    let mut args = Vec::new();
    let ext = output_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();

    // Only use -hwaccel auto with NVENC/QSV (D3D9 hwaccel breaks AMD AMF initialization).
    if ext != "webm" {
        if let Some(enc) = hw_encoder {
            if enc.ends_with("_nvenc") || enc.ends_with("_qsv") {
                args.extend(["-hwaccel".into(), "auto".into()]);
            }
        }
    }

    if let Some(start) = opts.start_sec.filter(|s| *s > 0.0) {
        args.extend(["-ss".into(), format!("{start:.3}")]);
    }
    args.extend(["-i".into(), input.to_string_lossy().to_string()]);
    if let Some(dur) = opts.duration_sec.filter(|d| *d > 0.0) {
        args.extend(["-t".into(), format!("{dur:.3}")]);
    }

    let crf = effective_crf(opts);
    let vf_chain = build_video_filter_chain(opts, source_height, ext == "webm");

    // Target size in MB overrides pure CRF to guarantee predictable compact output size.
    let explicit_target_kbps = opts
        .target_size_mb
        .filter(|&mb| mb >= 0.2)
        .zip(source_duration_sec.filter(|&d| d > 0.5))
        .map(|(mb, dur)| {
            let total_kbps = (mb * 8_192.0) / dur;
            let audio_kbps = if total_kbps < 1_000.0 { 64.0 } else { 96.0 };
            (total_kbps - audio_kbps).round().clamp(110.0, 24000.0) as u64
        });

    if ext == "webm" {
        args.extend([
            "-vf".into(),
            vf_chain,
            "-c:v".into(),
            "libvpx-vp9".into(),
            "-crf".into(),
            crf.to_string(),
            "-b:v".into(),
            explicit_target_kbps
                .map(|k| format!("{k}k"))
                .unwrap_or_else(|| "0".into()),
            "-deadline".into(),
            "realtime".into(),
            "-cpu-used".into(),
            "4".into(),
            "-row-mt".into(),
            "1".into(),
            "-c:a".into(),
            "libopus".into(),
        ]);
        if let Some(spd) = opts
            .playback_speed
            .filter(|&s| (s - 1.0).abs() > 0.02)
            .map(|s| s.clamp(0.5, 2.0))
        {
            args.extend(["-af".into(), format!("atempo={spd:.3}")]);
        }
        args.push(output_path.to_string_lossy().to_string());
        return args;
    }

    let speed = opts.speed_preset.as_deref().unwrap_or("auto");
    let use_hw = if opts.hw_mode.as_deref() == Some("cpu") {
        None
    } else {
        hw_encoder
    };

    let gpu_cq = if opts.operation == "compress" {
        (crf + 4).clamp(20, 46)
    } else {
        crf
    };

    args.extend(["-vf".into(), vf_chain]);
    let bv_str = explicit_target_kbps
        .map(|k| format!("{k}k"))
        .unwrap_or_else(|| "0".into());

    let nv_preset = match speed {
        "ultrafast" => "p1",
        "superfast" => "p2",
        "faster" => "p4",
        "fast" | "balanced" => "p5",
        "medium" => "p5",
        "slow" => "p6",
        _ => "p3",
    };
    let amf_quality = match speed {
        "slow" | "medium" => "quality",
        "balanced" | "fast" => "balanced",
        _ => "speed",
    };

    match use_hw {
        Some("h264_nvenc") => {
            args.extend([
                "-c:v".into(),
                "h264_nvenc".into(),
                "-preset".into(),
                nv_preset.into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                gpu_cq.to_string(),
                "-b:v".into(),
                bv_str,
            ]);
        }
        Some("hevc_nvenc") => {
            args.extend([
                "-c:v".into(),
                "hevc_nvenc".into(),
                "-preset".into(),
                nv_preset.into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                gpu_cq.to_string(),
                "-b:v".into(),
                bv_str,
                "-tag:v".into(),
                "hvc1".into(),
            ]);
        }
        Some("av1_nvenc") => {
            args.extend([
                "-c:v".into(),
                "av1_nvenc".into(),
                "-preset".into(),
                nv_preset.into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                gpu_cq.to_string(),
                "-b:v".into(),
                bv_str,
            ]);
        }
        Some("h264_amf") | Some("hevc_amf") | Some("av1_amf") => {
            let amf_enc = use_hw.unwrap_or("h264_amf");
            args.extend([
                "-c:v".into(),
                amf_enc.into(),
                "-quality".into(),
                amf_quality.into(),
            ]);
            if let Some(k) = explicit_target_kbps {
                args.extend([
                    "-rc".into(),
                    "vbr_peak".into(),
                    "-b:v".into(),
                    format!("{k}k"),
                ]);
            } else {
                args.extend([
                    "-rc".into(),
                    "cqp".into(),
                    "-qp_i".into(),
                    gpu_cq.to_string(),
                    "-qp_p".into(),
                    gpu_cq.to_string(),
                ]);
            }
            if amf_enc == "hevc_amf" {
                args.extend(["-tag:v".into(), "hvc1".into()]);
            }
        }
        Some("h264_qsv") | Some("hevc_qsv") | Some("av1_qsv") => {
            let qsv_enc = use_hw.unwrap_or("h264_qsv");
            let qsv_preset = match speed {
                "slow" => "slow",
                "medium" => "medium",
                "fast" | "balanced" => "faster",
                _ => "veryfast",
            };
            args.extend([
                "-c:v".into(),
                qsv_enc.into(),
                "-preset".into(),
                qsv_preset.into(),
            ]);
            if let Some(k) = explicit_target_kbps {
                args.extend(["-b:v".into(), format!("{k}k")]);
            } else {
                args.extend(["-global_quality".into(), gpu_cq.to_string()]);
            }
        }
        Some("h264_videotoolbox") | Some("hevc_videotoolbox") => {
            let vt_enc = use_hw.unwrap_or("h264_videotoolbox");
            args.extend(["-c:v".into(), vt_enc.into()]);
            if let Some(k) = explicit_target_kbps {
                args.extend(["-b:v".into(), format!("{k}k")]);
            } else {
                let q = (100_i32 - (crf as i32 * 2)).clamp(35, 85);
                args.extend(["-q:v".into(), q.to_string()]);
            }
            if vt_enc == "hevc_videotoolbox" {
                args.extend(["-tag:v".into(), "hvc1".into()]);
            }
        }
        _ => {
            let want_av1 = opts
                .codec
                .as_deref()
                .map(|c| c.eq_ignore_ascii_case("av1"))
                .unwrap_or(false);
            let want_vp9 = opts
                .codec
                .as_deref()
                .map(|c| c.eq_ignore_ascii_case("vp9"))
                .unwrap_or(false);
            let want_hevc = opts
                .codec
                .as_deref()
                .map(|c| c.eq_ignore_ascii_case("hevc") || c.eq_ignore_ascii_case("h265"))
                .unwrap_or(false);

            if want_av1 {
                let svt_preset = match speed {
                    "ultrafast" => "12",
                    "superfast" => "10",
                    "veryfast" | "auto" => "8",
                    "faster" => "7",
                    "fast" | "balanced" => "6",
                    "medium" => "5",
                    "slow" => "4",
                    _ => "8",
                };
                args.extend([
                    "-c:v".into(),
                    "libsvtav1".into(),
                    "-preset".into(),
                    svt_preset.into(),
                ]);
                if let Some(k) = explicit_target_kbps {
                    args.extend(["-b:v".into(), format!("{k}k")]);
                } else {
                    args.extend(["-crf".into(), crf.to_string()]);
                }
            } else if want_vp9 {
                args.extend([
                    "-c:v".into(),
                    "libvpx-vp9".into(),
                    "-crf".into(),
                    crf.to_string(),
                    "-b:v".into(),
                    explicit_target_kbps
                        .map(|k| format!("{k}k"))
                        .unwrap_or_else(|| "0".into()),
                    "-deadline".into(),
                    if speed == "slow" { "good" } else { "realtime" }.into(),
                    "-cpu-used".into(),
                    if speed == "slow" { "2" } else { "5" }.into(),
                    "-row-mt".into(),
                    "1".into(),
                ]);
            } else {
                let preset = match speed {
                    "ultrafast" => "ultrafast",
                    "superfast" => "superfast",
                    "veryfast" | "auto" => "veryfast",
                    "faster" => "faster",
                    "fast" | "balanced" => "fast",
                    "medium" => "medium",
                    "slow" => "slow",
                    _ => "veryfast",
                };
                args.extend([
                    "-c:v".into(),
                    if want_hevc { "libx265" } else { "libx264" }.into(),
                    "-preset".into(),
                    preset.into(),
                ]);
                if let Some(k) = explicit_target_kbps {
                    args.extend(["-b:v".into(), format!("{k}k")]);
                } else {
                    args.extend(["-crf".into(), crf.to_string()]);
                }
            }
            args.extend(["-threads".into(), "0".into()]);
        }
    }

    if let Some(k) = explicit_target_kbps {
        let maxrate = ((k as f64) * 1.25).round() as u64;
        let bufsize = maxrate * 2;
        args.extend([
            "-maxrate".into(),
            format!("{maxrate}k"),
            "-bufsize".into(),
            format!("{bufsize}k"),
        ]);
    } else if opts.operation == "compress" {
        if let Some(src_kbps) = source_video_kbps.filter(|&k| k > 100) {
            let base_ratio = (1.02 - ((crf as f64 - 16.0) * 0.032)).clamp(0.24, 0.90);
            let maxrate = ((src_kbps as f64) * base_ratio)
                .round()
                .clamp(120.0, 24000.0) as u64;
            let bufsize = maxrate * 2;
            args.extend([
                "-maxrate".into(),
                format!("{maxrate}k"),
                "-bufsize".into(),
                format!("{bufsize}k"),
            ]);
        }
    }

    let spd_opt = opts
        .playback_speed
        .filter(|&s| (s - 1.0).abs() > 0.02)
        .map(|s| s.clamp(0.5, 2.0));
    if let Some(spd) = spd_opt {
        args.extend([
            "-af".into(),
            format!("atempo={spd:.3}"),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "128k".into(),
        ]);
    } else if explicit_target_kbps.is_some() || opts.compression_level.as_deref() == Some("strong")
    {
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "96k".into()]);
    } else if copy_audio {
        args.extend(["-c:a".into(), "copy".into()]);
    } else {
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "128k".into()]);
    }
    if ext == "mp4" || ext == "mov" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    args.push(output_path.to_string_lossy().to_string());
    args
}

async fn extract_preview_frame_data_url(
    ffmpeg: &Path,
    video_path: &Path,
    seek_sec: f64,
    out_jpg: &Path,
) -> Option<String> {
    let args = vec![
        "-y".into(),
        "-ss".into(),
        format!("{seek_sec:.3}"),
        "-i".into(),
        video_path.to_string_lossy().to_string(),
        "-frames:v".into(),
        "1".into(),
        "-vf".into(),
        "scale='min(820,iw)':-2".into(),
        "-q:v".into(),
        "5".into(),
        out_jpg.to_string_lossy().to_string(),
    ];
    let cancel = CancelToken::default();
    if run_ffmpeg_with_progress(ffmpeg, args, 1.0, "Frame", &cancel, |_, _| {})
        .await
        .is_ok()
    {
        if let Ok(bytes) = std::fs::read(out_jpg) {
            if !bytes.is_empty() {
                let b64 = crate::storage::encode_base64(&bytes);
                return Some(format!("data:image/jpeg;base64,{b64}"));
            }
        }
    }
    None
}

/// Encodes a real 3-second slice using the exact compression configuration to report factual output size delta.
pub async fn preview_video_compress(
    input: &Path,
    opts: &VideoOptions,
    settings: &AppSettings,
) -> AppResult<VideoCompressSampleResult> {
    let ffmpeg = resolve_ffmpeg(settings)?;
    let info = probe_media(input, settings).await?;
    let total_dur = info.duration_sec.max(0.5);
    let sample_dur = total_dur.min(3.0);
    let sample_start = if total_dur > 8.0 {
        (total_dur * 0.2).min(total_dur - sample_dur)
    } else {
        0.0
    };

    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "vpreview")?;
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let raw_slice = ws.child(&format!("slice.{ext}"));
    let out_ext = if opts.output_format.trim().is_empty() {
        "mp4"
    } else {
        opts.output_format.trim()
    };
    let out_slice = ws.child(&format!("preview.{out_ext}"));

    let slice_args = vec![
        "-ss".into(),
        format!("{sample_start:.3}"),
        "-t".into(),
        format!("{sample_dur:.3}"),
        "-i".into(),
        input.to_string_lossy().to_string(),
        "-c".into(),
        "copy".into(),
        raw_slice.to_string_lossy().to_string(),
    ];
    let cancel = CancelToken::default();
    run_ffmpeg_with_progress(
        &ffmpeg,
        slice_args,
        sample_dur,
        "Extrait",
        &cancel,
        |_, _| {},
    )
    .await?;

    let slice_bytes = std::fs::metadata(&raw_slice)?.len().max(1);
    let slice_info = probe_media(&raw_slice, settings).await.ok();
    let actual_dur = slice_info
        .as_ref()
        .map(|m| m.duration_sec)
        .filter(|&d| d > 0.2)
        .unwrap_or(sample_dur);

    let caps = probe_gpu_capabilities(settings).await;
    let codec = opts.codec.as_deref().unwrap_or("h264");
    let hw_mode = opts.hw_mode.as_deref().unwrap_or("auto");
    let mut hw = pick_hw_encoder(&caps, codec, hw_mode);

    let audio_codec = info
        .streams
        .iter()
        .find(|s| s.codec_type == "audio")
        .map(|s| s.codec_name.to_ascii_lowercase())
        .unwrap_or_default();
    let copy_audio = matches!(
        audio_codec.as_str(),
        "aac" | "mp3" | "ac3" | "eac3" | "alac" | ""
    );
    let src_h = source_video_height(Some(&info));
    let src_kbps = compute_source_video_kbps(Some(&info));

    let args = build_compress_args_tuned_with_dur(
        &raw_slice,
        &out_slice,
        opts,
        hw.as_deref(),
        copy_audio,
        src_h,
        src_kbps,
        Some(total_dur),
    );
    if let Err(err) = run_ffmpeg_with_progress(
        &ffmpeg,
        args,
        actual_dur,
        "Test compression 3s",
        &cancel,
        |_, _| {},
    )
    .await
    {
        if hw.is_none() {
            return Err(err);
        }
        hw = None;
        let cpu_args = build_compress_args_tuned_with_dur(
            &raw_slice,
            &out_slice,
            opts,
            None,
            false,
            src_h,
            src_kbps,
            Some(total_dur),
        );
        run_ffmpeg_with_progress(
            &ffmpeg,
            cpu_args,
            actual_dur,
            "Test compression CPU 3s",
            &cancel,
            |_, _| {},
        )
        .await?;
    }

    let out_bytes = std::fs::metadata(&out_slice)?.len();
    let out_probe = probe_media(&out_slice, settings).await.ok();
    let out_v = out_probe
        .as_ref()
        .and_then(|m| m.streams.iter().find(|s| s.codec_type == "video"));

    let mid = (actual_dur * 0.45).max(0.05);
    let before_frame_data_url =
        extract_preview_frame_data_url(&ffmpeg, &raw_slice, mid, &ws.child("before.jpg")).await;
    let after_frame_data_url =
        extract_preview_frame_data_url(&ffmpeg, &out_slice, mid, &ws.child("after.jpg")).await;

    let ratio = out_bytes as f64 / slice_bytes as f64;
    let delta_percent = ((out_bytes as f64 - slice_bytes as f64) / slice_bytes as f64) * 100.0;
    let estimated_final_bytes = ((info.file_size as f64) * ratio).round().max(1024.0) as u64;
    let estimated_saved_bytes = (info.file_size as i64) - (estimated_final_bytes as i64);
    let encoder_used = hw.unwrap_or_else(|| {
        if out_ext.eq_ignore_ascii_case("webm") || codec.eq_ignore_ascii_case("vp9") {
            "libvpx-vp9 (CPU)".into()
        } else if codec.eq_ignore_ascii_case("av1") {
            "libsvtav1 (CPU)".into()
        } else if codec.eq_ignore_ascii_case("hevc") || codec.eq_ignore_ascii_case("h265") {
            "libx265 (CPU)".into()
        } else {
            "libx264 (CPU)".into()
        }
    });

    let warning_message = if out_bytes >= slice_bytes {
        Some(format!(
            "Attention : sur l'extrait de {:.1}s, ces réglages augmentent la taille (+{:.0}%). Activez « Compression forte » ou indiquez une taille cible en Mo.",
            actual_dur,
            delta_percent.abs()
        ))
    } else {
        None
    };

    Ok(VideoCompressSampleResult {
        sample_duration_sec: actual_dur,
        sample_source_bytes: slice_bytes,
        sample_output_bytes: out_bytes,
        delta_percent,
        estimated_final_bytes,
        source_total_bytes: info.file_size,
        estimated_saved_bytes,
        target_width: out_v.and_then(|s| s.width),
        target_height: out_v.and_then(|s| s.height),
        encoder_used,
        warning_message,
        before_frame_data_url,
        after_frame_data_url,
    })
}

pub async fn process_video<F>(
    input: &Path,
    output_path: &Path,
    opts: &VideoOptions,
    settings: &AppSettings,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<Vec<String>>
where
    F: FnMut(u8, String),
{
    on_progress(2, "Analyse vidéo & sélection accélération GPU...".into());
    let ffmpeg = resolve_ffmpeg(settings)?;
    let info = probe_media(input, settings).await.ok();
    let duration = info.as_ref().map(|m| m.duration_sec).unwrap_or(0.0);
    let src_h = source_video_height(info.as_ref());
    let src_kbps = compute_source_video_kbps(info.as_ref());
    let audio_codec = info
        .as_ref()
        .and_then(|m| m.streams.iter().find(|s| s.codec_type == "audio"))
        .map(|s| s.codec_name.to_ascii_lowercase())
        .unwrap_or_default();
    let copy_audio = matches!(
        audio_codec.as_str(),
        "aac" | "mp3" | "ac3" | "eac3" | "alac" | ""
    );

    if opts.operation == "frames" {
        let fps = opts.fps.unwrap_or(1).clamp(1, 30);
        let stem = input
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("frame");
        let pattern = output_path.join(format!("{stem}_%04d.png"));
        let args = vec![
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vf".into(),
            format!("fps={fps}"),
            pattern.to_string_lossy().to_string(),
        ];
        on_progress(5, "Extraction des images (frames)...".into());
        run_ffmpeg_with_progress(
            &ffmpeg,
            args,
            duration,
            "Extraction frames",
            cancel,
            on_progress,
        )
        .await?;
        let mut files = Vec::new();
        for entry in std::fs::read_dir(output_path)? {
            let p = entry?.path();
            if p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(&format!("{stem}_")) && n.ends_with(".png"))
                .unwrap_or(false)
            {
                files.push(p.to_string_lossy().to_string());
            }
        }
        files.sort();
        return Ok(files);
    }

    if opts.operation == "gif" {
        let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "ffgif")?;
        let palette = ws.child("palette.png");
        let fps = opts.fps.unwrap_or(12).clamp(2, 30);
        let height = opts.target_height.unwrap_or(480).clamp(120, 1080);

        let mut p_args = Vec::new();
        if let Some(start) = opts.start_sec.filter(|s| *s > 0.0) {
            p_args.extend(["-ss".into(), format!("{start:.3}")]);
        }
        if let Some(dur) = opts.duration_sec.filter(|d| *d > 0.0) {
            p_args.extend(["-t".into(), format!("{dur:.3}")]);
        }
        p_args.extend([
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-vf".into(),
            format!("fps={fps},scale=-2:{height}:flags=lanczos,palettegen"),
            palette.to_string_lossy().to_string(),
        ]);
        on_progress(10, "Génération de la palette GIF...".into());
        run_ffmpeg_with_progress(&ffmpeg, p_args, duration, "Palette GIF", cancel, |_, _| {})
            .await?;

        let mut g_args = Vec::new();
        if let Some(start) = opts.start_sec.filter(|s| *s > 0.0) {
            g_args.extend(["-ss".into(), format!("{start:.3}")]);
        }
        if let Some(dur) = opts.duration_sec.filter(|d| *d > 0.0) {
            g_args.extend(["-t".into(), format!("{dur:.3}")]);
        }
        g_args.extend([
            "-i".into(),
            input.to_string_lossy().to_string(),
            "-i".into(),
            palette.to_string_lossy().to_string(),
            "-lavfi".into(),
            format!("fps={fps},scale=-2:{height}:flags=lanczos[x];[x][1:v]paletteuse"),
            output_path.to_string_lossy().to_string(),
        ]);
        on_progress(45, "Encodage du GIF...".into());
        run_ffmpeg_with_progress(
            &ffmpeg,
            g_args,
            duration,
            "Encodage GIF",
            cancel,
            on_progress,
        )
        .await?;
        return Ok(vec![output_path.to_string_lossy().to_string()]);
    }

    if opts.operation == "compress" || opts.operation == "resize" || opts.operation == "edit" {
        let caps = probe_gpu_capabilities(settings).await;
        let codec = opts.codec.as_deref().unwrap_or("h264");
        let hw_mode = opts.hw_mode.as_deref().unwrap_or("auto");
        let hw = pick_hw_encoder(&caps, codec, hw_mode);

        let label = match hw.as_deref() {
            Some(enc) => format!("Accélération GPU ({enc})"),
            None => "Encodage CPU rapide".into(),
        };
        on_progress(5, format!("{label} — démarrage..."));
        let primary_args = build_compress_args_tuned_with_dur(
            input,
            output_path,
            opts,
            hw.as_deref(),
            copy_audio,
            src_h,
            src_kbps,
            if duration > 0.5 { Some(duration) } else { None },
        );
        let res = run_ffmpeg_with_progress(
            &ffmpeg,
            primary_args,
            duration,
            &label,
            cancel,
            &mut on_progress,
        )
        .await;
        if let Err(err) = res {
            if matches!(err, AppError::Cancelled) || hw.is_none() {
                return Err(err);
            }
            on_progress(6, "Bascule automatique vers encodage CPU...".into());
            let cpu_args = build_compress_args_tuned_with_dur(
                input,
                output_path,
                opts,
                None,
                false,
                src_h,
                src_kbps,
                if duration > 0.5 { Some(duration) } else { None },
            );
            run_ffmpeg_with_progress(
                &ffmpeg,
                cpu_args,
                duration,
                "Encodage CPU",
                cancel,
                on_progress,
            )
            .await?;
        }
        return Ok(vec![output_path.to_string_lossy().to_string()]);
    }

    if opts.operation == "enhance" {
        let caps = probe_gpu_capabilities(settings).await;
        let codec = opts.codec.as_deref().unwrap_or("h264");
        let hw_mode = opts.hw_mode.as_deref().unwrap_or("auto");
        let hw = pick_hw_encoder(&caps, codec, hw_mode);
        let crf = opts.crf.unwrap_or(23).clamp(16, 36);
        let gpu_cq = (crf + 3).clamp(18, 42);

        let mut vf_parts = vec![
            "yadif=mode=0:parity=-1:deint=1".to_string(),
            "hqdn3d=1.5:1.5:6:6".to_string(),
        ];
        if let Some(h) = opts.target_height.filter(|&v| v >= 144) {
            let even_h = (h.clamp(144, 2160) / 2) * 2;
            vf_parts.push(format!("scale=-2:'min({even_h},ih)':flags=lanczos"));
        }
        vf_parts.push("format=yuv420p".into());

        let mut e_args = Vec::new();
        if let Some(enc) = hw.as_deref() {
            if enc.ends_with("_nvenc") || enc.ends_with("_qsv") {
                e_args.extend(["-hwaccel".into(), "auto".into()]);
            }
        }
        e_args.extend(["-i".into(), input.to_string_lossy().to_string()]);
        e_args.extend(["-vf".into(), vf_parts.join(",")]);
        if !audio_codec.is_empty() {
            e_args.extend([
                "-af".into(),
                "loudnorm=I=-16:TP=-1.5:LRA=11".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "160k".into(),
            ]);
        }
        match hw.as_deref() {
            Some("h264_nvenc") => e_args.extend([
                "-c:v".into(),
                "h264_nvenc".into(),
                "-preset".into(),
                "p3".into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                gpu_cq.to_string(),
                "-b:v".into(),
                "0".into(),
            ]),
            Some("hevc_nvenc") => e_args.extend([
                "-c:v".into(),
                "hevc_nvenc".into(),
                "-preset".into(),
                "p3".into(),
                "-rc".into(),
                "vbr".into(),
                "-cq".into(),
                gpu_cq.to_string(),
                "-b:v".into(),
                "0".into(),
                "-tag:v".into(),
                "hvc1".into(),
            ]),
            Some("h264_amf") => e_args.extend([
                "-c:v".into(),
                "h264_amf".into(),
                "-quality".into(),
                "balanced".into(),
                "-rc".into(),
                "cqp".into(),
                "-qp_i".into(),
                gpu_cq.to_string(),
                "-qp_p".into(),
                gpu_cq.to_string(),
            ]),
            Some("hevc_amf") => e_args.extend([
                "-c:v".into(),
                "hevc_amf".into(),
                "-quality".into(),
                "balanced".into(),
                "-rc".into(),
                "cqp".into(),
                "-qp_i".into(),
                gpu_cq.to_string(),
                "-qp_p".into(),
                gpu_cq.to_string(),
                "-tag:v".into(),
                "hvc1".into(),
            ]),
            _ => e_args.extend([
                "-c:v".into(),
                if codec.eq_ignore_ascii_case("hevc") {
                    "libx265"
                } else {
                    "libx264"
                }
                .into(),
                "-preset".into(),
                "veryfast".into(),
                "-crf".into(),
                crf.to_string(),
                "-threads".into(),
                "0".into(),
            ]),
        }
        e_args.extend([
            "-movflags".into(),
            "+faststart".into(),
            output_path.to_string_lossy().to_string(),
        ]);

        on_progress(
            5,
            "Désentrelacement, débruitage léger & normalisation audio...".into(),
        );
        run_ffmpeg_with_progress(
            &ffmpeg,
            e_args,
            duration,
            "Amélioration Vidéo",
            cancel,
            on_progress,
        )
        .await?;
        return Ok(vec![output_path.to_string_lossy().to_string()]);
    }

    let mut args = Vec::new();
    if let Some(start) = opts.start_sec.filter(|s| *s > 0.0) {
        args.extend(["-ss".into(), format!("{start:.3}")]);
    }
    args.extend(["-i".into(), input.to_string_lossy().to_string()]);
    if let Some(dur) = opts.duration_sec.filter(|d| *d > 0.0) {
        args.extend(["-t".into(), format!("{dur:.3}")]);
    }

    match opts.operation.as_str() {
        "extract_audio" => {
            args.push("-vn".into());
        }
        "mute" => {
            args.extend(["-c:v".into(), "copy".into(), "-an".into()]);
        }
        "subtitles" => {
            let sub_codec = if opts.output_format.eq_ignore_ascii_case("vtt") {
                "webvtt"
            } else {
                "srt"
            };
            args.extend([
                "-map".into(),
                "0:s:0".into(),
                "-c:s".into(),
                sub_codec.into(),
            ]);
        }
        "trim" if opts.fast_trim.unwrap_or(true) => {
            args.extend([
                "-c".into(),
                "copy".into(),
                "-avoid_negative_ts".into(),
                "make_zero".into(),
            ]);
        }
        _ => {
            args.extend(["-threads".into(), "0".into()]);
        }
    }

    args.push(output_path.to_string_lossy().to_string());
    on_progress(5, "Traitement Vidéo FFmpeg...".into());
    run_ffmpeg_with_progress(
        &ffmpeg,
        args,
        duration,
        "Traitement Vidéo",
        cancel,
        on_progress,
    )
    .await?;
    Ok(vec![output_path.to_string_lossy().to_string()])
}

/// Concatenates multiple videos into a single file (instant lossless demuxer or unified GPU/CPU re-encode).
pub async fn merge_videos<F>(
    inputs: &[PathBuf],
    output_path: &Path,
    opts: &VideoOptions,
    settings: &AppSettings,
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<u64>
where
    F: FnMut(u8, String),
{
    if inputs.len() < 2 {
        return Err(AppError::Validation(
            "sélectionnez au moins 2 vidéos à fusionner".into(),
        ));
    }
    let ffmpeg = resolve_ffmpeg(settings)?;
    on_progress(4, "Analyse des vidéos à fusionner...".into());
    let mut total_dur = 0.0f64;
    for p in inputs {
        if let Ok(m) = probe_media(p, settings).await {
            total_dur += m.duration_sec;
        }
    }

    let ws = TempWorkspace::create(&PathBuf::from(&settings.temp_dir), "ffvconcat")?;
    let list_file = ws.child("concat.txt");
    let mut body = String::new();
    for p in inputs {
        let escaped = p.to_string_lossy().replace('\'', "'\\''");
        body.push_str(&format!("file '{escaped}'\n"));
    }
    std::fs::write(&list_file, body)?;

    let lossless = opts.fast_trim.unwrap_or(true);
    let mut args = vec![
        "-f".into(),
        "concat".into(),
        "-safe".into(),
        "0".into(),
        "-i".into(),
        list_file.to_string_lossy().to_string(),
    ];
    if lossless {
        args.extend([
            "-c".into(),
            "copy".into(),
            "-movflags".into(),
            "+faststart".into(),
            output_path.to_string_lossy().to_string(),
        ]);
        on_progress(15, "Fusion vidéo sans perte (flux direct)...".into());
        if run_ffmpeg_with_progress(
            &ffmpeg,
            args,
            total_dur,
            "Fusion Vidéo",
            cancel,
            &mut on_progress,
        )
        .await
        .is_ok()
        {
            return Ok(std::fs::metadata(output_path)?.len());
        }
        on_progress(
            20,
            "Codecs mixtes détectés — bascule vers ré-encodage unifié GPU/CPU...".into(),
        );
    }

    // Unified re-encode fallback (handles mismatched codecs safely)
    let first_probe = probe_media(&inputs[0], settings).await.ok();
    let v_stream = first_probe
        .as_ref()
        .and_then(|m| m.streams.iter().find(|s| s.codec_type == "video"));
    let target_w = v_stream.and_then(|s| s.width).unwrap_or(1280).max(320);
    let target_h = opts
        .target_height
        .unwrap_or_else(|| v_stream.and_then(|s| s.height).unwrap_or(720))
        .max(240);
    let caps = probe_gpu_capabilities(settings).await;
    let hw = pick_hw_encoder(
        &caps,
        opts.codec.as_deref().unwrap_or("h264"),
        opts.hw_mode.as_deref().unwrap_or("auto"),
    );

    let mut u_args = Vec::new();
    let mut filter_inputs = String::new();
    let mut concat_refs = String::new();
    for (idx, p) in inputs.iter().enumerate() {
        u_args.extend(["-i".into(), p.to_string_lossy().to_string()]);
        filter_inputs.push_str(&format!(
            "[{idx}:v]scale={target_w}:{target_h}:force_original_aspect_ratio=decrease,pad={target_w}:{target_h}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p[v{idx}];"
        ));
        concat_refs.push_str(&format!("[v{idx}][{idx}:a]"));
    }
    let filter_complex = format!(
        "{filter_inputs}{concat_refs}concat=n={}:v=1:a=1[v][a]",
        inputs.len()
    );
    u_args.extend([
        "-filter_complex".into(),
        filter_complex,
        "-map".into(),
        "[v]".into(),
        "-map".into(),
        "[a]".into(),
    ]);
    match hw.as_deref() {
        Some("h264_nvenc") => u_args.extend([
            "-c:v".into(),
            "h264_nvenc".into(),
            "-preset".into(),
            "p3".into(),
            "-cq".into(),
            "25".into(),
        ]),
        Some("hevc_nvenc") => u_args.extend([
            "-c:v".into(),
            "hevc_nvenc".into(),
            "-preset".into(),
            "p3".into(),
            "-cq".into(),
            "26".into(),
        ]),
        Some("h264_amf") => u_args.extend([
            "-c:v".into(),
            "h264_amf".into(),
            "-quality".into(),
            "speed".into(),
        ]),
        _ => u_args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "veryfast".into(),
            "-crf".into(),
            "24".into(),
        ]),
    }
    u_args.extend([
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "128k".into(),
        "-movflags".into(),
        "+faststart".into(),
        output_path.to_string_lossy().to_string(),
    ]);
    run_ffmpeg_with_progress(
        &ffmpeg,
        u_args,
        total_dur,
        "Fusion Vidéo unifiée",
        cancel,
        on_progress,
    )
    .await?;
    Ok(std::fs::metadata(output_path)?.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_args_use_fast_presets_gpu_hwaccel_hevc_and_webm_vp9() {
        let opts = VideoOptions {
            operation: "compress".into(),
            output_format: "mp4".into(),
            crf: Some(26),
            codec: Some("h264".into()),
            hw_mode: Some("auto".into()),
            speed_preset: Some("auto".into()),
            skip_if_larger: Some(true),
            ..Default::default()
        };
        let cpu_args =
            build_compress_args(Path::new("in.mp4"), Path::new("out.mp4"), &opts, None, true);
        assert!(cpu_args.windows(2).any(|w| w == ["-preset", "veryfast"]));
        assert!(cpu_args.windows(2).any(|w| w == ["-c:a", "copy"]));
        assert!(cpu_args
            .windows(2)
            .any(|w| w == ["-movflags", "+faststart"]));

        // NVENC uses calibrated gpu_cq (crf + 4 = 30) and source-aware -maxrate cap
        let gpu_args = build_compress_args_tuned(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &opts,
            Some("hevc_nvenc"),
            true,
            Some(360),
            Some(420),
        );
        assert!(gpu_args.windows(2).any(|w| w == ["-hwaccel", "auto"]));
        assert!(gpu_args.windows(2).any(|w| w == ["-c:v", "hevc_nvenc"]));
        assert!(gpu_args.windows(2).any(|w| w == ["-cq", "30"]));
        assert!(gpu_args.iter().any(|a| a == "-maxrate"));

        let amf_args = build_compress_args(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &opts,
            Some("h264_amf"),
            true,
        );
        assert!(!amf_args.iter().any(|a| a == "-hwaccel"));
        assert!(amf_args.windows(2).any(|w| w == ["-c:v", "h264_amf"]));

        let webm_args = build_compress_args(
            Path::new("in.mp4"),
            Path::new("out.webm"),
            &opts,
            Some("h264_nvenc"),
            true,
        );
        assert!(webm_args.windows(2).any(|w| w == ["-c:v", "libvpx-vp9"]));

        // Compress must NEVER upscale a 360p source when 720p is selected
        let cap720_opts = VideoOptions {
            target_height: Some(720),
            ..opts.clone()
        };
        let no_upscale_args = build_compress_args_tuned(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &cap720_opts,
            None,
            true,
            Some(360),
            Some(500),
        );
        assert!(!no_upscale_args.iter().any(|a| a.contains("720")));
        assert!(no_upscale_args
            .iter()
            .any(|a| a.contains("scale=trunc(iw/2)*2:trunc(ih/2)*2")));

        // Unknown source height uses min(720,ih) filter
        let min_args = build_compress_args(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &cap720_opts,
            None,
            true,
        );
        assert!(min_args.iter().any(|a| a.contains("min(720,ih)")));

        // Explicit resize still allows scaling to target height
        let resize_opts = VideoOptions {
            operation: "resize".into(),
            target_height: Some(720),
            ..opts
        };
        let scaled_args = build_compress_args(
            Path::new("in.mp4"),
            Path::new("out.mp4"),
            &resize_opts,
            None,
            true,
        );
        assert!(scaled_args.iter().any(|a| a.contains("scale=-2:720")));

        let af = build_audio_filters(&AudioOptions {
            operation: "effects".into(),
            output_format: "mp3".into(),
            bitrate_kbps: Some(192),
            start_sec: None,
            duration_sec: None,
            volume_factor: Some(1.4),
            speed_factor: Some(1.25),
            reverse: Some(true),
            normalize: Some(true),
            fade_in_sec: Some(1.5),
            fade_out_sec: None,
            noise_reduce: Some(true),
            voice_clarity: Some(true),
            bass_boost: Some(true),
            trim_silence: Some(true),
            channels: Some(1),
        })
        .unwrap();
        assert!(af.contains("loudnorm="));
        assert!(af.contains("volume=1.40"));
        assert!(af.contains("atempo=1.25"));
        assert!(af.contains("afade=t=in"));
        assert!(af.contains("areverse"));
        assert!(af.contains("afftdn="));
        assert!(af.contains("acompressor="));
        assert!(af.contains("bass="));
        assert!(af.contains("silenceremove="));
    }
}

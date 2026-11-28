use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use crate::jobs::CancelToken;
use crate::storage::TempWorkspace;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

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
    pub operation: String, // convert, trim, merge, extract, volume, normalize
    pub output_format: String,
    pub bitrate_kbps: Option<u32>,
    pub start_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub volume_factor: Option<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoOptions {
    pub operation: String, // convert, compress, trim, frames, gif, extract_audio, resize
    pub output_format: String,
    pub crf: Option<u8>,
    pub start_sec: Option<f64>,
    pub duration_sec: Option<f64>,
    pub target_height: Option<u32>,
    pub fps: Option<u32>,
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

pub async fn probe_media(input: &Path, settings: &AppSettings) -> AppResult<MediaInfo> {
    let ffprobe = resolve_ffprobe(settings).ok_or_else(|| AppError::MissingEngine {
        engine: "FFprobe".into(),
        install_hint: "Installez FFmpeg (inclut ffprobe).".into(),
    })?;

    let out = Command::new(ffprobe)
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
    cancel: &CancelToken,
    mut on_progress: F,
) -> AppResult<()>
where
    F: FnMut(u8, String),
{
    let mut cmd = Command::new(ffmpeg);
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
        while let Ok(Some(line)) = lines.next_line().await {
            if cancel.is_cancelled() {
                let _ = child.kill().await;
                return Err(AppError::Cancelled);
            }
            if let Some(us_str) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = us_str.trim().parse::<f64>() {
                    if duration_sec > 0.0 {
                        let secs = us / 1_000_000.0;
                        let pct = ((secs / duration_sec) * 98.0).clamp(1.0, 99.0) as u8;
                        on_progress(
                            pct,
                            format!("Traitement FFmpeg ({secs:.1}s / {duration_sec:.1}s)"),
                        );
                    }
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
    } else if opts.operation == "volume" {
        let vol = opts.volume_factor.unwrap_or(1.0).clamp(0.1, 5.0);
        args.extend(["-af".into(), format!("volume={vol:.2}")]);
    } else if opts.operation == "normalize" {
        args.extend(["-af".into(), "loudnorm=I=-16:TP=-1.5:LRA=11".into()]);
    }

    if let Some(kbps) = opts.bitrate_kbps {
        args.extend(["-b:a".into(), format!("{}k", kbps.clamp(32, 512))]);
    }
    args.push(output_path.to_string_lossy().to_string());

    on_progress(5, "Démarrage FFmpeg Audio...".into());
    run_ffmpeg_with_progress(&ffmpeg, args, duration, cancel, on_progress).await?;
    Ok(std::fs::metadata(output_path)?.len())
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
    let ffmpeg = resolve_ffmpeg(settings)?;
    let duration = probe_media(input, settings)
        .await
        .map(|m| m.duration_sec)
        .unwrap_or(0.0);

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
        run_ffmpeg_with_progress(&ffmpeg, args, duration, cancel, on_progress).await?;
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
        run_ffmpeg_with_progress(&ffmpeg, p_args, duration, cancel, |_, _| {}).await?;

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
        run_ffmpeg_with_progress(&ffmpeg, g_args, duration, cancel, on_progress).await?;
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
        "compress" => {
            let crf = opts.crf.unwrap_or(26).clamp(16, 40);
            args.extend([
                "-c:v".into(),
                "libx264".into(),
                "-crf".into(),
                crf.to_string(),
                "-preset".into(),
                "medium".into(),
                "-c:a".into(),
                "aac".into(),
            ]);
        }
        "resize" => {
            let h = opts.target_height.unwrap_or(720).clamp(144, 2160);
            args.extend(["-vf".into(), format!("scale=-2:{h}")]);
        }
        _ => {}
    }

    args.push(output_path.to_string_lossy().to_string());
    on_progress(5, "Traitement FFmpeg Vidéo...".into());
    run_ffmpeg_with_progress(&ffmpeg, args, duration, cancel, on_progress).await?;
    Ok(vec![output_path.to_string_lossy().to_string()])
}

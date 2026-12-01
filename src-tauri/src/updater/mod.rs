use crate::errors::{AppError, AppResult};
use crate::jobs::{CancelToken, JobManager, JobStatus, JobUpdate};
use crate::storage::clean_display_path;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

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
pub struct AppUpdateInfo {
    pub current_version: String,
    pub channel: String,
    pub repo: String,
    pub update_available: bool,
    pub latest_tag: Option<String>,
    pub latest_name: Option<String>,
    pub is_prerelease: bool,
    pub published_at: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size_bytes: u64,
    pub status_message: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

pub fn validate_repo_slug(raw: &str) -> AppResult<String> {
    let trimmed = raw
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_end_matches(".git")
        .trim_matches('/');
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() != 2 {
        return Err(AppError::Validation(
            "format de dépôt GitHub invalide (attendu : proprietaire/depot)".into(),
        ));
    }
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if !valid_part(parts[0]) || !valid_part(parts[1]) {
        return Err(AppError::Validation("nom de dépôt GitHub invalide".into()));
    }
    Ok(format!("{}/{}", parts[0], parts[1]))
}

fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim();
    if trimmed.to_ascii_lowercase().starts_with("nightly") {
        return None;
    }
    let cleaned = trimmed.trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?;
    let nums: Vec<u64> = core
        .split('.')
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    if nums.len() < 2 {
        return None;
    }
    Some((
        nums.first().copied().unwrap_or(0),
        nums.get(1).copied().unwrap_or(0),
        nums.get(2).copied().unwrap_or(0),
    ))
}

fn is_newer_tag(current_ver: &str, candidate_tag: &str, channel: &str) -> bool {
    let lower_tag = candidate_tag.to_ascii_lowercase();
    if channel != "nightly" && lower_tag.contains("nightly") {
        return false;
    }
    let cur = parse_semver(current_ver).unwrap_or((0, 7, 2));
    if let Some(cand) = parse_semver(candidate_tag) {
        if cand > cur {
            return true;
        }
        if channel == "nightly" && cand == cur && lower_tag.contains("nightly") {
            return true;
        }
        return false;
    }
    // Date-based nightly tag like "nightly-20261201"
    channel == "nightly" && lower_tag.starts_with("nightly")
}

fn pick_installer_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            })
    }
    #[cfg(target_os = "macos")]
    {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".dmg"))
    }
    #[cfg(target_os = "linux")]
    {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".deb"))
            })
    }
}

pub async fn check_github_update(
    current_version: &str,
    channel: &str,
    repo_raw: &str,
) -> AppUpdateInfo {
    let clean_channel = if channel.eq_ignore_ascii_case("nightly") {
        "nightly".to_string()
    } else {
        "stable".to_string()
    };

    let repo = match validate_repo_slug(repo_raw) {
        Ok(r) => r,
        Err(e) => {
            return AppUpdateInfo {
                current_version: current_version.to_string(),
                channel: clean_channel,
                repo: repo_raw.to_string(),
                update_available: false,
                latest_tag: None,
                latest_name: None,
                is_prerelease: false,
                published_at: None,
                release_notes: None,
                release_url: None,
                asset_name: None,
                asset_url: None,
                asset_size_bytes: 0,
                status_message: e.to_string(),
            };
        }
    };

    let api_url = format!("https://api.github.com/repos/{repo}/releases?per_page=15");
    let repo_clone = repo.clone();
    let cur_clone = current_version.to_string();
    let ch_clone = clean_channel.clone();

    tokio::task::spawn_blocking(move || {
        let mut cmd = Command::new("curl");
        apply_no_window(&mut cmd);
        cmd.args([
            "-fsSL",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: RustPDF-Studio-Updater",
            "--max-time",
            "12",
            &api_url,
        ]);

        let out = match cmd.output() {
            Ok(o) => o,
            Err(e) => {
                return AppUpdateInfo {
                    current_version: cur_clone,
                    channel: ch_clone,
                    repo: repo_clone,
                    update_available: false,
                    latest_tag: None,
                    latest_name: None,
                    is_prerelease: false,
                    published_at: None,
                    release_notes: None,
                    release_url: None,
                    asset_name: None,
                    asset_url: None,
                    asset_size_bytes: 0,
                    status_message: format!("Vérification impossible ({e}) — mode hors-ligne."),
                };
            }
        };

        if !out.status.success() {
            let err_txt = String::from_utf8_lossy(&out.stderr);
            let msg = if err_txt.contains("404") {
                format!("Dépôt GitHub '{repo_clone}' introuvable ou aucune release publiée.")
            } else {
                "Aucune réponse GitHub Releases (vérifiez votre connexion Internet).".to_string()
            };
            return AppUpdateInfo {
                current_version: cur_clone,
                channel: ch_clone,
                repo: repo_clone,
                update_available: false,
                latest_tag: None,
                latest_name: None,
                is_prerelease: false,
                published_at: None,
                release_notes: None,
                release_url: None,
                asset_name: None,
                asset_url: None,
                asset_size_bytes: 0,
                status_message: msg,
            };
        }

        let releases: Vec<GhRelease> = match serde_json::from_slice(&out.stdout) {
            Ok(list) => list,
            Err(e) => {
                return AppUpdateInfo {
                    current_version: cur_clone,
                    channel: ch_clone,
                    repo: repo_clone,
                    update_available: false,
                    latest_tag: None,
                    latest_name: None,
                    is_prerelease: false,
                    published_at: None,
                    release_notes: None,
                    release_url: None,
                    asset_name: None,
                    asset_url: None,
                    asset_size_bytes: 0,
                    status_message: format!("Réponse GitHub illisible : {e}"),
                };
            }
        };

        let selected = if ch_clone == "nightly" {
            releases.into_iter().find(|r| !r.draft)
        } else {
            releases.into_iter().find(|r| {
                !r.draft && !r.prerelease && !r.tag_name.to_ascii_lowercase().contains("nightly")
            })
        };

        let Some(rel) = selected else {
            return AppUpdateInfo {
                current_version: cur_clone,
                channel: ch_clone.clone(),
                repo: repo_clone,
                update_available: false,
                latest_tag: None,
                latest_name: None,
                is_prerelease: false,
                published_at: None,
                release_notes: None,
                release_url: None,
                asset_name: None,
                asset_url: None,
                asset_size_bytes: 0,
                status_message: format!("Aucune release publiée pour le canal {ch_clone}."),
            };
        };

        let newer = is_newer_tag(&cur_clone, &rel.tag_name, &ch_clone);
        let asset = pick_installer_asset(&rel.assets);
        let status_message = if newer {
            format!(
                "Nouvelle version {} disponible ({}) !",
                rel.tag_name,
                if rel.prerelease { "Nightly" } else { "Stable" }
            )
        } else {
            format!(
                "À jour — v{} (dernière {} : {}).",
                cur_clone, ch_clone, rel.tag_name
            )
        };

        AppUpdateInfo {
            current_version: cur_clone,
            channel: ch_clone,
            repo: repo_clone,
            update_available: newer,
            latest_tag: Some(rel.tag_name.clone()),
            latest_name: rel.name.clone(),
            is_prerelease: rel.prerelease,
            published_at: rel.published_at.clone(),
            release_notes: rel.body.clone(),
            release_url: Some(rel.html_url.clone()),
            asset_name: asset.map(|a| a.name.clone()),
            asset_url: asset.map(|a| a.browser_download_url.clone()),
            asset_size_bytes: asset.map(|a| a.size).unwrap_or(0),
            status_message,
        }
    })
    .await
    .unwrap_or_else(|e| AppUpdateInfo {
        current_version: current_version.to_string(),
        channel: clean_channel,
        repo,
        update_available: false,
        latest_tag: None,
        latest_name: None,
        is_prerelease: false,
        published_at: None,
        release_notes: None,
        release_url: None,
        asset_name: None,
        asset_url: None,
        asset_size_bytes: 0,
        status_message: format!("Erreur interne de vérification : {e}"),
    })
}

pub async fn download_and_launch_installer(
    asset_url: String,
    asset_name: String,
    temp_dir: &Path,
    app: AppHandle,
    jobs: std::sync::Arc<JobManager>,
) -> AppResult<String> {
    if !(asset_url.starts_with("https://github.com/")
        || asset_url.starts_with("https://objects.githubusercontent.com/"))
    {
        return Err(AppError::Validation(
            "URL de téléchargement refusée (seules les releases GitHub HTTPS officielles sont autorisées)."
                .into(),
        ));
    }
    let clean_name: String = asset_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect();
    if clean_name.is_empty() || clean_name.contains("..") {
        return Err(AppError::Validation(
            "nom de fichier d'installateur invalide".into(),
        ));
    }

    let updates_dir = temp_dir.join("updates");
    std::fs::create_dir_all(&updates_dir)?;
    let dest: PathBuf = updates_dir.join(&clean_name);

    let (job, token): (_, CancelToken) =
        jobs.register_job("app.update", &format!("Mise à jour : {clean_name}"));
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 10,
            message: format!("Téléchargement depuis GitHub : {clean_name}..."),
            output_path: None,
            error_message: None,
        },
    );

    let dest_clone = dest.clone();
    let url_clone = asset_url.clone();
    let dl_res = tokio::task::spawn_blocking(move || -> AppResult<()> {
        if token.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let mut cmd = Command::new("curl");
        apply_no_window(&mut cmd);
        cmd.args([
            "-fsSL",
            "-L",
            "-H",
            "User-Agent: RustPDF-Studio-Updater",
            "--max-time",
            "300",
            "-o",
        ])
        .arg(&dest_clone)
        .arg(&url_clone);

        let out = cmd
            .output()
            .map_err(|e| AppError::Processing(format!("téléchargement échoué : {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(AppError::Processing(format!(
                "Téléchargement GitHub échoué : {err}"
            )));
        }
        let len = std::fs::metadata(&dest_clone)?.len();
        if len < 50_000 {
            return Err(AppError::Processing(
                "Fichier téléchargé incomplet ou corrompu".into(),
            ));
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Processing(e.to_string()))?;

    if let Err(err) = dl_res {
        jobs.update_progress(
            Some(&app),
            &job.id,
            JobUpdate {
                status: JobStatus::Failed,
                progress: 0,
                message: "Téléchargement échoué".into(),
                output_path: None,
                error_message: Some(err.to_string()),
            },
        );
        return Err(err);
    }

    let clean_dest = clean_display_path(&dest);

    #[cfg(target_os = "windows")]
    {
        let mut launch = Command::new(&dest);
        let _ = launch.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dest).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(&updates_dir).spawn();
    }

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Completed,
            progress: 100,
            message: format!("Installateur prêt : {clean_name}"),
            output_path: Some(clean_dest.clone()),
            error_message: None,
        },
    );

    Ok(clean_dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_and_repo_validation_work() {
        assert_eq!(
            validate_repo_slug("https://github.com/MohamedDaboub/rustpdf-studio.git").unwrap(),
            "MohamedDaboub/rustpdf-studio"
        );
        assert!(validate_repo_slug("bad/repo/extra").is_err());
        assert!(is_newer_tag("0.7.2", "v0.7.3", "stable"));
        assert!(!is_newer_tag("0.7.2", "v0.7.2", "stable"));
        assert!(is_newer_tag("0.7.2", "nightly-20261201", "nightly"));
        assert!(!is_newer_tag("0.7.2", "nightly-20261201", "stable"));
    }
}

use crate::errors::{AppError, AppResult};
use crate::jobs::{CancelToken, JobManager, JobStatus, JobUpdate};
use crate::storage::clean_display_path;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tauri::AppHandle;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const APP_DISPLAY_VERSION: &str = "0.9.2";
pub const UPDATE_HELPER_FLAG: &str = "--finish-update";

use serde::{Deserialize, Serialize};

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
pub struct AppInstallInfo {
    pub install_kind: String, // "msi" | "nsis" | "portable"
    pub installed_version: Option<String>,
    pub product_code: Option<String>,
    pub install_location: Option<String>,
    pub can_uninstall: bool,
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
    pub is_hotfix: bool,
    pub published_at: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size_bytes: u64,
    pub asset_sha256: Option<String>,
    pub alt_asset_name: Option<String>,
    pub alt_asset_url: Option<String>,
    pub alt_asset_size_bytes: u64,
    pub alt_asset_sha256: Option<String>,
    pub install_info: AppInstallInfo,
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
            "format de dÃ©pÃ´t GitHub invalide (attendu : proprietaire/depot)".into(),
        ));
    }
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if !valid_part(parts[0]) || !valid_part(parts[1]) {
        return Err(AppError::Validation("nom de dÃ©pÃ´t GitHub invalide".into()));
    }
    Ok(format!("{}/{}", parts[0], parts[1]))
}

fn parse_semver(tag: &str) -> Option<(u64, u64, u64, u64)> {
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
        nums.get(3).copied().unwrap_or(0),
    ))
}

fn is_newer_tag(current_ver: &str, candidate_tag: &str, channel: &str) -> bool {
    let lower_tag = candidate_tag.to_ascii_lowercase();
    if channel != "nightly" && lower_tag.contains("nightly") {
        return false;
    }
    let cur = parse_semver(current_ver).unwrap_or((0, 8, 1, 0));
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

fn pick_installer_assets<'a>(
    assets: &'a [GhAsset],
    preferred_kind: &str,
) -> (Option<&'a GhAsset>, Option<&'a GhAsset>) {
    #[cfg(target_os = "windows")]
    {
        let msi = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"));
        let portable_zip = assets.iter().find(|a| {
            let l = a.name.to_ascii_lowercase();
            l.ends_with(".zip") && (l.contains("portable") || l.contains("windows"))
        });
        if preferred_kind == "msi" {
            return (
                msi.or(portable_zip),
                if msi.is_some() { portable_zip } else { None },
            );
        }
        // For Portable & existing non-MSI installs, prefer atomic portable ZIP binary swap
        // (zero wizard, zero uninstall dialog, < 0.5s instant swap).
        (
            portable_zip.or(msi),
            if portable_zip.is_some() { msi } else { None },
        )
    }
    #[cfg(target_os = "macos")]
    {
        let _ = preferred_kind;
        let dmg = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".dmg"));
        (dmg, None)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = preferred_kind;
        let appimg = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"));
        let deb = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".deb"));
        (appimg.or(deb), if appimg.is_some() { deb } else { None })
    }
}

fn fetch_sha256_map(assets: &[GhAsset]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(sums_asset) = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
    else {
        return map;
    };
    let mut cmd = Command::new("curl");
    apply_no_window(&mut cmd);
    cmd.args([
        "-fsSL",
        "-L",
        "-H",
        "User-Agent: RustPDF-Studio-Updater",
        "--max-time",
        "8",
        &sums_asset.browser_download_url,
    ]);
    let Ok(out) = cmd.output() else {
        return map;
    };
    if !out.status.success() {
        return map;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file_raw) = parts.next() else {
            continue;
        };
        let fname = file_raw.trim_start_matches('*');
        if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            map.insert(fname.to_string(), hash.to_ascii_lowercase());
        }
    }
    map
}

fn compute_file_sha256(path: &Path) -> AppResult<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegUninstallEntry {
    key_name: Option<String>,
    display_version: Option<String>,
    uninstall_string: Option<String>,
    install_location: Option<String>,
    windows_installer: Option<u32>,
}

fn is_valid_msi_guid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 38 || bytes[0] != b'{' || bytes[37] != b'}' {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        if idx == 0 || idx == 37 {
            continue;
        }
        if matches!(idx, 9 | 14 | 19 | 24) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn extract_guid_from_str(s: &str) -> Option<String> {
    let start = s.find('{')?;
    let end = s[start..].find('}')? + start;
    let cand = &s[start..=end];
    is_valid_msi_guid(cand).then(|| cand.to_string())
}

#[cfg(target_os = "windows")]
pub fn detect_app_installation() -> AppInstallInfo {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$roots = @(
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
$hit = Get-ItemProperty $roots | Where-Object { $_.DisplayName -like '*RustPDF Studio*' } | Select-Object -First 1
if ($hit) {
  [pscustomobject]@{
    keyName = $hit.PSChildName
    displayVersion = $hit.DisplayVersion
    uninstallString = if ($hit.QuietUninstallString) { $hit.QuietUninstallString } else { $hit.UninstallString }
    installLocation = $hit.InstallLocation
    windowsInstaller = [uint32]$hit.WindowsInstaller
  } | ConvertTo-Json -Compress
}
"#;
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            if let Ok(entry) = serde_json::from_slice::<RegUninstallEntry>(&out.stdout) {
                let uninst = entry.uninstall_string.unwrap_or_default();
                let guid = entry
                    .key_name
                    .as_deref()
                    .and_then(extract_guid_from_str)
                    .or_else(|| extract_guid_from_str(&uninst));
                let is_msi = entry.windows_installer == Some(1)
                    || uninst.to_ascii_lowercase().contains("msiexec")
                    || guid.is_some();
                let install_kind = if is_msi {
                    "msi".to_string()
                } else if !uninst.trim().is_empty() {
                    "nsis".to_string()
                } else {
                    "portable".to_string()
                };
                let can_uninstall = (is_msi && guid.is_some()) || !uninst.trim().is_empty();
                return AppInstallInfo {
                    install_kind,
                    installed_version: entry.display_version,
                    product_code: guid,
                    install_location: entry.install_location.filter(|s| !s.trim().is_empty()),
                    can_uninstall,
                };
            }
        }
    }

    // Fallback: inspect current executable folder for NSIS uninstaller
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let uninst = dir.join("uninstall.exe");
            if uninst.is_file() {
                return AppInstallInfo {
                    install_kind: "nsis".into(),
                    installed_version: Some(env!("CARGO_PKG_VERSION").to_string()),
                    product_code: None,
                    install_location: Some(clean_display_path(dir)),
                    can_uninstall: true,
                };
            }
        }
    }

    AppInstallInfo {
        install_kind: "portable".into(),
        installed_version: Some(env!("CARGO_PKG_VERSION").to_string()),
        product_code: None,
        install_location: std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(clean_display_path)),
        can_uninstall: false,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn detect_app_installation() -> AppInstallInfo {
    AppInstallInfo {
        install_kind: "portable".into(),
        installed_version: Some(env!("CARGO_PKG_VERSION").to_string()),
        product_code: None,
        install_location: std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(clean_display_path)),
        can_uninstall: false,
    }
}

#[cfg(target_os = "windows")]
pub fn launch_app_uninstall() -> AppResult<String> {
    let info = detect_app_installation();
    if info.install_kind == "msi" {
        if let Some(guid) = info.product_code.filter(|g| is_valid_msi_guid(g)) {
            Command::new("msiexec.exe")
                .args(["/x", &guid])
                .spawn()
                .map_err(|e| AppError::Processing(format!("msiexec Ã©chouÃ© : {e}")))?;
            return Ok(format!(
                "Assistant de dÃ©sinstallation Windows Installer (.msi) lancÃ© pour {guid}."
            ));
        }
    }

    if let Some(loc) = info.install_location {
        let candidate = PathBuf::from(&loc).join("uninstall.exe");
        if candidate.is_file() {
            Command::new(&candidate)
                .spawn()
                .map_err(|e| AppError::Processing(format!("dÃ©sinstalleur NSIS Ã©chouÃ© : {e}")))?;
            return Ok("Assistant de dÃ©sinstallation NSIS lancÃ©.".into());
        }
    }

    Err(AppError::Validation(
        "Aucune installation MSI ou NSIS dÃ©tectÃ©e dans le registre Windows (mode portable/dÃ©veloppement)."
            .into(),
    ))
}

#[cfg(not(target_os = "windows"))]
pub fn launch_app_uninstall() -> AppResult<String> {
    Err(AppError::Validation(
        "DÃ©sinstallation systÃ¨me guidÃ©e prise en charge uniquement sous Windows (.msi / .exe)."
            .into(),
    ))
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

    let install_info = detect_app_installation();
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
                is_hotfix: false,
                published_at: None,
                release_notes: None,
                release_url: None,
                asset_name: None,
                asset_url: None,
                asset_size_bytes: 0,
                asset_sha256: None,
                alt_asset_name: None,
                alt_asset_url: None,
                alt_asset_size_bytes: 0,
                alt_asset_sha256: None,
                install_info,
                status_message: e.to_string(),
            };
        }
    };

    let api_url = format!("https://api.github.com/repos/{repo}/releases?per_page=15");
    let repo_clone = repo.clone();
    let cur_clone = current_version.to_string();
    let ch_clone = clean_channel.clone();
    let inst_clone = install_info.clone();

    tokio::task::spawn_blocking(move || {
        let make_err = |msg: String| AppUpdateInfo {
            current_version: cur_clone.clone(),
            channel: ch_clone.clone(),
            repo: repo_clone.clone(),
            update_available: false,
            latest_tag: None,
            latest_name: None,
            is_prerelease: false,
            is_hotfix: false,
            published_at: None,
            release_notes: None,
            release_url: None,
            asset_name: None,
            asset_url: None,
            asset_size_bytes: 0,
            asset_sha256: None,
            alt_asset_name: None,
            alt_asset_url: None,
            alt_asset_size_bytes: 0,
            alt_asset_sha256: None,
            install_info: inst_clone.clone(),
            status_message: msg,
        };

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
                return make_err(format!("VÃ©rification impossible ({e}) â€” mode hors-ligne."));
            }
        };

        if !out.status.success() {
            let err_txt = String::from_utf8_lossy(&out.stderr);
            let msg = if err_txt.contains("404") {
                format!("DÃ©pÃ´t GitHub '{repo_clone}' introuvable ou aucune release publiÃ©e.")
            } else {
                "Aucune rÃ©ponse GitHub Releases (vÃ©rifiez votre connexion Internet).".to_string()
            };
            return make_err(msg);
        }

        let releases: Vec<GhRelease> = match serde_json::from_slice(&out.stdout) {
            Ok(list) => list,
            Err(e) => {
                return make_err(format!("RÃ©ponse GitHub illisible : {e}"));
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
            return make_err(format!("Aucune release publiÃ©e pour le canal {ch_clone}."));
        };

        let newer = is_newer_tag(&cur_clone, &rel.tag_name, &ch_clone);
        let is_hotfix = parse_semver(&rel.tag_name)
            .map(|(_, _, _, patch4)| patch4 > 0)
            .unwrap_or(false)
            || rel.tag_name.to_ascii_lowercase().contains("hotfix");
        let (asset, alt_asset) = pick_installer_assets(&rel.assets, &inst_clone.install_kind);
        let sha_map = fetch_sha256_map(&rel.assets);
        let asset_sha256 = asset.and_then(|a| sha_map.get(&a.name).cloned());
        let alt_asset_sha256 = alt_asset.and_then(|a| sha_map.get(&a.name).cloned());
        let status_message = if newer {
            if is_hotfix {
                format!("Correctif rapide {} disponible !", rel.tag_name)
            } else {
                format!("Nouvelle version {} disponible !", rel.tag_name)
            }
        } else {
            format!(
                "Ã€ jour â€” v{} (derniÃ¨re release : {}).",
                cur_clone, rel.tag_name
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
            is_hotfix,
            published_at: rel.published_at.clone(),
            release_notes: rel.body.clone(),
            release_url: Some(rel.html_url.clone()),
            asset_name: asset.map(|a| a.name.clone()),
            asset_url: asset.map(|a| a.browser_download_url.clone()),
            asset_size_bytes: asset.map(|a| a.size).unwrap_or(0),
            asset_sha256,
            alt_asset_name: alt_asset.map(|a| a.name.clone()),
            alt_asset_url: alt_asset.map(|a| a.browser_download_url.clone()),
            alt_asset_size_bytes: alt_asset.map(|a| a.size).unwrap_or(0),
            alt_asset_sha256,
            install_info: inst_clone,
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
        is_hotfix: false,
        published_at: None,
        release_notes: None,
        release_url: None,
        asset_name: None,
        asset_url: None,
        asset_size_bytes: 0,
        asset_sha256: None,
        alt_asset_name: None,
        alt_asset_url: None,
        alt_asset_size_bytes: 0,
        alt_asset_sha256: None,
        install_info,
        status_message: format!("Erreur interne de vÃ©rification : {e}"),
    })
}

pub async fn download_and_launch_installer(
    asset_url: String,
    asset_name: String,
    expected_sha256: Option<String>,
    temp_dir: &Path,
    app: AppHandle,
    jobs: std::sync::Arc<JobManager>,
) -> AppResult<String> {
    if !(asset_url.starts_with("https://github.com/")
        || asset_url.starts_with("https://objects.githubusercontent.com/"))
    {
        return Err(AppError::Validation(
            "URL de tÃ©lÃ©chargement refusÃ©e (seules les releases GitHub HTTPS officielles sont autorisÃ©es)."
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
        jobs.register_job("app.update", &format!("Mise Ã  jour : {clean_name}"));
    let _permit = jobs.acquire_slot().await;

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Running,
            progress: 10,
            message: format!("TÃ©lÃ©chargement depuis GitHub : {clean_name}..."),
            output_path: None,
            error_message: None,
        },
    );

    let dest_clone = dest.clone();
    let url_clone = asset_url.clone();
    let expected_sha = expected_sha256
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| s.len() == 64);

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
            .map_err(|e| AppError::Processing(format!("tÃ©lÃ©chargement Ã©chouÃ© : {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(AppError::Processing(format!(
                "TÃ©lÃ©chargement GitHub Ã©chouÃ© : {err}"
            )));
        }
        let len = std::fs::metadata(&dest_clone)?.len();
        if len < 50_000 {
            return Err(AppError::Processing(
                "Fichier tÃ©lÃ©chargÃ© incomplet ou corrompu".into(),
            ));
        }
        if let Some(exp) = expected_sha {
            let got = compute_file_sha256(&dest_clone)?;
            if got != exp {
                let _ = std::fs::remove_file(&dest_clone);
                return Err(AppError::Processing(format!(
                    "VÃ©rification SHA-256 Ã©chouÃ©e pour {dest_clone:?} (attendu {exp}, reÃ§u {got})."
                )));
            }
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
                message: "TÃ©lÃ©chargement Ã©chouÃ©".into(),
                output_path: None,
                error_message: Some(err.to_string()),
            },
        );
        return Err(err);
    }

    let clean_dest = clean_display_path(&dest);

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Completed,
            progress: 96,
            message: format!("Application de la mise Ã  jour & redÃ©marrage : {clean_name}"),
            output_path: Some(clean_dest.clone()),
            error_message: None,
        },
    );

    #[cfg(target_os = "windows")]
    {
        let current_pid = std::process::id();
        let current_exe = std::env::current_exe()
            .map_err(|e| AppError::Processing(format!("exÃ©cutable courant introuvable : {e}")))?;
        let current_exe_str = clean_display_path(&current_exe);

        let helper_dir = temp_dir.join("update-helper");
        let _ = std::fs::remove_dir_all(&helper_dir);
        std::fs::create_dir_all(&helper_dir)?;
        let helper_exe = helper_dir.join(
            current_exe
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("rustpdf-studio.exe")),
        );
        std::fs::copy(&current_exe, &helper_exe).map_err(|e| {
            AppError::Processing(format!(
                "impossible de copier l'assistant de mise Ã  jour : {e}"
            ))
        })?;

        let lower = clean_name.to_ascii_lowercase();
        let step_kind = if lower.ends_with(".msi") {
            "msi"
        } else if lower.ends_with(".zip") {
            "portable-zip"
        } else {
            "exe"
        };

        let mut cmd = Command::new(&helper_exe);
        // Use CREATE_NO_WINDOW only (not DETACHED_PROCESS so desktop session & UAC/GUI child spawning work cleanly),
        // close stdio pipes, and run with CWD inside helper_dir so target_exe's folder is never held locked.
        cmd.creation_flags(CREATE_NO_WINDOW)
            .current_dir(&helper_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .args([
                UPDATE_HELPER_FLAG,
                &current_pid.to_string(),
                &current_exe_str,
                step_kind,
                &clean_dest,
            ]);
        cmd.spawn().map_err(|e| {
            AppError::Processing(format!("lancement assistant mise Ã  jour Ã©chouÃ© : {e}"))
        })?;

        let app_exit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            app_exit.exit(0);
        });
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dest).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(&updates_dir).spawn();
    }

    Ok(clean_dest)
}

#[cfg(windows)]
fn append_helper_log(log_path: &Path, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(windows)]
fn is_registered_per_user_msi() -> bool {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$hit = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' |
  Where-Object { $_.DisplayName -like '*RustPDF Studio*' -and $_.WindowsInstaller -eq 1 } |
  Select-Object -First 1
if ($hit) { 'PERUSER' }
"#;
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
    cmd.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("PERUSER"))
        .unwrap_or(false)
}

#[cfg(windows)]
fn detect_msi_scope_args(target_exe: &Path) -> Vec<&'static str> {
    let exe_str = target_exe.to_string_lossy().to_ascii_lowercase();
    if !exe_str.contains("\\program files") && is_registered_per_user_msi() {
        vec!["ALLUSERS=2", "MSIINSTALLPERUSER=1"]
    } else {
        vec!["ALLUSERS=1"]
    }
}

#[cfg(windows)]
fn wait_for_process_exit_and_unlock(
    pid: u32,
    target_exe: &Path,
    is_binary_swap: bool,
    log_path: &Path,
) {
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &format!("Wait-Process -Id {pid} -Timeout 45 -ErrorAction SilentlyContinue"),
    ]);
    let _ = cmd.output();
    append_helper_log(log_path, &format!("old PID {pid} wait completed"));

    if is_binary_swap {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if !target_exe.exists()
                || std::fs::OpenOptions::new()
                    .write(true)
                    .open(target_exe)
                    .is_ok()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        std::thread::sleep(Duration::from_millis(250));
    } else {
        std::thread::sleep(Duration::from_millis(400));
    }
}

#[cfg(windows)]
fn apply_portable_zip_swap(zip_path: &Path, target_exe: &Path, log_path: &Path) -> AppResult<()> {
    let target_dir = target_exe
        .parent()
        .ok_or_else(|| AppError::Processing("dossier cible introuvable".into()))?;
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AppError::Processing(format!("archive mise Ã  jour invalide : {e}")))?;

    let mut found_idx = None;
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        if entry.is_file() {
            let name = entry.name().unwrap_or_default().to_ascii_lowercase();
            if name.ends_with("rustpdf-studio.exe") || name.ends_with(".exe") {
                found_idx = Some(idx);
                break;
            }
        }
    }

    let idx = found_idx.ok_or_else(|| {
        AppError::Processing("exÃ©cutable introuvable dans l'archive de mise Ã  jour".into())
    })?;

    // Extract to temp dir next to zip first so non-writable Program Files targets can fall back to UAC elevation.
    let temp_extract = zip_path
        .parent()
        .unwrap_or(target_dir)
        .join("hotfix-staged-rustpdf.exe");
    let _ = std::fs::remove_file(&temp_extract);
    {
        let mut entry = archive
            .by_index(idx)
            .map_err(|e| AppError::Processing(e.to_string()))?;
        let mut out = std::fs::File::create(&temp_extract)?;
        std::io::copy(&mut entry, &mut out)?;
        out.sync_all()?;
    }

    let staged_new = target_dir.join(".rustpdf-studio.new.exe");
    let backup_old = target_dir.join(".rustpdf-studio.old.exe");
    let _ = std::fs::remove_file(&staged_new);
    let _ = std::fs::remove_file(&backup_old);

    if std::fs::copy(&temp_extract, &staged_new).is_ok() {
        let mut swapped = false;
        let mut last_err = None;
        for _attempt in 0..12 {
            if target_exe.exists() {
                if let Err(e) = std::fs::rename(target_exe, &backup_old) {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
            }
            match std::fs::rename(&staged_new, target_exe) {
                Ok(()) => {
                    swapped = true;
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    if backup_old.exists() && !target_exe.exists() {
                        let _ = std::fs::rename(&backup_old, target_exe);
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
        let _ = std::fs::remove_file(&temp_extract);
        let _ = std::fs::remove_file(&backup_old);
        if swapped {
            append_helper_log(
                log_path,
                &format!("portable swap succeeded -> {}", target_exe.display()),
            );
            return Ok(());
        }
        append_helper_log(
            log_path,
            &format!(
                "direct swap fell back after {:?}, trying elevation",
                last_err
            ),
        );
    } else {
        // Re-extract fresh copy into temp_extract if needed and elevate swap (Program Files / Admin install)
        let _ = std::fs::remove_file(&staged_new);
    }

    let src_s = clean_display_path(&temp_extract).replace('\'', "''");
    let dst_s = clean_display_path(target_exe).replace('\'', "''");
    let ps = format!(
        "Start-Process -FilePath 'powershell.exe' -Verb RunAs -Wait -ArgumentList @('-NoProfile','-NonInteractive','-Command','Copy-Item -LiteralPath ''{src_s}'' -Destination ''{dst_s}'' -Force')"
    );
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &ps]);
    let status = cmd
        .status()
        .map_err(|e| AppError::Processing(e.to_string()))?;
    let _ = std::fs::remove_file(&temp_extract);
    if !status.success() {
        let msg = "remplacement binaire (Ã©lÃ©vation) annulÃ© ou Ã©chouÃ©".to_string();
        append_helper_log(log_path, &msg);
        return Err(AppError::Processing(msg));
    }
    append_helper_log(
        log_path,
        &format!("elevated hotfix swap succeeded -> {}", target_exe.display()),
    );
    Ok(())
}

#[cfg(windows)]
fn run_msi_with_shell_elevation(
    payload: &Path,
    log_file: &Path,
    is_per_user: bool,
    helper_log: &Path,
) -> bool {
    let payload_s = clean_display_path(payload).replace('\'', "''");
    let msi_log_s = clean_display_path(log_file).replace('\'', "''");
    let ui_flag = if is_per_user { "/qn" } else { "/passive" };
    let scope_part = if is_per_user {
        "'ALLUSERS=2', 'MSIINSTALLPERUSER=1'"
    } else {
        "'ALLUSERS=1'"
    };
    let verb = if is_per_user { "" } else { " -Verb RunAs" };
    let script = format!(
        "$p = Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', '{payload_s}', '{ui_flag}', '/norestart', '/l*v', '{msi_log_s}', {scope_part}){verb} -Wait -PassThru; \
         if ($p) {{ exit $p.ExitCode }} else {{ exit 1 }}"
    );

    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    match cmd.status() {
        Ok(st) => {
            append_helper_log(
                helper_log,
                &format!("msiexec finished with status {:?}", st.code()),
            );
            matches!(st.code(), Some(0 | 3010 | 1641))
        }
        Err(e) => {
            append_helper_log(helper_log, &format!("powershell msiexec failed: {e}"));
            false
        }
    }
}

#[cfg(windows)]
fn find_installed_msi_exe(fallback: &Path) -> PathBuf {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$roots = @(
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
$hit = Get-ItemProperty $roots | Where-Object { $_.DisplayName -like '*RustPDF Studio*' -and $_.InstallLocation } | Select-Object -First 1
if ($hit) { $hit.InstallLocation }
"#;
    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps]);
    if let Ok(out) = cmd.output() {
        let raw = String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_matches('"')
            .to_string();
        if !raw.is_empty() {
            let p = PathBuf::from(raw).join("rustpdf-studio.exe");
            if p.is_file() {
                return p;
            }
        }
    }
    let mut candidates = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        candidates.push(PathBuf::from(pf).join("RustPDF Studio\\rustpdf-studio.exe"));
    }
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(&la).join("Programs\\RustPDF Studio\\rustpdf-studio.exe"));
        candidates.push(PathBuf::from(la).join("RustPDF Studio\\rustpdf-studio.exe"));
    }
    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return found;
    }
    fallback.to_path_buf()
}

#[cfg(windows)]
fn relaunch_gui_app(exe: &Path, log_path: &Path) {
    if !exe.is_file() {
        append_helper_log(
            log_path,
            &format!("relaunch skipped: exe missing at {}", exe.display()),
        );
        return;
    }
    // Allow single-instance named mutex / WebView2 handles from old process to release completely.
    std::thread::sleep(Duration::from_millis(450));

    let mut direct = Command::new(exe);
    if let Some(parent) = exe.parent() {
        direct.current_dir(parent);
    }
    direct
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    match direct.spawn() {
        Ok(child) => {
            append_helper_log(
                log_path,
                &format!("relaunched {} (pid {})", exe.display(), child.id()),
            );
        }
        Err(e) => {
            append_helper_log(
                log_path,
                &format!("direct relaunch failed ({e}), trying explorer.exe fallback"),
            );
            let _ = Command::new("explorer.exe")
                .arg(exe)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        }
    }
}

/// Invoked at process startup before initializing UI/single-instance when started as `--finish-update`.
/// Mirrors craft-launcher's detached helper flow: waits for old PID, swaps binary or runs elevated MSI, then relaunches cleanly.
pub fn try_run_update_helper(args: &[OsString]) -> Option<i32> {
    if args.first().and_then(|s| s.to_str()) != Some(UPDATE_HELPER_FLAG) {
        return None;
    }

    #[cfg(windows)]
    {
        if args.len() < 5 {
            return Some(1);
        }
        let Ok(pid) = args[1].to_string_lossy().parse::<u32>() else {
            return Some(1);
        };
        let target_exe = PathBuf::from(&args[2]);
        let step_kind = args[3].to_string_lossy();
        let payload = PathBuf::from(&args[4]);

        let log_dir = payload
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let log_path = log_dir.join("update-helper.log");
        let _ = std::fs::remove_file(&log_path);
        append_helper_log(
            &log_path,
            &format!(
                "helper start: pid={pid}, target={}, kind={step_kind}, payload={}",
                target_exe.display(),
                payload.display()
            ),
        );

        let is_swap = step_kind == "portable-zip" || step_kind == "exe";
        wait_for_process_exit_and_unlock(pid, &target_exe, is_swap, &log_path);

        let mut relaunch_exe = target_exe.clone();
        if step_kind == "portable-zip" {
            if apply_portable_zip_swap(&payload, &target_exe, &log_path).is_ok() {
                let _ = std::fs::remove_file(&payload);
            }
        } else if step_kind == "msi" {
            let scope_args = detect_msi_scope_args(&target_exe);
            let is_per_user = scope_args.contains(&"MSIINSTALLPERUSER=1");
            let msi_log = log_dir.join("msi-install.log");
            let ok = run_msi_with_shell_elevation(&payload, &msi_log, is_per_user, &log_path);
            let _ = std::fs::remove_file(&payload);
            if ok {
                relaunch_exe = find_installed_msi_exe(&target_exe);
            }
        } else if step_kind == "exe" && payload.is_file() {
            let st = Command::new(&payload).args(["/S"]).status();
            append_helper_log(&log_path, &format!("exe installer status: {:?}", st));
            let _ = std::fs::remove_file(&payload);
        }

        relaunch_gui_app(&relaunch_exe, &log_path);
        Some(0)
    }

    #[cfg(not(windows))]
    {
        let _ = args;
        Some(0)
    }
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
        assert!(is_newer_tag("0.8.1", "v0.8.1.1", "stable"));
        assert!(is_newer_tag("0.8.1", "v0.8.2", "stable"));
        assert!(!is_newer_tag("0.8.2", "v0.8.2", "stable"));
        assert!(is_newer_tag("0.8.2", "v0.8.2.1", "stable"));
    }

    #[cfg(windows)]
    #[test]
    fn portable_zip_swap_replaces_exe_atomically() {
        let base = std::env::temp_dir().join("rustpdf_updater_swap_test");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let target_exe = base.join("rustpdf-studio.exe");
        std::fs::write(&target_exe, b"OLD_BINARY").unwrap();

        let zip_path = base.join("update.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file(
                "rustpdf-studio.exe",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zw.write_all(b"NEW_BINARY_V090").unwrap();
            zw.finish().unwrap();
        }

        let log_path = base.join("update-helper.log");
        apply_portable_zip_swap(&zip_path, &target_exe, &log_path).unwrap();
        assert_eq!(std::fs::read(&target_exe).unwrap(), b"NEW_BINARY_V090");
        let _ = std::fs::remove_dir_all(&base);
    }
}


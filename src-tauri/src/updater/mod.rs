use crate::errors::{AppError, AppResult};
use crate::jobs::{CancelToken, JobManager, JobStatus, JobUpdate};
use crate::storage::clean_display_path;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub const APP_DISPLAY_VERSION: &str = "0.8.1.1";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x00000008;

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
    pub published_at: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size_bytes: u64,
    pub alt_asset_name: Option<String>,
    pub alt_asset_url: Option<String>,
    pub alt_asset_size_bytes: u64,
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
        let exe = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            });
        if preferred_kind == "msi" {
            return (msi.or(exe), if msi.is_some() { exe } else { None });
        }
        (exe.or(msi), if exe.is_some() { msi } else { None })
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
                .map_err(|e| AppError::Processing(format!("msiexec échoué : {e}")))?;
            return Ok(format!(
                "Assistant de désinstallation Windows Installer (.msi) lancé pour {guid}."
            ));
        }
    }

    if let Some(loc) = info.install_location {
        let candidate = PathBuf::from(&loc).join("uninstall.exe");
        if candidate.is_file() {
            Command::new(&candidate)
                .spawn()
                .map_err(|e| AppError::Processing(format!("désinstalleur NSIS échoué : {e}")))?;
            return Ok("Assistant de désinstallation NSIS lancé.".into());
        }
    }

    Err(AppError::Validation(
        "Aucune installation MSI ou NSIS détectée dans le registre Windows (mode portable/développement)."
            .into(),
    ))
}

#[cfg(not(target_os = "windows"))]
pub fn launch_app_uninstall() -> AppResult<String> {
    Err(AppError::Validation(
        "Désinstallation système guidée prise en charge uniquement sous Windows (.msi / .exe)."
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
                published_at: None,
                release_notes: None,
                release_url: None,
                asset_name: None,
                asset_url: None,
                asset_size_bytes: 0,
                alt_asset_name: None,
                alt_asset_url: None,
                alt_asset_size_bytes: 0,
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
            published_at: None,
            release_notes: None,
            release_url: None,
            asset_name: None,
            asset_url: None,
            asset_size_bytes: 0,
            alt_asset_name: None,
            alt_asset_url: None,
            alt_asset_size_bytes: 0,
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
                return make_err(format!("Vérification impossible ({e}) — mode hors-ligne."));
            }
        };

        if !out.status.success() {
            let err_txt = String::from_utf8_lossy(&out.stderr);
            let msg = if err_txt.contains("404") {
                format!("Dépôt GitHub '{repo_clone}' introuvable ou aucune release publiée.")
            } else {
                "Aucune réponse GitHub Releases (vérifiez votre connexion Internet).".to_string()
            };
            return make_err(msg);
        }

        let releases: Vec<GhRelease> = match serde_json::from_slice(&out.stdout) {
            Ok(list) => list,
            Err(e) => {
                return make_err(format!("Réponse GitHub illisible : {e}"));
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
            return make_err(format!("Aucune release publiée pour le canal {ch_clone}."));
        };

        let newer = is_newer_tag(&cur_clone, &rel.tag_name, &ch_clone);
        let (asset, alt_asset) = pick_installer_assets(&rel.assets, &inst_clone.install_kind);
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
            alt_asset_name: alt_asset.map(|a| a.name.clone()),
            alt_asset_url: alt_asset.map(|a| a.browser_download_url.clone()),
            alt_asset_size_bytes: alt_asset.map(|a| a.size).unwrap_or(0),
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
        published_at: None,
        release_notes: None,
        release_url: None,
        asset_name: None,
        asset_url: None,
        asset_size_bytes: 0,
        alt_asset_name: None,
        alt_asset_url: None,
        alt_asset_size_bytes: 0,
        install_info,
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

    jobs.update_progress(
        Some(&app),
        &job.id,
        JobUpdate {
            status: JobStatus::Completed,
            progress: 96,
            message: format!("Installation et redémarrage automatique : {clean_name}"),
            output_path: Some(clean_dest.clone()),
            error_message: None,
        },
    );

    #[cfg(target_os = "windows")]
    {
        let current_pid = std::process::id();
        let current_exe_str = std::env::current_exe()
            .ok()
            .map(|p| clean_display_path(&p))
            .unwrap_or_default();
        let escaped_installer = clean_dest.replace('\'', "''");
        let escaped_exe = current_exe_str.replace('\'', "''");
        let is_msi = clean_name.to_ascii_lowercase().ends_with(".msi");

        let install_step = if is_msi {
            format!(
                "Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', '{escaped_installer}', '/passive', '/norestart') -Wait"
            )
        } else {
            format!("Start-Process -FilePath '{escaped_installer}' -ArgumentList '/S' -Wait")
        };

        let relaunch_script = format!(
            "$pidToWait = {current_pid}; \
             Wait-Process -Id $pidToWait -Timeout 20 -ErrorAction SilentlyContinue; \
             Start-Sleep -Milliseconds 500; \
             {install_step}; \
             $candidates = @('{escaped_exe}', \
               (Join-Path $env:ProgramFiles 'RustPDF Studio\\rustpdf-studio.exe'), \
               (Join-Path $env:LOCALAPPDATA 'Programs\\RustPDF Studio\\rustpdf-studio.exe'), \
               (Join-Path $env:LOCALAPPDATA 'RustPDF Studio\\rustpdf-studio.exe')); \
             $target = $candidates | Where-Object {{ $_ -and (Test-Path $_) }} | Select-Object -First 1; \
             if ($target) {{ Start-Process -FilePath $target }}"
        );

        let mut helper = Command::new("powershell.exe");
        helper.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
        helper.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &relaunch_script,
        ]);
        helper
            .spawn()
            .map_err(|e| AppError::Processing(format!("lancement mise à jour échoué : {e}")))?;

        let app_exit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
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

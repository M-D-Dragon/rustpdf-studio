use crate::config::AppSettings;
use crate::modules::media::{probe_gpu_capabilities, GpuMediaCapabilities};
use crate::updater::{detect_app_installation, AppInstallInfo};
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use sysinfo::{DiskKind, Disks, Networks, System};

static STATIC_CIM: OnceLock<WinCimBundle> = OnceLock::new();
static LIVE_SYS: Mutex<Option<System>> = Mutex::new(None);
static LIVE_NETS: Mutex<Option<Networks>> = Mutex::new(None);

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
pub struct CpuDetails {
    pub brand: String,
    pub vendor: String,
    pub physical_cores: usize,
    pub logical_threads: usize,
    pub frequency_mhz: u64,
    pub max_clock_mhz: Option<u32>,
    pub l2_cache_kb: Option<u32>,
    pub l3_cache_mb: Option<f64>,
    pub usage_percent: f32,
    pub per_core_usage: Vec<f32>,
    pub arch: String,
    pub socket_or_caption: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuDeviceInfo {
    pub name: String,
    pub vendor: String,
    pub vram_gb: Option<f64>,
    pub vram_used_mb: Option<u32>,
    pub gpu_load_percent: Option<u32>,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub processor: Option<String>,
    pub resolution: Option<String>,
    pub refresh_rate_hz: Option<u32>,
    pub temperature_c: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub version: String,
    pub system_model: String,
    pub bios_version: String,
    pub bios_date: String,
    pub boot_mode: String,
    pub secure_boot: Option<bool>,
    pub tpm_present: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModuleInfo {
    pub slot: String,
    pub manufacturer: String,
    pub capacity_gb: f64,
    pub speed_mhz: Option<u32>,
    pub memory_type: String,
    pub form_factor: Option<String>,
    pub part_number: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceInfo {
    pub name: String,
    pub ip_addresses: Vec<String>,
    pub mac_address: String,
    pub rx_total_mb: f64,
    pub tx_total_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibilityCheck {
    pub id: String,
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibilityReport {
    pub compatible: bool,
    pub tier_label: String,
    pub webview2_version: Option<String>,
    pub pc_2016_verdict: String,
    pub checks: Vec<CompatibilityCheck>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageVolumeInfo {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub kind: String,
    pub total_gb: f64,
    pub available_gb: f64,
    pub used_gb: f64,
    pub used_percent: f64,
    pub low_space_warning: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHardwareInfo {
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub kernel_version: String,
    pub hostname: String,
    pub current_user: String,
    pub uptime_sec: u64,
    pub process_count: usize,
    pub power_source: String,
    pub battery_percent: Option<u32>,
    pub cpu: CpuDetails,
    pub total_ram_gb: f64,
    pub used_ram_gb: f64,
    pub available_ram_gb: f64,
    pub ram_used_percent: f64,
    pub total_swap_gb: f64,
    pub used_swap_gb: f64,
    pub swap_used_percent: f64,
    pub memory_modules: Vec<MemoryModuleInfo>,
    pub motherboard: MotherboardInfo,
    pub gpus: Vec<GpuDeviceInfo>,
    pub media_encoders: GpuMediaCapabilities,
    pub storage: Vec<StorageVolumeInfo>,
    pub networks: Vec<NetworkInterfaceInfo>,
    pub compatibility: CompatibilityReport,
    pub app_install: AppInstallInfo,
    pub app_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinBoardJson {
    manufacturer: Option<String>,
    product: Option<String>,
    version: Option<String>,
    system_model: Option<String>,
    bios_version: Option<String>,
    bios_date: Option<String>,
    cpu_socket: Option<String>,
    cpu_max_mhz: Option<u32>,
    l2_kb: Option<u32>,
    l3_kb: Option<u32>,
    os_build: Option<String>,
    boot_mode: Option<String>,
    secure_boot: Option<bool>,
    tpm_present: Option<bool>,
    webview2_version: Option<String>,
    battery_pct: Option<u32>,
    battery_charging: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinGpuJson {
    name: Option<String>,
    vendor: Option<String>,
    vram_bytes: Option<u64>,
    driver: Option<String>,
    driver_date: Option<String>,
    processor: Option<String>,
    resolution: Option<String>,
    refresh_hz: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinDimmJson {
    slot: Option<String>,
    manufacturer: Option<String>,
    capacity_bytes: Option<u64>,
    speed: Option<u32>,
    smbios_type: Option<u32>,
    form_factor: Option<u32>,
    part_number: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinCimBundle {
    board: Option<WinBoardJson>,
    #[serde(default)]
    gpus: Vec<WinGpuJson>,
    #[serde(default)]
    dimms: Vec<WinDimmJson>,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn smbios_mem_label(code: Option<u32>) -> String {
    match code {
        Some(24) => "DDR3".into(),
        Some(26) => "DDR4".into(),
        Some(34) => "DDR5".into(),
        Some(35) => "DDR5".into(),
        Some(29) => "LPDDR3".into(),
        Some(30) => "LPDDR4".into(),
        _ => "RAM".into(),
    }
}

fn form_factor_label(code: Option<u32>) -> Option<String> {
    match code {
        Some(8) => Some("DIMM (Fixe)".into()),
        Some(12) => Some("SO-DIMM (Portable)".into()),
        _ => None,
    }
}

#[cfg(windows)]
fn query_windows_cim_bundle() -> WinCimBundle {
    let ps_script = r#"
$ErrorActionPreference='SilentlyContinue'
$b = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$cs = Get-CimInstance Win32_ComputerSystem | Select-Object -First 1
$bios = Get-CimInstance Win32_BIOS | Select-Object -First 1
$proc = Get-CimInstance Win32_Processor | Select-Object -First 1
$os = Get-CimInstance Win32_OperatingSystem | Select-Object -First 1
$bat = Get-CimInstance Win32_Battery | Select-Object -First 1
$sb = $null; try { $sb = [bool](Confirm-SecureBootUEFI) } catch {}
$tpm = $null; try { $t = Get-Tpm; if ($t) { $tpm = [bool]$t.TpmPresent } } catch {}
$boot = if ($env:firmware_type) { $env:firmware_type } elseif ($sb -ne $null) { 'UEFI' } else { 'BIOS/UEFI' }
$wv2 = $null
foreach ($r in @('HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}','HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}','HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}')) {
  $pv = (Get-ItemProperty $r).pv
  if ($pv) { $wv2 = "$pv"; break }
}
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  $res = if ($_.CurrentHorizontalResolution -and $_.CurrentVerticalResolution) { "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" } else { $null }
  $dd = if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') } else { $null }
  [pscustomobject]@{
    name = $_.Name
    vendor = $_.AdapterCompatibility
    vramBytes = [uint64]$_.AdapterRAM
    driver = $_.DriverVersion
    driverDate = $dd
    processor = $_.VideoProcessor
    resolution = $res
    refreshHz = [uint32]$_.CurrentRefreshRate
  }
})
$dimms = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
  $spd = if ($_.ConfiguredClockSpeed) { $_.ConfiguredClockSpeed } else { $_.Speed }
  [pscustomobject]@{
    slot = $_.DeviceLocator
    manufacturer = $_.Manufacturer
    capacityBytes = [uint64]$_.Capacity
    speed = [uint32]$spd
    smbiosType = [uint32]$_.SMBIOSMemoryType
    formFactor = [uint32]$_.FormFactor
    partNumber = if ($_.PartNumber) { $_.PartNumber.Trim() } else { $null }
  }
})
$bver = if ($bios.SMBIOSBIOSVersion) { $bios.SMBIOSBIOSVersion } else { ($bios.Version -join ' ') }
$bundle = [pscustomobject]@{
  board = [pscustomobject]@{
    manufacturer = $b.Manufacturer
    product = $b.Product
    version = $b.Version
    systemModel = "$($cs.Manufacturer) $($cs.Model)".Trim()
    biosVersion = $bver
    biosDate = if ($bios.ReleaseDate) { $bios.ReleaseDate.ToString('yyyy-MM-dd') } else { '' }
    cpuSocket = $proc.SocketDesignation
    cpuMaxMhz = [uint32]$proc.MaxClockSpeed
    l2Kb = [uint32]$proc.L2CacheSize
    l3Kb = [uint32]$proc.L3CacheSize
    osBuild = if ($os) { "$($os.Version) (Build $($os.BuildNumber))" } else { $null }
    bootMode = $boot
    secureBoot = $sb
    tpmPresent = $tpm
    webview2Version = $wv2
    batteryPct = if ($bat) { [uint32]$bat.EstimatedChargeRemaining } else { $null }
    batteryCharging = if ($bat) { ($bat.BatteryStatus -in @(2,6,7,8,9)) } else { $null }
  }
  gpus = $gpus
  dimms = $dimms
}
$bundle | ConvertTo-Json -Depth 5 -Compress
"#;

    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps_script]);
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            if let Ok(parsed) = serde_json::from_slice::<WinCimBundle>(&out.stdout) {
                return parsed;
            }
        }
    }
    WinCimBundle::default()
}

#[cfg(not(windows))]
fn query_windows_cim_bundle() -> WinCimBundle {
    WinCimBundle::default()
}

struct NvGpuStat {
    name: String,
    vram_gb: f64,
    vram_used_mb: Option<u32>,
    gpu_load: Option<u32>,
    driver: Option<String>,
    temp: Option<u32>,
}

fn query_nvidia_smi_stats() -> Vec<NvGpuStat> {
    let mut cmd = Command::new("nvidia-smi");
    apply_no_window(&mut cmd);
    cmd.args([
        "--query-gpu=name,memory.total,memory.used,utilization.gpu,driver_version,temperature.gpu",
        "--format=csv,noheader,nounits",
    ]);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let mut list = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        if parts.len() >= 2 {
            let name = parts[0].to_string();
            let vram_mb = parts[1].parse::<f64>().unwrap_or(0.0);
            let vram_used_mb = parts.get(2).and_then(|s| s.parse::<u32>().ok());
            let gpu_load = parts.get(3).and_then(|s| s.parse::<u32>().ok());
            let driver = parts.get(4).map(|s| (*s).to_string());
            let temp = parts.get(5).and_then(|s| s.parse::<u32>().ok());
            list.push(NvGpuStat {
                name,
                vram_gb: round2(vram_mb / 1024.0),
                vram_used_mb,
                gpu_load,
                driver,
                temp,
            });
        }
    }
    list
}

/// Collects comprehensive local hardware, motherboard, CPU, GPU, RAM, storage & app install diagnostics.
pub async fn collect_hardware_info(settings: &AppSettings) -> SystemHardwareInfo {
    let media_encoders = probe_gpu_capabilities(settings).await;

    tokio::task::spawn_blocking(move || {
        let mut sys_guard = LIVE_SYS.lock().expect("live sys mutex poisoned");
        if sys_guard.is_none() {
            if let Ok(mut sys) = System::new_all().or_else(|_| System::new()) {
                sys.refresh_cpu_usage();
                std::thread::sleep(std::time::Duration::from_millis(120));
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                *sys_guard = Some(sys);
            }
        } else if let Some(ref mut sys) = *sys_guard {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        }

        let cpus = sys_guard.as_ref().map(|s| s.cpus()).unwrap_or(&[]);
        let per_core_usage: Vec<f32> = cpus
            .iter()
            .map(|c| (c.usage() * 10.0).round() / 10.0)
            .collect();
        let process_count = sys_guard.as_ref().map(|s| s.processes().len()).unwrap_or(0);
        let cpu_brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Processeur inconnu".to_string());
        let cpu_vendor = cpus
            .first()
            .map(|c| c.vendor_id().trim().to_string())
            .unwrap_or_default();
        let freq = cpus.first().map(|c| c.frequency()).unwrap_or(0);
        let usage = sys_guard
            .as_ref()
            .map(|s| s.global_cpu_usage())
            .unwrap_or(0.0);

        let cim = STATIC_CIM.get_or_init(query_windows_cim_bundle).clone();
        let nv_stats = query_nvidia_smi_stats();

        let gb = 1024.0 * 1024.0 * 1024.0;
        let mb = 1024.0 * 1024.0;
        let total_ram_gb =
            round2(sys_guard.as_ref().map(|s| s.total_memory()).unwrap_or(0) as f64 / gb);
        let used_ram_gb =
            round2(sys_guard.as_ref().map(|s| s.used_memory()).unwrap_or(0) as f64 / gb);
        let avail_ram_gb = round2(
            sys_guard
                .as_ref()
                .map(|s| s.available_memory())
                .unwrap_or(0) as f64
                / gb,
        );
        let ram_used_percent = if total_ram_gb > 0.0 {
            round1((used_ram_gb / total_ram_gb) * 100.0)
        } else {
            0.0
        };
        let total_swap_gb =
            round2(sys_guard.as_ref().map(|s| s.total_swap()).unwrap_or(0) as f64 / gb);
        let used_swap_gb =
            round2(sys_guard.as_ref().map(|s| s.used_swap()).unwrap_or(0) as f64 / gb);
        let swap_used_percent = if total_swap_gb > 0.0 {
            round1((used_swap_gb / total_swap_gb) * 100.0)
        } else {
            0.0
        };

        let memory_modules: Vec<MemoryModuleInfo> = cim
            .dimms
            .into_iter()
            .map(|d| MemoryModuleInfo {
                slot: d.slot.unwrap_or_else(|| "DIMM".into()),
                manufacturer: d
                    .manufacturer
                    .map(|m| m.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Standard".into()),
                capacity_gb: round1(d.capacity_bytes.unwrap_or(0) as f64 / gb),
                speed_mhz: d.speed.filter(|&s| s > 0),
                memory_type: smbios_mem_label(d.smbios_type),
                form_factor: form_factor_label(d.form_factor),
                part_number: d.part_number.filter(|s| !s.is_empty()),
            })
            .collect();

        let board_raw = cim.board.unwrap_or_default();
        let l3_cache_mb = board_raw
            .l3_kb
            .filter(|&k| k > 0)
            .map(|k| round1(k as f64 / 1024.0));
        let motherboard = MotherboardInfo {
            manufacturer: board_raw
                .manufacturer
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Non détecté".into()),
            product: board_raw
                .product
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Carte mère standard".into()),
            version: board_raw.version.unwrap_or_default(),
            system_model: board_raw
                .system_model
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| System::host_name().unwrap_or_else(|_| "PC Local".into())),
            bios_version: board_raw
                .bios_version
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "—".into()),
            bios_date: board_raw.bios_date.unwrap_or_default(),
            boot_mode: board_raw
                .boot_mode
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "UEFI".into()),
            secure_boot: board_raw.secure_boot,
            tpm_present: board_raw.tpm_present,
        };

        let mut gpus: Vec<GpuDeviceInfo> = cim
            .gpus
            .into_iter()
            .map(|g| {
                let name = g
                    .name
                    .unwrap_or_else(|| "Adaptateur graphique".to_string())
                    .trim()
                    .to_string();
                let mut vram = g
                    .vram_bytes
                    .filter(|&b| b > 0)
                    .map(|b| round2(b as f64 / gb));
                let mut vram_used_mb = None;
                let mut gpu_load_percent = None;
                let mut drv = g.driver;
                let mut temp = None;
                // Prefer nvidia-smi exact VRAM (>4GB often capped to 4GB in 32-bit Win32_VideoController.AdapterRAM)
                if let Some(nv) = nv_stats.iter().find(|nv| {
                    name.to_ascii_lowercase().contains("nvidia") || nv.name == name
                }) {
                    if nv.vram_gb > 0.0 {
                        vram = Some(nv.vram_gb);
                    }
                    if let Some(ref d) = nv.driver {
                        drv = Some(d.clone());
                    }
                    vram_used_mb = nv.vram_used_mb;
                    gpu_load_percent = nv.gpu_load;
                    temp = nv.temp;
                }
                GpuDeviceInfo {
                    name,
                    vendor: g.vendor.unwrap_or_default(),
                    vram_gb: vram,
                    vram_used_mb,
                    gpu_load_percent,
                    driver_version: drv,
                    driver_date: g.driver_date,
                    processor: g.processor,
                    resolution: g.resolution,
                    refresh_rate_hz: g.refresh_hz.filter(|&h| h > 0),
                    temperature_c: temp,
                }
            })
            .collect();

        if gpus.is_empty() && !nv_stats.is_empty() {
            for nv in nv_stats {
                gpus.push(GpuDeviceInfo {
                    name: nv.name,
                    vendor: "NVIDIA".into(),
                    vram_gb: Some(nv.vram_gb),
                    vram_used_mb: nv.vram_used_mb,
                    gpu_load_percent: nv.gpu_load,
                    driver_version: nv.driver,
                    driver_date: None,
                    processor: None,
                    resolution: None,
                    refresh_rate_hz: None,
                    temperature_c: nv.temp,
                });
            }
        }

        let mut net_guard = LIVE_NETS.lock().expect("live nets mutex poisoned");
        if net_guard.is_none() {
            if let Ok(nets) = Networks::new_with_refreshed_list() {
                *net_guard = Some(nets);
            }
        } else if let Some(ref mut nets) = *net_guard {
            nets.refresh(true);
        }
        let networks: Vec<NetworkInterfaceInfo> = net_guard
            .as_ref()
            .map(|nets| {
                nets.iter()
                    .filter(|(if_name, data)| {
                        let nm = if_name.to_string_lossy().to_ascii_lowercase();
                        !nm.contains("loopback")
                            && (data.total_received() > 0
                                || data.total_transmitted() > 0
                                || !data.ip_networks().is_empty())
                    })
                    .take(6)
                    .map(|(if_name, data)| NetworkInterfaceInfo {
                        name: if_name.to_string_lossy().to_string(),
                        ip_addresses: data
                            .ip_networks()
                            .iter()
                            .map(|ip| ip.addr.to_string())
                            .collect(),
                        mac_address: data.mac_address().to_string(),
                        rx_total_mb: round1(data.total_received() as f64 / mb),
                        tx_total_mb: round1(data.total_transmitted() as f64 / mb),
                    })
                    .collect()
            })
            .unwrap_or_default();

        let storage: Vec<StorageVolumeInfo> = Disks::new_with_refreshed_list()
            .map(|disks| {
                disks
                    .iter()
                    .map(|d| {
                        let total = d.total_space() as f64 / gb;
                        let avail = d.available_space() as f64 / gb;
                        let used = (total - avail).max(0.0);
                        let used_pct = if total > 0.0 {
                            round1((used / total) * 100.0)
                        } else {
                            0.0
                        };
                        let kind = match d.kind() {
                            DiskKind::SSD => "SSD / NVMe",
                            DiskKind::HDD => "HDD Disque dur",
                            _ => "Volume",
                        }
                        .to_string();
                        StorageVolumeInfo {
                            name: d.name().to_string_lossy().to_string(),
                            mount_point: d.mount_point().to_string_lossy().to_string(),
                            file_system: d.file_system().to_string_lossy().to_string(),
                            kind,
                            total_gb: round1(total),
                            available_gb: round1(avail),
                            used_gb: round1(used),
                            used_percent: used_pct,
                            low_space_warning: total > 0.0 && avail < 15.0,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        let os_name = System::long_os_version()
            .ok()
            .or_else(|| System::name().ok())
            .unwrap_or_else(|| std::env::consts::OS.to_string());
        let phys_cores = System::physical_core_count().unwrap_or(cpus.len());
        let max_avail_gb = storage
            .iter()
            .map(|s| s.available_gb)
            .fold(0.0_f64, f64::max);
        let has_gpu_enc = !media_encoders.available_encoders.is_empty();
        let is_x64 = std::env::consts::ARCH == "x86_64" || std::env::consts::ARCH == "aarch64";
        let ram_ok = total_ram_gb >= 3.5;
        let wv2_ok = board_raw.webview2_version.is_some();

        let checks = vec![
            CompatibilityCheck {
                id: "os".into(),
                label: "Système 64-bit (Windows 10 / 11)".into(),
                ok: is_x64 && !os_name.contains("Windows 7") && !os_name.contains("Windows 8"),
                detail: format!("{os_name} ({})", std::env::consts::ARCH),
            },
            CompatibilityCheck {
                id: "cpu".into(),
                label: "Processeur x86-64 (SSE2 baseline · compatible PC 2013–2026+)".into(),
                ok: phys_cores >= 2,
                detail: format!("{phys_cores} cœurs / {} threads (aucune instruction AVX2 exigée)", cpus.len().max(1)),
            },
            CompatibilityCheck {
                id: "ram".into(),
                label: "Mémoire vive RAM (min. 4 Go · 8 Go conseillés)".into(),
                ok: ram_ok,
                detail: format!("{total_ram_gb} Go installés ({avail_ram_gb} Go libres)"),
            },
            CompatibilityCheck {
                id: "webview2".into(),
                label: "Microsoft Edge WebView2 Runtime".into(),
                ok: wv2_ok || cfg!(not(windows)),
                detail: board_raw
                    .webview2_version
                    .clone()
                    .unwrap_or_else(|| "Actif dans l'instance Tauri courante".into()),
            },
            CompatibilityCheck {
                id: "disk".into(),
                label: "Stockage libre (>= 2 Go)".into(),
                ok: max_avail_gb >= 2.0,
                detail: format!("Jusqu'à {max_avail_gb} Go disponibles"),
            },
            CompatibilityCheck {
                id: "video".into(),
                label: "Compression Vidéo (GPU ou repli CPU auto)".into(),
                ok: true,
                detail: if has_gpu_enc {
                    format!("GPU actif ({})", media_encoders.available_encoders.join(", "))
                } else {
                    "Repli CPU libx264 automatique (100 % fonctionnel sans carte graphique récente)".into()
                },
            },
        ];

        let compatible = is_x64 && ram_ok;
        let tier_label = if has_gpu_enc && total_ram_gb >= 8.0 && phys_cores >= 4 {
            "Station Optimale (GPU + Multi-cœurs)".into()
        } else if compatible {
            "Compatible Standard (PC 2015–2020 pris en charge)".into()
        } else {
            "Configuration limitée (< 4 Go RAM ou système ancien)".into()
        };

        let power_source = match board_raw.battery_charging {
            Some(true) => "Secteur (en charge)".into(),
            Some(false) => "Sur batterie".into(),
            None => "Alimentation fixe / Secteur".into(),
        };
        let current_user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "Utilisateur".into());

        SystemHardwareInfo {
            os_name,
            os_version: System::os_version().unwrap_or_default(),
            os_build: board_raw.os_build.unwrap_or_default(),
            kernel_version: System::kernel_version().unwrap_or_default(),
            hostname: System::host_name().unwrap_or_else(|_| "localhost".into()),
            current_user,
            uptime_sec: System::uptime().unwrap_or(0),
            process_count,
            power_source,
            battery_percent: board_raw.battery_pct,
            cpu: CpuDetails {
                brand: cpu_brand,
                vendor: cpu_vendor,
                physical_cores: phys_cores,
                logical_threads: cpus.len().max(1),
                frequency_mhz: freq,
                max_clock_mhz: board_raw.cpu_max_mhz.filter(|&m| m > 0),
                l2_cache_kb: board_raw.l2_kb.filter(|&k| k > 0),
                l3_cache_mb,
                usage_percent: (usage * 10.0).round() / 10.0,
                per_core_usage,
                arch: std::env::consts::ARCH.to_string(),
                socket_or_caption: board_raw.cpu_socket,
            },
            total_ram_gb,
            used_ram_gb,
            available_ram_gb: avail_ram_gb,
            ram_used_percent,
            total_swap_gb,
            used_swap_gb,
            swap_used_percent,
            memory_modules,
            motherboard,
            gpus,
            media_encoders,
            storage,
            networks,
            compatibility: CompatibilityReport {
                compatible,
                tier_label,
                webview2_version: board_raw.webview2_version,
                pc_2016_verdict: "Un PC de 2016 sous Windows 10/11 64-bit (ex. Intel Core 6e gén. / AMD / 8 Go RAM) exécute 100 % des modules PDF, Images, Office et ZIP nativement. Pour la vidéo, NVIDIA GTX 900/10xx, Intel HD 520/530 QSV et AMD RX 400 sont pris en charge avec repli CPU libx264 garanti.".into(),
                checks,
            },
            app_install: detect_app_installation(),
            app_version: crate::updater::APP_DISPLAY_VERSION.to_string(),
        }
    })
    .await
    .unwrap_or_else(|_| SystemHardwareInfo {
        os_name: std::env::consts::OS.to_string(),
        os_version: String::new(),
        os_build: String::new(),
        kernel_version: String::new(),
        hostname: "localhost".into(),
        current_user: String::new(),
        uptime_sec: 0,
        process_count: 0,
        power_source: "Secteur".into(),
        battery_percent: None,
        cpu: CpuDetails {
            brand: "Inconnu".into(),
            vendor: String::new(),
            physical_cores: 1,
            logical_threads: 1,
            frequency_mhz: 0,
            max_clock_mhz: None,
            l2_cache_kb: None,
            l3_cache_mb: None,
            usage_percent: 0.0,
            per_core_usage: vec![],
            arch: std::env::consts::ARCH.to_string(),
            socket_or_caption: None,
        },
        total_ram_gb: 0.0,
        used_ram_gb: 0.0,
        available_ram_gb: 0.0,
        ram_used_percent: 0.0,
        total_swap_gb: 0.0,
        used_swap_gb: 0.0,
        swap_used_percent: 0.0,
        memory_modules: vec![],
        motherboard: MotherboardInfo {
            manufacturer: String::new(),
            product: String::new(),
            version: String::new(),
            system_model: String::new(),
            bios_version: String::new(),
            bios_date: String::new(),
            boot_mode: String::new(),
            secure_boot: None,
            tpm_present: None,
        },
        gpus: vec![],
        media_encoders: GpuMediaCapabilities {
            detected_gpus: vec![],
            h264_encoder: None,
            hevc_encoder: None,
            av1_encoder: None,
            available_encoders: vec![],
            available_cpu_encoders: vec![],
            hwaccel_decode: None,
        },
        storage: vec![],
        networks: vec![],
        compatibility: CompatibilityReport {
            compatible: true,
            tier_label: "Diagnostic indisponible".into(),
            webview2_version: None,
            pc_2016_verdict: String::new(),
            checks: vec![],
        },
        app_install: detect_app_installation(),
        app_version: crate::updater::APP_DISPLAY_VERSION.to_string(),
    })
}

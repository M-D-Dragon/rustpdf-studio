use crate::config::AppSettings;
use crate::modules::media::{probe_gpu_capabilities, GpuMediaCapabilities};
use crate::updater::{detect_app_installation, AppInstallInfo};
use serde::{Deserialize, Serialize};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use sysinfo::{DiskKind, Disks, System};

static STATIC_CIM: OnceLock<WinCimBundle> = OnceLock::new();
static LIVE_SYS: Mutex<Option<System>> = Mutex::new(None);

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
    pub usage_percent: f32,
    pub arch: String,
    pub socket_or_caption: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuDeviceInfo {
    pub name: String,
    pub vendor: String,
    pub vram_gb: Option<f64>,
    pub driver_version: Option<String>,
    pub processor: Option<String>,
    pub resolution: Option<String>,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModuleInfo {
    pub slot: String,
    pub manufacturer: String,
    pub capacity_gb: f64,
    pub speed_mhz: Option<u32>,
    pub memory_type: String,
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
    pub kernel_version: String,
    pub hostname: String,
    pub uptime_sec: u64,
    pub cpu: CpuDetails,
    pub total_ram_gb: f64,
    pub used_ram_gb: f64,
    pub available_ram_gb: f64,
    pub ram_used_percent: f64,
    pub memory_modules: Vec<MemoryModuleInfo>,
    pub motherboard: MotherboardInfo,
    pub gpus: Vec<GpuDeviceInfo>,
    pub media_encoders: GpuMediaCapabilities,
    pub storage: Vec<StorageVolumeInfo>,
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
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinGpuJson {
    name: Option<String>,
    vendor: Option<String>,
    vram_bytes: Option<u64>,
    driver: Option<String>,
    processor: Option<String>,
    resolution: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WinDimmJson {
    slot: Option<String>,
    manufacturer: Option<String>,
    capacity_bytes: Option<u64>,
    speed: Option<u32>,
    smbios_type: Option<u32>,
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

#[cfg(windows)]
fn query_windows_cim_bundle() -> WinCimBundle {
    let ps_script = r#"
$ErrorActionPreference='SilentlyContinue'
$b = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$cs = Get-CimInstance Win32_ComputerSystem | Select-Object -First 1
$bios = Get-CimInstance Win32_BIOS | Select-Object -First 1
$proc = Get-CimInstance Win32_Processor | Select-Object -First 1
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  $res = if ($_.CurrentHorizontalResolution -and $_.CurrentVerticalResolution) { "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" } else { $null }
  [pscustomobject]@{
    name = $_.Name
    vendor = $_.AdapterCompatibility
    vramBytes = [uint64]$_.AdapterRAM
    driver = $_.DriverVersion
    processor = $_.VideoProcessor
    resolution = $res
  }
})
$dimms = @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
  [pscustomobject]@{
    slot = $_.DeviceLocator
    manufacturer = $_.Manufacturer
    capacityBytes = [uint64]$_.Capacity
    speed = [uint32]($_.ConfiguredClockSpeed ? $_.ConfiguredClockSpeed : $_.Speed)
    smbiosType = [uint32]$_.SMBIOSMemoryType
  }
})
$bundle = [pscustomobject]@{
  board = [pscustomobject]@{
    manufacturer = $b.Manufacturer
    product = $b.Product
    version = $b.Version
    systemModel = "$($cs.Manufacturer) $($cs.Model)".Trim()
    biosVersion = ($bios.SMBIOSBIOSVersion ? $bios.SMBIOSBIOSVersion : ($bios.Version -join ' '))
    biosDate = if ($bios.ReleaseDate) { $bios.ReleaseDate.ToString('yyyy-MM-dd') } else { '' }
    cpuSocket = $proc.SocketDesignation
  }
  gpus = $gpus
  dimms = $dimms
}
$bundle | ConvertTo-Json -Depth 4 -Compress
"#;

    // PowerShell 5.1 does not support ternary `? :`; keep 5.1-safe script syntax.
    let safe_ps = ps_script
        .replace(
            "$($_.ConfiguredClockSpeed ? $_.ConfiguredClockSpeed : $_.Speed)",
            "$(if ($_.ConfiguredClockSpeed) { $_.ConfiguredClockSpeed } else { $_.Speed })",
        )
        .replace(
            "($bios.SMBIOSBIOSVersion ? $bios.SMBIOSBIOSVersion : ($bios.Version -join ' '))",
            "(if ($bios.SMBIOSBIOSVersion) { $bios.SMBIOSBIOSVersion } else { $bios.Version -join ' ' })",
        );

    let mut cmd = Command::new("powershell.exe");
    apply_no_window(&mut cmd);
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &safe_ps]);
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

fn query_nvidia_smi_stats() -> Vec<(String, f64, Option<String>, Option<u32>)> {
    let mut cmd = Command::new("nvidia-smi");
    apply_no_window(&mut cmd);
    cmd.args([
        "--query-gpu=name,memory.total,driver_version,temperature.gpu",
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
            let driver = parts.get(2).map(|s| (*s).to_string());
            let temp = parts.get(3).and_then(|s| s.parse::<u32>().ok());
            list.push((name, round2(vram_mb / 1024.0), driver, temp));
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
                *sys_guard = Some(sys);
            }
        } else if let Some(ref mut sys) = *sys_guard {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
        }

        let cpus = sys_guard.as_ref().map(|s| s.cpus()).unwrap_or(&[]);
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
            })
            .collect();

        let board_raw = cim.board.unwrap_or_default();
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
                let mut drv = g.driver;
                let mut temp = None;
                // Prefer nvidia-smi exact VRAM (>4GB often capped to 4GB in 32-bit Win32_VideoController.AdapterRAM)
                if let Some((_, nv_vram, nv_drv, nv_temp)) =
                    nv_stats.iter().find(|(nv_name, _, _, _)| {
                        name.to_ascii_lowercase().contains("nvidia") || nv_name == &name
                    })
                {
                    if *nv_vram > 0.0 {
                        vram = Some(*nv_vram);
                    }
                    if let Some(d) = nv_drv {
                        drv = Some(d.clone());
                    }
                    temp = *nv_temp;
                }
                GpuDeviceInfo {
                    name,
                    vendor: g.vendor.unwrap_or_default(),
                    vram_gb: vram,
                    driver_version: drv,
                    processor: g.processor,
                    resolution: g.resolution,
                    temperature_c: temp,
                }
            })
            .collect();

        if gpus.is_empty() && !nv_stats.is_empty() {
            for (name, vram, drv, temp) in nv_stats {
                gpus.push(GpuDeviceInfo {
                    name,
                    vendor: "NVIDIA".into(),
                    vram_gb: Some(vram),
                    driver_version: drv,
                    processor: None,
                    resolution: None,
                    temperature_c: temp,
                });
            }
        }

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

        SystemHardwareInfo {
            os_name: System::long_os_version()
                .ok()
                .or_else(|| System::name().ok())
                .unwrap_or_else(|| std::env::consts::OS.to_string()),
            os_version: System::os_version().unwrap_or_default(),
            kernel_version: System::kernel_version().unwrap_or_default(),
            hostname: System::host_name().unwrap_or_else(|_| "localhost".into()),
            uptime_sec: System::uptime().unwrap_or(0),
            cpu: CpuDetails {
                brand: cpu_brand,
                vendor: cpu_vendor,
                physical_cores: System::physical_core_count().unwrap_or(cpus.len()),
                logical_threads: cpus.len().max(1),
                frequency_mhz: freq,
                usage_percent: (usage * 10.0).round() / 10.0,
                arch: std::env::consts::ARCH.to_string(),
                socket_or_caption: board_raw.cpu_socket,
            },
            total_ram_gb,
            used_ram_gb,
            available_ram_gb: avail_ram_gb,
            ram_used_percent,
            memory_modules,
            motherboard,
            gpus,
            media_encoders,
            storage,
            app_install: detect_app_installation(),
            app_version: crate::updater::APP_DISPLAY_VERSION.to_string(),
        }
    })
    .await
    .unwrap_or_else(|_| SystemHardwareInfo {
        os_name: std::env::consts::OS.to_string(),
        os_version: String::new(),
        kernel_version: String::new(),
        hostname: "localhost".into(),
        uptime_sec: 0,
        cpu: CpuDetails {
            brand: "Inconnu".into(),
            vendor: String::new(),
            physical_cores: 1,
            logical_threads: 1,
            frequency_mhz: 0,
            usage_percent: 0.0,
            arch: std::env::consts::ARCH.to_string(),
            socket_or_caption: None,
        },
        total_ram_gb: 0.0,
        used_ram_gb: 0.0,
        available_ram_gb: 0.0,
        ram_used_percent: 0.0,
        memory_modules: vec![],
        motherboard: MotherboardInfo {
            manufacturer: String::new(),
            product: String::new(),
            version: String::new(),
            system_model: String::new(),
            bios_version: String::new(),
            bios_date: String::new(),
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
        app_install: detect_app_installation(),
        app_version: crate::updater::APP_DISPLAY_VERSION.to_string(),
    })
}

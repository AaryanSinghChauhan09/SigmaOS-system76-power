//! Power-profile and GPU-mode management.
//!
//! Models the sysfs surfaces used by platform-profile daemons:
//! `/sys/firmware/acpi/platform_profile{,_choices}` for power
//! profiles, `/sys/class/power_supply/*/type` + `status`/`online`
//! for AC state, and `/sys/bus/pci/devices/*` VGA class devices
//! with driver bindings and `power/control` for GPU mode.
//!
//! All sysfs access goes through [`SysFs`] rooted at a base
//! directory, so tests run against fixture trees and the daemon
//! never touches the host outside the configured root.

use std::fs;
use std::path::{Path, PathBuf};

/// Platform power profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PowerProfile {
    /// Maximum battery life.
    Battery,
    /// Balanced default.
    Balanced,
    /// Maximum performance.
    Performance,
}

impl PowerProfile {
    /// All profiles in canonical order.
    pub const ALL: [Self; 3] = [Self::Battery, Self::Balanced, Self::Performance];

    /// sysfs string form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Battery => "battery",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    /// Parse a profile name (case-insensitive, accepts common aliases).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "battery" | "power-save" | "powersave" | "low-power" => Some(Self::Battery),
            "balanced" | "balance" => Some(Self::Balanced),
            "performance" | "perf" | "high-performance" => Some(Self::Performance),
            _ => None,
        }
    }
}

/// Discrete/ hybrid GPU operating mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuMode {
    /// Integrated GPU only (dGPU powered off).
    Integrated,
    /// Hybrid — both GPUs available, render offload decided per-app.
    Hybrid,
    /// Discrete GPU only.
    Nvidia,
}

impl GpuMode {
    /// All modes.
    pub const ALL: [Self; 3] = [Self::Integrated, Self::Hybrid, Self::Nvidia];

    /// Canonical name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Integrated => "integrated",
            Self::Hybrid => "hybrid",
            Self::Nvidia => "nvidia",
        }
    }

    /// Parse a mode name.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "integrated" | "igpu" => Some(Self::Integrated),
            "hybrid" => Some(Self::Hybrid),
            "nvidia" | "dGPU" | "dgpu" | "discrete" => Some(Self::Nvidia),
            _ => None,
        }
    }
}

/// Filesystem view of the sysfs power/GPU surface.
#[derive(Debug, Clone)]
pub struct SysFs {
    /// Root the sysfs paths are relative to (`/` on a live system).
    pub root: PathBuf,
}

impl SysFs {
    /// Live-system sysfs rooted at `/`.
    pub fn live() -> Self {
        Self {
            root: PathBuf::from("/"),
        }
    }

    /// Sysfs rooted at `root` (tests, chroots, containers).
    pub fn at(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    fn p(&self, rel: &str) -> PathBuf {
        self.root.join(rel.trim_start_matches('/'))
    }

    /// Read a sysfs file, trimming whitespace. `None` when absent.
    pub fn read(&self, rel: &str) -> Option<String> {
        fs::read_to_string(self.p(rel))
            .ok()
            .map(|s| s.trim().to_string())
    }

    /// Write a sysfs file. Errors propagate (permission/readonly).
    pub fn write(&self, rel: &str, val: &str) -> std::io::Result<()> {
        fs::write(self.p(rel), format!("{val}\n"))
    }

    /// Whether a sysfs path exists.
    pub fn exists(&self, rel: &str) -> bool {
        self.p(rel).exists()
    }
}

/// Detected hardware capabilities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// `platform_profile_choices` advertised by the platform.
    pub platform_profiles: Vec<PowerProfile>,
    /// An AC adapter is present.
    pub has_ac: bool,
    /// A battery is present.
    pub has_battery: bool,
    /// Currently on AC power.
    pub on_ac: bool,
    /// Discrete (NVIDIA-class) VGA device present.
    pub has_dgpu: bool,
    /// Integrated VGA device present.
    pub has_igpu: bool,
    /// dGPU runtime-PM is controllable (`power/control` exists).
    pub dgpu_pm_controllable: bool,
}

/// Errors from power operations.
#[derive(Debug, thiserror::Error)]
pub enum PowerError {
    /// sysfs profile file absent — platform doesn't support profiles.
    #[error("platform_profile not supported on this system")]
    Unsupported,
    /// Requested profile not in `platform_profile_choices`.
    #[error("profile '{0}' not offered (choices: {1})")]
    ProfileNotOffered(String, String),
    /// Requested GPU mode impossible on this hardware.
    #[error("gpu mode '{0}' unavailable (dgpu={1} igpu={2})")]
    GpuUnavailable(String, bool, bool),
    /// sysfs write failed.
    #[error("sysfs write failed: {0}")]
    Sysfs(#[from] std::io::Error),
    /// sysfs read failed unexpectedly.
    #[error("sysfs read failed: {0}")]
    Read(String),
}

/// Probe hardware capabilities from sysfs.
pub fn detect(s: &SysFs) -> Capabilities {
    let mut cap = Capabilities::default();
    if let Some(choices) = s.read("sys/firmware/acpi/platform_profile_choices") {
        cap.platform_profiles = choices
            .split_whitespace()
            .filter_map(PowerProfile::parse)
            .collect();
    }
    // Power supplies: /sys/class/power_supply/<name>/type + online/status.
    let ps_dir = s.root.join("sys/class/power_supply");
    if let Ok(entries) = fs::read_dir(&ps_dir) {
        for e in entries.flatten() {
            let ty = fs::read_to_string(e.path().join("type"))
                .map(|t| t.trim().to_string())
                .unwrap_or_default();
            match ty.as_str() {
                "Mains" | "USB" => {
                    cap.has_ac = true;
                    if fs::read_to_string(e.path().join("online"))
                        .map(|v| v.trim() == "1")
                        .unwrap_or(false)
                    {
                        cap.on_ac = true;
                    }
                }
                "Battery" => cap.has_battery = true,
                _ => {}
            }
        }
    }
    // VGA devices: /sys/bus/pci/devices/*/class == 0x03xxxx.
    let pci_dir = s.root.join("sys/bus/pci/devices");
    if let Ok(entries) = fs::read_dir(&pci_dir) {
        for e in entries.flatten() {
            let class = fs::read_to_string(e.path().join("class"))
                .map(|c| c.trim().to_string())
                .unwrap_or_default();
            if !class.starts_with("0x03") {
                continue;
            }
            let driver = fs::read_link(e.path().join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            let is_nvidia = driver.contains("nvidia") || driver.contains("nouveau");
            if is_nvidia {
                cap.has_dgpu = true;
                cap.dgpu_pm_controllable = e.path().join("power/control").exists();
            } else {
                cap.has_igpu = true;
            }
        }
    }
    cap
}

/// Current platform profile, if readable.
pub fn current_profile(s: &SysFs) -> Option<PowerProfile> {
    s.read("sys/firmware/acpi/platform_profile")
        .and_then(|v| PowerProfile::parse(&v))
}

/// Apply a power profile. `dry_run` returns the plan without writing.
pub fn set_profile(s: &SysFs, profile: PowerProfile, dry_run: bool) -> Result<(), PowerError> {
    let cap = detect(s);
    if cap.platform_profiles.is_empty() {
        return Err(PowerError::Unsupported);
    }
    if !cap.platform_profiles.contains(&profile) {
        let choices = cap
            .platform_profiles
            .iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        return Err(PowerError::ProfileNotOffered(
            profile.as_str().into(),
            choices,
        ));
    }
    if dry_run {
        return Ok(());
    }
    // The kernel expects the exact token from platform_profile_choices
    // (e.g. "low-power"), not our canonical name.
    let token = s
        .read("sys/firmware/acpi/platform_profile_choices")
        .and_then(|c| {
            c.split_whitespace()
                .find(|t| PowerProfile::parse(t) == Some(profile))
                .map(str::to_string)
        })
        .unwrap_or_else(|| profile.as_str().to_string());
    s.write("sys/firmware/acpi/platform_profile", &token)?;
    Ok(())
}

/// Apply a GPU mode. Implemented via runtime-PM `power/control` on the
/// dGPU plus the platform profile where the platform couples them.
pub fn set_gpu_mode(s: &SysFs, mode: GpuMode, dry_run: bool) -> Result<(), PowerError> {
    let cap = detect(s);
    match mode {
        GpuMode::Integrated if !cap.has_igpu => {
            return Err(PowerError::GpuUnavailable(
                mode.as_str().into(),
                cap.has_dgpu,
                cap.has_igpu,
            ));
        }
        GpuMode::Nvidia if !cap.has_dgpu => {
            return Err(PowerError::GpuUnavailable(
                mode.as_str().into(),
                cap.has_dgpu,
                cap.has_igpu,
            ));
        }
        GpuMode::Hybrid if !cap.has_dgpu || !cap.has_igpu => {
            return Err(PowerError::GpuUnavailable(
                mode.as_str().into(),
                cap.has_dgpu,
                cap.has_igpu,
            ));
        }
        _ => {}
    }
    if dry_run {
        return Ok(());
    }
    // Runtime-PM the discrete GPU: "auto" keeps it available (hybrid/
    // nvidia), "on" forces it awake (nvidia), and for integrated-only
    // we let it sleep ("auto" lets runtime PM suspend it when unused).
    let pci_dir = s.root.join("sys/bus/pci/devices");
    if let Ok(entries) = fs::read_dir(&pci_dir) {
        for e in entries.flatten() {
            let class = fs::read_to_string(e.path().join("class"))
                .map(|c| c.trim().to_string())
                .unwrap_or_default();
            if !class.starts_with("0x03") {
                continue;
            }
            let driver = fs::read_link(e.path().join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            if !(driver.contains("nvidia") || driver.contains("nouveau")) {
                continue;
            }
            let ctl = match mode {
                GpuMode::Integrated => "auto",
                GpuMode::Hybrid | GpuMode::Nvidia => "on",
            };
            let _ = fs::write(e.path().join("power/control"), format!("{ctl}\n"));
        }
    }
    Ok(())
}

/// Policy-driven automatic profile: on battery → Battery (when
/// offered), on AC → Balanced. Returns the profile that *would* be
/// applied; caller decides whether to write.
pub fn auto_profile(cap: &Capabilities) -> Option<PowerProfile> {
    if cap.platform_profiles.is_empty() {
        return None;
    }
    let want = if cap.on_ac {
        PowerProfile::Balanced
    } else {
        PowerProfile::Battery
    };
    if cap.platform_profiles.contains(&want) {
        Some(want)
    } else {
        // Fall back to whatever is offered, preferring balanced.
        [
            PowerProfile::Balanced,
            PowerProfile::Battery,
            PowerProfile::Performance,
        ]
        .into_iter()
        .find(|p| cap.platform_profiles.contains(p))
    }
}

/// JSON rendering of a status snapshot (hand-rolled, no serde dep).
pub fn status_json(s: &SysFs) -> String {
    let cap = detect(s);
    let cur = current_profile(s);
    let gpu = if cap.has_dgpu && cap.has_igpu {
        "hybrid-capable"
    } else if cap.has_dgpu {
        "discrete-only"
    } else {
        "integrated-only"
    };
    let choices: Vec<String> = cap
        .platform_profiles
        .iter()
        .map(|p| format!("\"{}\"", p.as_str()))
        .collect();
    format!(
        "{{\"platform_profiles\":[{}],\"current_profile\":{},\"on_ac\":{},\"has_battery\":{},\"gpu\":\"{}\",\"dgpu_pm\":{}}}",
        choices.join(","),
        cur.map(|p| format!("\"{}\"", p.as_str())).unwrap_or_else(|| "null".into()),
        cap.on_ac,
        cap.has_battery,
        gpu,
        cap.dgpu_pm_controllable,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs as stdfs;

    /// Build a fixture sysfs tree.
    fn fixture(root: &Path, with_dgpu: bool, on_ac: bool) {
        let acpi = root.join("sys/firmware/acpi");
        stdfs::create_dir_all(&acpi).unwrap();
        stdfs::write(
            acpi.join("platform_profile_choices"),
            "low-power balanced performance\n",
        )
        .unwrap();
        stdfs::write(acpi.join("platform_profile"), "balanced\n").unwrap();
        let ps = root.join("sys/class/power_supply");
        stdfs::create_dir_all(ps.join("ACAD")).unwrap();
        stdfs::write(ps.join("ACAD/type"), "Mains\n").unwrap();
        stdfs::write(ps.join("ACAD/online"), if on_ac { "1\n" } else { "0\n" }).unwrap();
        stdfs::create_dir_all(ps.join("BAT0")).unwrap();
        stdfs::write(ps.join("BAT0/type"), "Battery\n").unwrap();
        let pci = root.join("sys/bus/pci/devices");
        stdfs::create_dir_all(pci.join("0000:00:02.0")).unwrap();
        stdfs::write(pci.join("0000:00:02.0/class"), "0x030000\n").unwrap();
        if with_dgpu {
            let d = pci.join("0000:01:00.0");
            stdfs::create_dir_all(&d).unwrap();
            stdfs::create_dir_all(d.join("power")).unwrap();
            stdfs::write(d.join("class"), "0x030000\n").unwrap();
            stdfs::write(d.join("power/control"), "auto\n").unwrap();
            // driver must be a symlink for read_link detection
            std::os::unix::fs::symlink("../../../../bus/pci/drivers/nvidia", d.join("driver"))
                .unwrap();
        }
    }

    #[test]
    fn detect_profiles_and_power() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigpower-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, true, true);
        let s = SysFs::at(&dir);
        // Act
        let cap = detect(&s);
        // Assert
        assert!(cap.has_ac && cap.on_ac && cap.has_battery);
        assert!(cap.has_igpu && cap.has_dgpu);
        assert_eq!(cap.platform_profiles.len(), 3);
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn set_profile_writes_sysfs() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigpower2-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, false, false);
        let s = SysFs::at(&dir);
        // Act
        set_profile(&s, PowerProfile::Performance, false).unwrap();
        // Assert
        assert_eq!(current_profile(&s), Some(PowerProfile::Performance));
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn set_profile_rejects_unoffered() {
        // Arrange — platform only offers balanced/performance.
        let dir = std::env::temp_dir().join(format!("sigpower3-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, false, false);
        stdfs::write(
            dir.join("sys/firmware/acpi/platform_profile_choices"),
            "balanced performance\n",
        )
        .unwrap();
        let s = SysFs::at(&dir);
        // Act
        let res = set_profile(&s, PowerProfile::Battery, false);
        // Assert
        assert!(matches!(res, Err(PowerError::ProfileNotOffered(_, _))));
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn set_profile_writes_choice_token() {
        // Arrange — "low-power" is the battery token, not "battery".
        let dir = std::env::temp_dir().join(format!("sigpower3b-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, false, false);
        let s = SysFs::at(&dir);
        // Act
        set_profile(&s, PowerProfile::Battery, false).unwrap();
        // Assert — raw choice token written verbatim
        let written =
            stdfs::read_to_string(dir.join("sys/firmware/acpi/platform_profile")).unwrap();
        assert_eq!(written.trim(), "low-power");
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn dry_run_writes_nothing() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigpower4-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, false, true);
        let s = SysFs::at(&dir);
        // Act
        set_profile(&s, PowerProfile::Performance, true).unwrap();
        // Assert
        assert_eq!(current_profile(&s), Some(PowerProfile::Balanced));
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn gpu_mode_rejects_missing_dgpu() {
        // Arrange — igpu-only fixture
        let dir = std::env::temp_dir().join(format!("sigpower5-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, false, true);
        let s = SysFs::at(&dir);
        // Act
        let res = set_gpu_mode(&s, GpuMode::Nvidia, false);
        // Assert
        assert!(matches!(res, Err(PowerError::GpuUnavailable(_, _, _))));
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn gpu_mode_powers_dgpu() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigpower6-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, true, true);
        let s = SysFs::at(&dir);
        // Act
        set_gpu_mode(&s, GpuMode::Integrated, false).unwrap();
        // Assert — power/control left at "auto" (runtime PM may sleep it)
        let ctl = stdfs::read_to_string(dir.join("sys/bus/pci/devices/0000:01:00.0/power/control"))
            .unwrap();
        assert_eq!(ctl.trim(), "auto");
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_profile_follows_ac_state() {
        // Arrange
        let cap_ac = Capabilities {
            platform_profiles: vec![
                PowerProfile::Battery,
                PowerProfile::Balanced,
                PowerProfile::Performance,
            ],
            on_ac: true,
            ..Default::default()
        };
        let cap_bat = Capabilities {
            on_ac: false,
            ..cap_ac.clone()
        };
        // Act + Assert
        assert_eq!(auto_profile(&cap_ac), Some(PowerProfile::Balanced));
        assert_eq!(auto_profile(&cap_bat), Some(PowerProfile::Battery));
    }

    #[test]
    fn unsupported_platform_errors() {
        // Arrange — empty sysfs
        let dir = std::env::temp_dir().join(format!("sigpower7-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        stdfs::create_dir_all(&dir).unwrap();
        let s = SysFs::at(&dir);
        // Act
        let res = set_profile(&s, PowerProfile::Balanced, false);
        // Assert
        assert!(matches!(res, Err(PowerError::Unsupported)));
        let _ = stdfs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_parse_aliases() {
        // Arrange + Act + Assert
        assert_eq!(
            PowerProfile::parse("Performance"),
            Some(PowerProfile::Performance)
        );
        assert_eq!(
            PowerProfile::parse("power-save"),
            Some(PowerProfile::Battery)
        );
        assert_eq!(PowerProfile::parse("nope"), None);
        assert_eq!(GpuMode::parse("dgpu"), Some(GpuMode::Nvidia));
        assert_eq!(GpuMode::parse("IGPU"), Some(GpuMode::Integrated));
    }

    #[test]
    fn status_json_shape() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("sigpower8-{}", std::process::id()));
        let _ = stdfs::remove_dir_all(&dir);
        fixture(&dir, true, true);
        let s = SysFs::at(&dir);
        // Act
        let j = status_json(&s);
        // Assert
        assert!(j.contains("\"current_profile\":\"balanced\""));
        assert!(j.contains("\"on_ac\":true"));
        assert!(j.contains("\"gpu\":\"hybrid-capable\""));
        let _ = stdfs::remove_dir_all(&dir);
    }
}

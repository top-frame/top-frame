//! Battery and keep-awake on Windows and Linux. macOS has its own readers (`iokit`, `tools`).
//!
//! Keep-awake is a child process, the same shape as macOS `caffeinate`: the app holds the child and
//! ends it to stop. Windows holds the sleep block inside a copy of this executable started with
//! `--keep-awake` (the execution state belongs to a thread, so it needs a process that lives as
//! long as the block). Linux asks systemd-logind through `systemd-inhibit`.

// On macOS this module is only compiled for its tests (the Linux reader), so the rest is unused there.
#![cfg_attr(target_os = "macos", allow(dead_code))]

use crate::iokit::Battery;
use std::{io, process::Child};

/// Whether `name` is an executable file somewhere on PATH.
#[cfg(target_os = "linux")]
fn on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

fn quiet(c: &mut std::process::Command) -> &mut std::process::Command {
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
}

/// The battery, when the machine has one. `None` on a desktop or when the platform hides it.
pub fn battery() -> Option<Battery> {
    #[cfg(target_os = "linux")]
    return linux::battery();
    #[cfg(windows)]
    return win::battery();
    #[cfg(not(any(target_os = "linux", windows)))]
    None
}

/// Starts a block on idle sleep for `secs` seconds (or until the child is killed). `display` is
/// only honoured where the platform can block display sleep too.
pub fn keep_awake_child(display: bool, secs: Option<u64>) -> io::Result<Child> {
    #[cfg(target_os = "linux")]
    {
        let duration = secs.map_or_else(|| "infinity".to_string(), |s| s.to_string());
        // GNOME's inhibitor blocks the screensaver and idle blanking as well. It takes the place of
        // systemd-inhibit for this session (one child, so ending it ends the block). Without it the
        // display may sleep, and the sleep block is the systemd one as before.
        if display && on_path("gnome-session-inhibit") {
            let mut c = std::process::Command::new("gnome-session-inhibit");
            c.args(["--app-id=Top Frame", "--reason=Keep awake", "--inhibit=idle", "sleep", &duration]);
            if let Ok(child) = quiet(&mut c).spawn() {
                return Ok(child);
            }
        }
        let mut c = std::process::Command::new("systemd-inhibit");
        c.args(["--what=idle:sleep", "--who=Top Frame", "--why=Keep awake", "--mode=block", "sleep", &duration]);
        quiet(&mut c).spawn()
    }
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()?;
        let mut c = std::process::Command::new(exe);
        c.arg("--keep-awake");
        if display {
            c.arg("--display");
        }
        if let Some(s) = secs {
            c.arg(s.to_string());
        }
        quiet(&mut c).spawn()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (secs, display);
        Err(io::Error::other("keep awake is not available on this platform"))
    }
}

/// The `--keep-awake [--display] [secs]` mode on Windows: holds the execution state until the
/// process is ended or the time runs out. Never returns when no time is given.
#[cfg(windows)]
pub fn run_keep_awake(args: &[String]) -> ! {
    use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    let display = args.iter().any(|a| a == "--display");
    let secs = args.iter().find_map(|a| a.parse::<u64>().ok());
    let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
    if display {
        flags |= ES_DISPLAY_REQUIRED;
    }
    // SAFETY: plain state change for this thread, cleared when the process exits.
    // It returns NULL on failure: exit now so the parent sees keep-awake end and clears its state.
    if unsafe { SetThreadExecutionState(flags) } == 0 {
        std::process::exit(1);
    }
    match secs {
        Some(s) => std::thread::sleep(std::time::Duration::from_secs(s)),
        None => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
    }
    std::process::exit(0)
}

#[cfg(any(target_os = "linux", test))]
mod linux {
    use crate::iokit::Battery;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn read(path: &Path) -> Option<String> {
        fs::read_to_string(path).ok().map(|s| s.trim().to_string())
    }

    fn num(path: &Path) -> Option<f64> {
        read(path)?.parse().ok()
    }

    #[cfg(target_os = "linux")]
    pub fn battery() -> Option<Battery> {
        read_battery(Path::new("/sys/class/power_supply"))
    }

    /// Charge across every present pack: the summed energy (or charge) now over the summed full
    /// values. None for a single pack, or when some pack lacks the values.
    fn combined_percent(packs: &[PathBuf]) -> Option<f32> {
        if packs.len() < 2 {
            return None;
        }
        [("energy_now", "energy_full"), ("charge_now", "charge_full")].iter().find_map(|(now, full)| {
            let pairs: Vec<(f64, f64)> = packs.iter().filter_map(|d| Some((num(&d.join(now))?, num(&d.join(full))?))).collect();
            let total_full: f64 = pairs.iter().map(|p| p.1).sum();
            (pairs.len() == packs.len() && total_full > 0.0).then(|| (pairs.iter().map(|p| p.0).sum::<f64>() / total_full * 100.0) as f32)
        })
    }

    /// Reads the first present battery under a sysfs `power_supply` root, plus any online adapter.
    /// With two or more packs the percentage is the combined charge; the other fields are the first pack's.
    pub fn read_battery(root: &Path) -> Option<Battery> {
        let mut packs: Vec<PathBuf> = Vec::new();
        let mut ac = false;
        for entry in fs::read_dir(root).ok()?.flatten() {
            let dir = entry.path();
            match read(&dir.join("type")).as_deref() {
                Some("Battery") if read(&dir.join("present")).as_deref() != Some("0") => packs.push(dir),
                Some("Mains") | Some("USB") if read(&dir.join("online")).as_deref() == Some("1") => ac = true,
                _ => {}
            }
        }
        // Directory order is not fixed; sorting keeps BAT0 as the pack the single-value fields use.
        packs.sort();
        let dir = packs.first()?.clone();
        let percent = match combined_percent(&packs) {
            Some(p) => p,
            None => num(&dir.join("capacity"))? as f32,
        };
        let status = read(&dir.join("status")).unwrap_or_default();
        let charging = status == "Charging";
        let full = status == "Full";
        let discharging = status == "Discharging";
        // Only these statuses mean an adapter is connected; a missing or unknown status does not.
        let on_adapter = matches!(status.as_str(), "Charging" | "Full" | "Not charging");
        // Full-charge and design energy (or charge) give the health the macOS reader reports.
        let health = match (num(&dir.join("energy_full")), num(&dir.join("energy_full_design"))) {
            (Some(now), Some(design)) if design > 0.0 => Some((now / design * 100.0) as f32),
            _ => match (num(&dir.join("charge_full")), num(&dir.join("charge_full_design"))) {
                (Some(now), Some(design)) if design > 0.0 => Some((now / design * 100.0) as f32),
                _ => None,
            },
        };
        // Sysfs reports the current in microamps and the time in seconds for most packs.
        let amperage_ma = num(&dir.join("current_now")).map(|ua| {
            let ma = (ua / 1000.0).round() as i32;
            if discharging {
                -ma.abs()
            } else {
                ma.abs()
            }
        });
        let minutes = if discharging {
            num(&dir.join("time_to_empty_now"))
        } else if charging {
            num(&dir.join("time_to_full_now"))
        } else {
            None
        }
        .map(|s| (s / 60.0).round() as u32);
        Some(Battery {
            percent,
            charging,
            plugged: ac || on_adapter,
            full: full || (ac && percent >= 99.5 && !charging),
            cycles: num(&dir.join("cycle_count")).map(|c| c as u32),
            health,
            temp_c: None,
            adapter_watts: None,
            watts: num(&dir.join("power_now")).map(|uw| (uw / 1_000_000.0) as f32),
            minutes,
            amperage_ma,
            on_ac: ac,
            design_mah: num(&dir.join("charge_full_design")).map(|c| (c / 1000.0) as u32),
            // µWh over µAh is volts; `voltage_min_design` is the lower bound, not the nominal voltage.
            design_mv: match (num(&dir.join("energy_full_design")), num(&dir.join("charge_full_design"))) {
                (Some(e), Some(c)) if e > 0.0 && c > 0.0 => Some((e / c * 1000.0).round() as u32),
                _ => None,
            },
            design_cycles: None,
            acc_energy: None,
            acc_power: None,
            acc_count: None,
            sys_mw: None,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::read_battery;
        use std::{
            fs,
            path::{Path, PathBuf},
        };

        /// One sysfs-style power supply folder: each `(file, value)` pair becomes a file.
        fn supply(root: &Path, name: &str, files: &[(&str, &str)]) {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            for (file, value) in files {
                fs::write(dir.join(file), value).unwrap();
            }
        }

        fn root(tag: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("topframe-power-{}-{tag}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            dir
        }

        #[test]
        fn discharging_pack_reads_negative_amps_and_time_left() {
            let r = root("discharge");
            supply(
                &r,
                "BAT0",
                &[
                    ("type", "Battery\n"),
                    ("present", "1"),
                    ("capacity", "80"),
                    ("status", "Discharging\n"),
                    ("current_now", "1500000"),
                    ("energy_full", "40000000"),
                    ("energy_full_design", "45000000"),
                    ("time_to_empty_now", "3600"),
                    ("cycle_count", "100"),
                ],
            );
            supply(&r, "AC", &[("type", "Mains"), ("online", "0")]);
            let b = read_battery(&r).unwrap();
            assert!(!b.charging && !b.plugged && !b.on_ac);
            assert_eq!(b.amperage_ma, Some(-1500));
            assert_eq!(b.minutes, Some(60));
            assert_eq!(b.cycles, Some(100));
            assert!((b.health.unwrap() - 88.89).abs() < 0.01, "{:?}", b.health);
        }

        #[test]
        fn charging_pack_on_adapter_reads_positive_amps_and_time_to_full() {
            let r = root("charge");
            supply(
                &r,
                "BAT0",
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "50"),
                    ("status", "Charging"),
                    ("current_now", "2000000"),
                    ("time_to_full_now", "1800"),
                ],
            );
            supply(&r, "ADP1", &[("type", "Mains"), ("online", "1")]);
            let b = read_battery(&r).unwrap();
            assert!(b.charging && b.plugged && b.on_ac);
            assert_eq!(b.amperage_ma, Some(2000));
            assert_eq!(b.minutes, Some(30));
        }

        #[test]
        fn charge_only_pack_has_health_but_no_voltage_guess() {
            let r = root("chargeonly");
            supply(
                &r,
                "BAT0",
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "70"),
                    ("status", "Not charging"),
                    ("charge_full", "3000000"),
                    ("charge_full_design", "4000000"),
                    ("voltage_min_design", "9000000"),
                ],
            );
            let b = read_battery(&r).unwrap();
            assert_eq!(b.health, Some(75.0));
            assert_eq!(b.design_mah, Some(4000));
            assert_eq!(b.design_mv, None);
        }

        #[test]
        fn three_cell_pack_design_voltage_is_energy_over_charge() {
            let r = root("voltage");
            supply(
                &r,
                "BAT0",
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "100"),
                    ("status", "Full"),
                    ("energy_full", "45600000"),
                    ("energy_full_design", "45600000"),
                    ("charge_full", "4000000"),
                    ("charge_full_design", "4000000"),
                    ("voltage_min_design", "9000000"),
                ],
            );
            let b = read_battery(&r).unwrap();
            assert_eq!(b.design_mv, Some(11400));
            assert!(b.full && b.plugged);
        }

        #[test]
        fn two_packs_report_one_combined_percentage() {
            let r = root("two-packs");
            supply(
                &r,
                "BAT0",
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "50"),
                    ("status", "Discharging"),
                    ("energy_now", "30000000"),
                    ("energy_full", "60000000"),
                    ("energy_full_design", "60000000"),
                ],
            );
            supply(
                &r,
                "BAT1",
                &[
                    ("type", "Battery"),
                    ("present", "1"),
                    ("capacity", "12"),
                    ("status", "Discharging"),
                    ("energy_now", "5000000"),
                    ("energy_full", "40000000"),
                    ("energy_full_design", "40000000"),
                ],
            );
            // A pack reporting present 0 must not count towards the total.
            supply(
                &r,
                "BAT2",
                &[("type", "Battery"), ("present", "0"), ("capacity", "99"), ("energy_now", "90000000"), ("energy_full", "90000000")],
            );
            let b = read_battery(&r).unwrap();
            // (30 + 5) / (60 + 40) = 35 %, not the first pack's 50 %.
            assert_eq!(b.percent, 35.0);
            // The single-value fields still come from the first pack.
            assert_eq!(b.health, Some(100.0));
        }

        #[test]
        fn desktop_without_a_battery_reads_none() {
            let r = root("desktop");
            supply(&r, "AC", &[("type", "Mains"), ("online", "1")]);
            supply(&r, "BAT0", &[("type", "Battery"), ("present", "0"), ("capacity", "0")]);
            assert!(read_battery(&r).is_none());
        }

        #[test]
        fn unreadable_status_is_not_reported_as_plugged() {
            let r = root("nostatus");
            supply(&r, "BAT0", &[("type", "Battery"), ("present", "1"), ("capacity", "60")]);
            let b = read_battery(&r).unwrap();
            assert!(!b.plugged && !b.on_ac && !b.charging);
        }
    }
}

/// The battery wear figures Windows reports (`root\wmi` and `Win32_Battery`): parsed from the one
/// line the PowerShell query prints. Empty or zero fields are missing, never zero.
#[cfg(any(windows, test))]
mod wear {
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Wear {
        pub design_mah: Option<u32>,
        pub design_mv: Option<u32>,
        pub health: Option<f32>,
        pub cycles: Option<u32>,
    }

    /// `design|full|cycles|voltage`. The classes report energy in mWh; mAh is that over the volts.
    pub fn parse(line: &str) -> Option<Wear> {
        let f: Vec<&str> = line.trim().split('|').map(str::trim).collect();
        if f.len() != 4 {
            return None;
        }
        let num = |s: &str| s.parse::<u32>().ok().filter(|v| *v > 0);
        let design_mwh = num(f[0]);
        let full_mwh = num(f[1]);
        let mv = num(f[3]);
        Some(Wear {
            design_mah: design_mwh.zip(mv).map(|(mwh, mv)| mwh * 1000 / mv),
            design_mv: mv,
            health: design_mwh.zip(full_mwh).map(|(d, full)| full as f32 / d as f32 * 100.0),
            cycles: num(f[2]),
        })
    }

    #[cfg(test)]
    mod tests {
        use super::parse;

        #[test]
        fn a_full_report_gives_mah_health_and_cycles() {
            let w = parse("50000|42500|180|11400\n").unwrap();
            assert_eq!(w.design_mah, Some(4385));
            assert_eq!(w.design_mv, Some(11400));
            assert!((w.health.unwrap() - 85.0).abs() < 0.01, "{:?}", w.health);
            assert_eq!(w.cycles, Some(180));
        }

        #[test]
        fn missing_fields_stay_none_and_are_never_zero() {
            let w = parse("||0|").unwrap();
            assert_eq!(w.design_mah, None);
            assert_eq!(w.design_mv, None);
            assert_eq!(w.health, None);
            assert_eq!(w.cycles, None);
            // Design and voltage known but no full-charge figure: mAh yes, health no.
            let w = parse("50000|||11400").unwrap();
            assert_eq!(w.design_mah, Some(4385));
            assert_eq!(w.health, None);
        }

        #[test]
        fn a_line_of_the_wrong_shape_is_no_report() {
            assert!(parse("").is_none());
            assert!(parse("50000|42500|180").is_none());
            assert!(parse("Get-CimInstance : Access denied").is_none());
        }
    }
}

#[cfg(windows)]
mod win {
    use crate::iokit::Battery;
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    /// `BatteryFlag` bits and the sentinels Windows uses for "unknown" / "no battery".
    const FLAG_NO_BATTERY: u8 = 128;
    const FLAG_CHARGING: u8 = 8;
    const UNKNOWN_U8: u8 = 255;
    const UNKNOWN_TIME: u32 = u32::MAX;

    pub fn battery() -> Option<Battery> {
        // SAFETY: GetSystemPowerStatus writes into the zeroed struct we pass.
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return None;
        }
        if s.BatteryFlag & FLAG_NO_BATTERY != 0 || s.BatteryFlag == UNKNOWN_U8 || s.BatteryLifePercent == UNKNOWN_U8 {
            return None;
        }
        let percent = f32::from(s.BatteryLifePercent.min(100));
        let plugged = s.ACLineStatus == 1;
        let charging = s.BatteryFlag & FLAG_CHARGING != 0;
        let minutes = (s.BatteryLifeTime != UNKNOWN_TIME).then_some(s.BatteryLifeTime / 60);
        let wear = wear_figures();
        Some(Battery {
            percent,
            charging,
            plugged,
            full: plugged && !charging && percent >= 99.5,
            minutes,
            on_ac: plugged,
            design_mah: wear.design_mah,
            design_mv: wear.design_mv,
            health: wear.health,
            cycles: wear.cycles,
            ..Battery::default()
        })
    }

    /// The wear figures, read by PowerShell on a background thread once per launch. Until it
    /// answers (and when it never does) every field is None, so nothing shows a made-up zero.
    fn wear_figures() -> super::wear::Wear {
        use std::sync::{Mutex, Once};
        static STARTED: Once = Once::new();
        static READ: Mutex<Option<super::wear::Wear>> = Mutex::new(None);
        STARTED.call_once(|| {
            std::thread::spawn(|| {
                let w = query_wear().unwrap_or_default();
                *READ.lock().unwrap_or_else(|e| e.into_inner()) = Some(w);
            });
        });
        READ.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
    }

    /// One PowerShell run: the three `root\wmi` battery classes plus `Win32_Battery` for the
    /// voltage. The script prints one `design|full|cycles|voltage` line; empty fields stay empty.
    fn query_wear() -> Option<super::wear::Wear> {
        use std::os::windows::process::CommandExt;
        const SCRIPT: &str = "$s = Get-CimInstance -Namespace root\\wmi -ClassName BatteryStaticData -ErrorAction SilentlyContinue | Select-Object -First 1; \
            $f = Get-CimInstance -Namespace root\\wmi -ClassName BatteryFullChargedCapacity -ErrorAction SilentlyContinue | Select-Object -First 1; \
            $c = Get-CimInstance -Namespace root\\wmi -ClassName BatteryCycleCount -ErrorAction SilentlyContinue | Select-Object -First 1; \
            $v = Get-CimInstance -ClassName Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1; \
            [string]::Join('|', @($s.DesignedCapacity, $f.FullChargedCapacity, $c.CycleCount, $v.DesignVoltage))";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            // CREATE_NO_WINDOW: the GUI build must not flash a console.
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        super::wear::parse(text.lines().rev().find(|l| !l.trim().is_empty())?)
    }
}

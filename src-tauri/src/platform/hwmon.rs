//! Linux hardware monitor readers: fan speeds and temperatures from `/sys/class/hwmon`.
//!
//! Each chip folder has a `name` file (`coretemp`, `k10temp`, `nct6775`...) and `tempN_input` (in
//! millidegrees), `tempN_label`, `fanN_input` (rpm) and optional `fanN_min` / `fanN_max` files.
//! sysinfo reads the temperatures too; this reader is where the fans come from.

use crate::stats::{Fan, Temp};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// What one hwmon root holds right now: temperatures named `chip label`, and fans.
#[derive(Debug, Default)]
pub struct Hwmon {
    pub temps: Vec<Temp>,
    pub fans: Vec<Fan>,
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn number(dir: &Path, file: &str) -> Option<f32> {
    text(&dir.join(file))?.parse().ok()
}

/// Reads every chip under `root` (normally `/sys/class/hwmon`). Unreadable or unparsable files are
/// skipped, and a missing root reads as nothing.
pub fn read_hwmon(root: &Path) -> Hwmon {
    let mut out = Hwmon::default();
    let Ok(entries) = fs::read_dir(root) else {
        return out;
    };
    let mut chips: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    chips.sort();
    for dir in chips {
        let chip = text(&dir.join("name")).unwrap_or_else(|| dir.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let Ok(files) = fs::read_dir(&dir) else {
            continue;
        };
        let mut names: Vec<String> = files.flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
        names.sort();
        for file in names {
            if let Some(id) = file.strip_prefix("temp").and_then(|r| r.strip_suffix("_input")) {
                let Some(milli) = number(&dir, &file).filter(|v| *v > 0.0) else { continue };
                let label = text(&dir.join(format!("temp{id}_label"))).unwrap_or_else(|| format!("temp{id}"));
                out.temps.push(Temp { label: format!("{chip} {label}"), c: milli / 1000.0 });
            } else if let Some(id) = file.strip_prefix("fan").and_then(|r| r.strip_suffix("_input")) {
                let Some(rpm) = number(&dir, &file) else { continue };
                let min = number(&dir, &format!("fan{id}_min")).unwrap_or(0.0);
                let max = number(&dir, &format!("fan{id}_max")).unwrap_or(0.0);
                out.fans.push(Fan { rpm, min, max });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::read_hwmon;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    /// One hwmon chip folder: each `(file, value)` pair becomes a file.
    fn chip(root: &Path, dir: &str, files: &[(&str, &str)]) {
        let d = root.join(dir);
        fs::create_dir_all(&d).unwrap();
        for (file, value) in files {
            fs::write(d.join(file), value).unwrap();
        }
    }

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("topframe-hwmon-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_temperatures_and_fans_from_each_chip() {
        let r = root("chips");
        chip(
            &r,
            "hwmon0",
            &[
                ("name", "coretemp\n"),
                ("temp1_input", "45000\n"),
                ("temp1_label", "Package id 0\n"),
                ("temp2_input", "0\n"),
                ("temp3_input", "not a number\n"),
            ],
        );
        chip(
            &r,
            "hwmon1",
            &[("name", "nct6775\n"), ("fan1_input", "1200\n"), ("fan1_min", "0\n"), ("fan1_max", "5000\n"), ("fan2_input", "900\n")],
        );
        chip(&r, "hwmon2", &[("name", "nvme\n"), ("temp1_input", "38500\n")]);
        // A chip folder with no name file is still read, under its folder name.
        chip(&r, "hwmon3", &[("fan1_input", "300\n")]);

        let h = read_hwmon(&r);
        let temps: Vec<(&str, f32)> = h.temps.iter().map(|t| (t.label.as_str(), t.c)).collect();
        assert_eq!(temps, [("coretemp Package id 0", 45.0), ("nvme temp1", 38.5)]);
        let fans: Vec<(f32, f32, f32)> = h.fans.iter().map(|f| (f.rpm, f.min, f.max)).collect();
        assert_eq!(fans, [(1200.0, 0.0, 5000.0), (900.0, 0.0, 0.0), (300.0, 0.0, 0.0)]);
    }

    #[test]
    fn a_missing_root_reads_nothing() {
        let h = read_hwmon(&std::env::temp_dir().join("topframe-hwmon-no-such-root"));
        assert!(h.temps.is_empty() && h.fans.is_empty());
    }
}

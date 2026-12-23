//! What starts at login (#508): a read-only list of the user's login items and the launch agents
//! and daemons on disk. Nothing here changes an item; removing one stays in System Settings.
//! Read on demand only, never on the sampling tick, and without the root helper.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    /// The plist (launch agents and daemons) or the app (login items).
    pub path: String,
    /// "Login item", "Launch agent (you)", "Launch agent (all users)" or "Launch daemon".
    pub kind: &'static str,
    /// The program it runs, when the plist names one.
    pub program: Option<String>,
    pub enabled: bool,
    /// Top Frame's own entry: listed, but never offered for removal.
    pub own: bool,
}

/// Labels of Top Frame's own launch agent, current and from before the rename.
const OWN_LABELS: [&str; 2] = ["TopFrame", "Barwatch"];

fn own(name: &str, path: &str) -> bool {
    OWN_LABELS.contains(&name) || path.contains("/Top Frame.app") || path.contains("/Barwatch.app")
}

/// One launch agent or daemon from its plist as JSON (`plutil -convert json`). `disabled` holds the
/// labels launchd reports as disabled for this user.
pub fn parse_plist(json: &str, path: &str, kind: &'static str, disabled: &[String]) -> Option<Item> {
    let v: Value = serde_json::from_str(json).ok()?;
    let label = v["Label"].as_str()?.to_string();
    let program = v["Program"].as_str().or_else(|| v["ProgramArguments"][0].as_str()).map(String::from);
    let enabled = v["Disabled"].as_bool() != Some(true) && !disabled.contains(&label);
    Some(Item {
        own: own(&label, path) || program.as_deref().is_some_and(|p| own("", p)),
        name: label,
        path: path.into(),
        kind,
        program,
        enabled,
    })
}

/// Labels from `launchctl print-disabled gui/<uid>`: lines such as `"com.example.agent" => disabled`
/// (older macOS: `=> true`).
pub fn parse_disabled(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let (label, state) = l.trim().split_once("=>")?;
            matches!(state.trim(), "disabled" | "true").then(|| label.trim().trim_matches('"').to_string())
        })
        .collect()
}

/// Login items from System Events: one `name|path` pair per line.
pub fn parse_login_items(out: &str) -> Vec<Item> {
    out.lines()
        .filter_map(|l| {
            let (name, path) = l.split_once('|')?;
            let (name, path) = (name.trim(), path.trim());
            (!name.is_empty()).then(|| Item {
                own: own(name, path) || name == "Top Frame",
                name: name.into(),
                path: path.into(),
                kind: "Login item",
                program: None,
                enabled: true,
            })
        })
        .collect()
}

/// Launch agents (yours and all users') and launch daemons, read from their folders.
#[cfg(target_os = "macos")]
pub fn launch_items() -> Vec<Item> {
    use crate::tools::run_timeout;
    let uid = crate::platform::proc::current_uid();
    let disabled_in =
        |domain: &str| run_timeout("/bin/launchctl", &["print-disabled", domain], 5).map(|o| parse_disabled(&o)).unwrap_or_default();
    // Agents are switched off per user, daemons for the whole Mac.
    let (user, system) = (disabled_in(&format!("gui/{uid}")), disabled_in("system"));
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let mut dirs: Vec<(std::path::PathBuf, &'static str, &[String])> = vec![];
    if let Some(h) = home {
        dirs.push((h.join("Library/LaunchAgents"), "Launch agent (you)", &user));
    }
    dirs.push(("/Library/LaunchAgents".into(), "Launch agent (all users)", &user));
    dirs.push(("/Library/LaunchDaemons".into(), "Launch daemon", &system));
    let mut out = vec![];
    for (dir, kind, disabled) in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "plist")).collect();
        paths.sort();
        for p in paths {
            let Some(path) = p.to_str() else { continue };
            let item = run_timeout("/usr/bin/plutil", &["-convert", "json", "-o", "-", path], 5)
                .and_then(|j| parse_plist(&j, path, kind, disabled));
            out.push(item.unwrap_or_else(|| Item {
                name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                path: path.into(),
                kind,
                program: None,
                enabled: true,
                own: false,
            }));
        }
    }
    out
}

/// The user's login items. Asks System Events, so the first call shows macOS's Automation prompt;
/// that is why it runs only when the user asks for login items.
#[cfg(target_os = "macos")]
pub fn login_items() -> Result<Vec<Item>, String> {
    let script = r#"set out to ""
tell application "System Events"
  repeat with i in login items
    set out to out & (name of i) & "|" & (POSIX path of (path of i as text)) & linefeed
  end repeat
end tell
return out"#;
    let r = crate::tools::run_ran("/usr/bin/osascript", &["-e", script], 20).ok_or("System Events did not answer")?;
    if r.code != Some(0) {
        return Err(if r.stderr.contains("-1743") {
            "Top Frame may not ask System Events: allow it in System Settings › Privacy & Security › Automation".into()
        } else {
            format!("could not read login items: {}", r.stderr.trim())
        });
    }
    Ok(parse_login_items(&r.stdout))
}

#[cfg(not(target_os = "macos"))]
pub fn launch_items() -> Vec<Item> {
    vec![]
}

#[cfg(not(target_os = "macos"))]
pub fn login_items() -> Result<Vec<Item>, String> {
    Err("login items are listed on macOS only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_agents_read_label_program_and_state() {
        let json = r#"{"Label":"com.example.agent","ProgramArguments":["/usr/local/bin/agent","--run"]}"#;
        let item = parse_plist(json, "/Users/me/Library/LaunchAgents/com.example.agent.plist", "Launch agent (you)", &[]).unwrap();
        assert_eq!(item.program.as_deref(), Some("/usr/local/bin/agent"));
        assert!(item.enabled && !item.own);
        let off = parse_plist(json, "x.plist", "Launch agent (you)", &["com.example.agent".into()]).unwrap();
        assert!(!off.enabled, "launchd's disabled list wins");
        let own = parse_plist(
            r#"{"Label":"TopFrame","Program":"/Applications/Top Frame.app/Contents/MacOS/barwatch"}"#,
            "t.plist",
            "Launch agent (you)",
            &[],
        );
        assert!(own.unwrap().own);
        assert!(parse_plist(r#"{"Disabled":true}"#, "x", "Launch daemon", &[]).is_none(), "no label, no item");
    }

    #[test]
    fn disabled_labels_parse_both_formats() {
        let out = "disabled services = {\n\t\"com.a\" => disabled\n\t\"com.b\" => enabled\n\t\"com.c\" => true\n}\n";
        assert_eq!(parse_disabled(out), vec!["com.a".to_string(), "com.c".to_string()]);
    }

    #[test]
    #[ignore = "reads this Mac's launch agents"]
    #[cfg(target_os = "macos")]
    fn reads_this_macs_launch_agents() {
        let items = launch_items();
        eprintln!(
            "{} items, {} own, {} disabled",
            items.len(),
            items.iter().filter(|i| i.own).count(),
            items.iter().filter(|i| !i.enabled).count()
        );
        assert!(items.iter().all(|i| !i.name.is_empty()));
    }

    #[test]
    fn login_items_mark_our_own() {
        let items = parse_login_items("Top Frame|/Applications/Top Frame.app/\nDropbox|/Applications/Dropbox.app/\n\n");
        assert_eq!(items.len(), 2);
        assert!(items[0].own && !items[1].own);
    }
}

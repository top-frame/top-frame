// Top Frame: hide menu bar icons, watch your network, monitor your Mac. One tiny Rust/Tauri app.
//
// Three modes of one binary: the tray process (default, no web view), the short-lived UI
// process (`--ui popover|settings`) that shows the dashboard or the settings, and a tiny
// command line client (`topframe toggle`, `topframe timer 25`, ...) that talks to the tray
// process.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod agents;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/agents.rs"]
mod agents;
mod alerts;
mod app;
mod audio;
mod axbar;
mod bar;
mod battins;
mod btbatt;
mod calibration;
mod charge;
mod clipboard;
mod countdown;
mod cycles;
mod dns;
#[cfg(target_os = "macos")]
mod dock;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/dock.rs"]
mod dock;
mod dvr;
mod energy;
#[cfg(target_os = "macos")]
mod extras;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/extras.rs"]
mod extras;
mod fmt;
mod hide;
mod history;
mod hotspot;
mod insights;
#[cfg(target_os = "macos")]
mod iokit;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/iokit.rs"]
mod iokit;
mod itemmenu;
mod layouts;
#[cfg(target_os = "macos")]
mod lid;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/lid.rs"]
mod lid;
mod liveact;
#[cfg(target_os = "macos")]
mod mach;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/mach.rs"]
mod mach;
mod mcp;
mod modes;
mod moments;
mod mouse;
#[cfg(target_os = "macos")]
mod netapps;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/netapps.rs"]
mod netapps;
mod nethist;
mod netmon;
mod network_tools;
mod personal;
mod ping;
mod plan;
mod platform;
mod plugins;
mod profiles;
mod rpc;
mod rules;
mod schedule;
mod scratchpad;
#[cfg(target_os = "macos")]
mod sensors;
mod settings;
mod startup;
mod stats;
mod switches;
#[cfg(target_os = "macos")]
mod system;
#[cfg(not(target_os = "macos"))]
#[path = "platform/stubs/system.rs"]
mod system;
mod timeline;
mod timemachine;
mod tools;
mod ui;
mod vpn;
mod weather;
mod webhook;
mod when;
mod widget;
mod wifi;

/// The one embedded copy of the app assets, shared by every mode.
pub fn context() -> tauri::Context {
    tauri::generate_context!()
}

const HELP: &str = "\
Top Frame: hide menu bar icons, watch your network, monitor your Mac.

Usage: topframe [COMMAND]

  (no command)        start the menu bar app
  toggle              reveal hidden icons, or hide them again
  hide | reveal       hide icons, or reveal the Hidden section
  reveal-all          reveal everything, including Always Hidden
  reveal-always       reveal only what is Always Hidden, or hide it again
  show-icon <icon>    bring one hidden icon back for a few seconds
  open-icon <icon>    open an icon's menu, hidden or not (needs Accessibility)
  notification-center open Notification Center, also while the clock is hidden
  icons               print the icons on the menu bar from left to right
  open | settings     open the dashboard or the settings window
  pause | resume      stop or restart monitoring
  awake [on|off|min]  keep the Mac awake, for <min> minutes or until stopped
  powerbank [on|off]  power bank mode: charge a phone from the Mac in a bag — stays awake
                      with the lid closed, screen off, stops before the battery is drained
                      or the Mac gets too hot
  helper install      (re)install the root power helper (one password); needed to pick up
                      Low Power Mode support after an update
  timer [minutes|stop|status|pause|resume]
                      start for 1-1440 minutes, stop with no argument or `stop`,
                      read the seconds left with `status`, or pause and resume it
  pomodoro [work [break [rounds]]] | off
                      focus rounds with breaks in minutes (default 25 / 5 / 4)
  search <text>       open the dashboard's menu bar app finder with the text typed in
  separator add|remove [after|before <item>]
                      add or remove a menu bar separator, at the end or next to
                      one of your items such as cpu
  reveal-on hover|click [on|off]
                      whether hovering the menu bar, or a click on its empty space,
                      brings hidden icons back
  lid [on|off|min]    arm the lid action (power off on lid close), for <min> minutes,
                      or: lid skip | cancel | status | preview | report | test [seconds]
  schedule [HH:MM|on|off|cancel|postpone [min]|skip|status]
                      shut down or restart at a clock time, every day by default;
                      `schedule 23:30 restart` sets the time and action; `postpone`
                      moves a running countdown 10 minutes (or <min>) later
  charge [80-100|off|full]
                      battery charge limit (macOS 26.4+): stop charging at that level,
                      switch it off, or charge to 100% once; no argument shows it
  layout [set JSON|FILE]
                      print the Hide sections as JSON, or set them (Dimble's layout actions)
  move <app> visible|hidden|always-hidden|forget
                      put a menu bar app's icon in that section
  move <icon> before|after <icon>
                      put a real icon next to another one, like a ⌘-drag
                      (needs Accessibility); macOS's own are called wifi,
                      battery, sound, bluetooth, clock ...
  update              install the latest release now (also automatic)
  theme install ID|URL  apply a built-in or validated color theme
  folder [list|cycle|open NAME]  inspect or open a menu bar folder
  snapshot [list|save NAME|restore NAME|delete NAME]
                      manage menu bar layout snapshots
  snapshot use NAME|auto|status
                      switch to a layout without changing your settings, go
                      back to the automatic choice, or show the one in use
  doctor              inspect live sampler and config diagnostics
  plugin [list|install SOURCE|enable ID|disable ID|run ID|remove ID]
                      manage sandboxed local plugins; SOURCE is an app code
                      like `kiosk` (writes the bridge locally, nothing is
                      downloaded), a folder, plugin JSON, or gallery:ID
  status              print the current state as JSON
  mode [name|off|status|list]
                      inspect or select a runtime mode
  rules               print the automation rules (with their conditions) as JSON
  webhooks            print the configured outgoing webhooks as JSON (never the secrets)
  bar-rects           print where each menu bar item is placed
  plugin-rects        print where each plugin's menu bar item is placed
  dvr [minutes]       read local DVR samples
  mcp [token | --socket PATH]
                      serve local MCP over stdio or a private socket
  stats               print CPU, memory, disk, network, battery and ping as plain text
  insights            print the system insight pack (disk forecast, SMART, thermal, leaks,
                      crashes, listening ports) as JSON; needs it switched on in Settings
  battery-insights    print the battery insight pack (charger, charge graph, sleep, overnight,
                      aging forecast) as JSON
  platform            print what this build can do on this operating system
  guide               print how to make your own app show up in the menu bar
  quit                quit the menu bar app

Also: topframe://toggle, topframe://reveal-all, topframe://timer?minutes=25,
      topframe://move?icon=Tailscale&to=hidden ...
";

const COMMANDS: &[&str] = &[
    "toggle",
    "hide",
    "reveal",
    "show",
    "reveal-all",
    "show-all",
    "reveal-always",
    "show-icon",
    "open-icon",
    "notification-center",
    "icons",
    "reveal-on",
    "open",
    "dashboard",
    "settings",
    "pause",
    "resume",
    "awake",
    "powerbank",
    "helper",
    "timer",
    "pomodoro",
    "search",
    "separator",
    "add-separator",
    "remove-separator",
    "lid",
    "schedule",
    "charge",
    "layout",
    "move",
    "update",
    "status",
    "plugin",
    "folder",
    "theme",
    "snapshot",
    "doctor",
    "mode",
    "rules",
    "webhooks",
    "bar-rects",
    "plugin-rects",
    "dvr",
    "stats",
    "insights",
    "battery-insights",
    "platform",
    "guide",
    "quit",
    "help",
    "version",
];

use serde_json::Value;

/// True for the commands answered by the tray process, rather than starting a fresh app.
fn is_cli_command(cmd: &str) -> bool {
    COMMANDS.contains(&cmd)
}

/// A first word that is neither a flag nor a command (`topframe toggel`).
fn is_unknown_command(arg: &str) -> bool {
    !arg.starts_with('-') && !is_cli_command(arg)
}

fn cli(cmd: &str, arg: Option<&str>) -> i32 {
    match cmd {
        "help" => print!("{HELP}"),
        "version" => println!("topframe {}", env!("CARGO_PKG_VERSION")),
        // Answered from the compiled-in contract, so it works even when the app is not running.
        // The developer guide is embedded, so it prints with or without the app running.
        "guide" => print!("{}", include_str!("../../docs/MAKING-YOUR-APP-COMPATIBLE.md")),
        "platform" => {
            let caps = platform::capabilities();
            println!("{}", caps.summary());
            println!();
            println!("{}", serde_json::to_string_pretty(&caps).unwrap_or_default());
        }
        action => {
            let arg = match (action, arg) {
                ("awake", None) => "toggle",
                ("lid" | "charge", None) => "status",
                (_, a) => a.unwrap_or(""),
            };
            match rpc::call_blocking("cli", serde_json::json!({ "action": action, "arg": arg })) {
                Ok(Value::String(s)) if action == "stats" => println!("{s}"),
                Ok(v) => println!("{v}"),
                Err(e) => {
                    eprintln!("topframe: {e}");
                    return 1;
                }
            }
        }
    }
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--ui") => {
            let kind = args.get(2).map_or("popover", String::as_str);
            let flag = |name: &str| args.iter().position(|a| a == name).and_then(|j| args.get(j + 1)).map(String::as_str);
            let anchor = flag("--anchor").and_then(ui::parse_anchor);
            let keep = flag("--keep").and_then(|s| s.parse().ok()).unwrap_or(0);
            ui::run_child(kind, anchor, args.iter().any(|a| a == "--welcome"), flag("--focus"), keep);
        }
        Some("--lidpage") => ui::run_lidpage(
            args.get(2).map_or("", String::as_str),
            args.get(3).and_then(|s| s.parse().ok()).unwrap_or(25).clamp(1, 300),
            args.get(4).map_or("preview", String::as_str),
        ),
        #[cfg(target_os = "macos")]
        Some("--charge") => std::process::exit(charge::child_main(&args[2..])),
        Some("mcp") => {
            if let Err(e) = mcp::run(&args[2..]) {
                eprintln!("topframe mcp: {e}");
                std::process::exit(1);
            }
        }
        #[cfg(windows)]
        Some("--keep-awake") => platform::power::run_keep_awake(&args[2..]),
        Some("--help" | "-h") => print!("{HELP}"),
        Some("--version" | "-V") => println!("topframe {}", env!("CARGO_PKG_VERSION")),
        Some(cmd) if is_cli_command(cmd) => {
            #[cfg(windows)]
            platform::proc::attach_console();
            std::process::exit(cli(cmd, (args.len() > 2).then(|| args[2..].join(" ")).as_deref()))
        }
        // A mistyped command must not quietly start the menu bar app.
        Some(cmd) if is_unknown_command(cmd) => {
            eprintln!("topframe: unknown command '{cmd}'\nRun `topframe help` for the list of commands.");
            std::process::exit(1);
        }
        _ => {
            // macOS 27: the status items of an app started by LaunchServices ("open -a", Finder,
            // Spotlight) never get a slot on the menu bar — they sit off-screen at 66×0 for good,
            // even when re-created later — while the same binary started by launchd (the login
            // item) or as a child process places them normally. So start again as our own child,
            // without the LaunchServices variables, and let this process go.
            // shortcut: a `topframe://` link that starts the app cold dies with this process;
            // upgrade by handing RunEvent::Opened URLs to the child.
            #[cfg(target_os = "macos")]
            if std::env::var("XPC_SERVICE_NAME").is_ok_and(|v| v.starts_with("application."))
                && std::env::var_os("TOPFRAME_RESPAWNED").is_none()
            {
                if let Ok(exe) = std::env::current_exe() {
                    let spawned = std::process::Command::new(exe)
                        .args(&args[1..])
                        .env_remove("XPC_SERVICE_NAME")
                        .env_remove("__CFBundleIdentifier")
                        .env_remove("LaunchInstanceID")
                        .env("TOPFRAME_RESPAWNED", "1")
                        .spawn();
                    if spawned.is_ok() {
                        return;
                    }
                }
            }
            // Undo a crash between the two renames of an update, if this copy still knows its bundle.
            if let Some(bundle) = tools::own_bundle() {
                tools::restore_interrupted_update(&bundle);
            }
            app::run()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_automation_commands_run_in_cli_mode() {
        for cmd in ["pomodoro", "search", "separator", "add-separator", "remove-separator"] {
            assert!(is_cli_command(cmd), "{cmd} must not fall through to the menu bar app");
        }
        assert!(!is_cli_command("not-a-command"));
        assert!(!is_cli_command("mcp"), "mcp is handled by its own mode before the command table");
    }

    #[test]
    fn shortcuts_actions_use_commands_that_exist() {
        let swift = include_str!("../actions/Actions.swift");
        assert_eq!(swift.matches(": AppIntent {").count(), 13, "README, CHANGELOG and the website say how many there are");
        // Every word in quotes on a line that asks the app, up to its first argument.
        let asked: Vec<&str> = swift
            .lines()
            .filter_map(|l| l.split_once("topframe(").map(|(_, call)| call))
            .flat_map(|call| call.split(',').next().unwrap_or_default().split('"').skip(1).step_by(2))
            .collect();
        assert_eq!(asked.len(), 14, "one each, and two for Show Hidden Icons: {asked:?}");
        for action in asked {
            assert!(is_cli_command(action), "{action} is not a command");
        }
    }

    #[test]
    fn mistyped_commands_are_not_app_launches() {
        assert!(is_unknown_command("toggel"));
        assert!(!is_unknown_command("toggle"));
        assert!(!is_unknown_command("--ui"), "flags keep their existing handling");
    }

    #[test]
    fn help_lists_the_documented_commands() {
        for cmd in ["pomodoro", "search", "separator"] {
            assert!(HELP.contains(cmd), "help is missing {cmd}");
        }
    }
}

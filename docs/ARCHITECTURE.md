# Architecture

Top Frame is one binary that runs in three modes.

```
                 ┌────────────────────────────── tray process (default) ──────────────────────────────┐
 menu bar  ◄──── │ status items (bar.rs, widget.rs)   sampler thread (stats.rs, mach.rs, iokit.rs ...) │
 items           │ native menu                         ping / DNS / captive tasks on 2 tokio workers   │
                 │ hide (hide.rs, mouse.rs)            alerts, timer, keep-awake, outage log           │
                 │ rpc server on a Unix socket  ◄──────────────────────────────────┐                   │
                 └──────────────────────────────────────────────────────────────────┼───────────────────┘
                                                                                    │ JSON, one line per request
        topframe toggle / timer 25 / status ... (command line mode) ────────────────┤
        topframe --ui popover|settings (UI process, short-lived, owns the WebKit view) ─┘
```

## Why two processes

A WKWebView costs tens of megabytes and, once created, leaves framework state behind that never goes back to the OS. Measured with the web view inside the tray process: 21 MB idle, 37 MB after the first dashboard open and it stayed there, and two WebKit helper processes lingered. So the tray process never creates a web view. `ui::open` starts `topframe --ui popover` (the `topframe` executable) (or `settings`); that process builds one Tauri window, talks to the tray process over the socket, and exits when the window closes (a blur closes the popover). The tray process learns about it from a waiter thread, switches the sampler to detail mode while a UI process exists and trims the heap afterwards.

Starting that process takes most of the time an open needs. So on macOS it starts once the pointer has rested on a status item for 70 ms, or at the press of the button (`ui::pointer_on`, `--warm`): the page loads and draws out of sight, without taking the keyboard, reports `ui_ready` and rests. The click then wakes it with `SIGUSR1`, the same way as a dashboard kept after closing. A click that comes earlier waits in `ui_req` until `ui_ready` collects it. Without a click the process ends after 8 seconds. Nothing starts early when `ui_keep_s` is 0 (also in the power-saving modes) or in power bank mode.

The settings window starts the same way while the pointer rests on the dashboard's Settings button (`settings_soon`, macOS and Linux). It asks `settings_wait` for the click, which answers with the section to open on, or with nothing after 8 seconds, and then the process ends.

## Sampling

One thread (`bw-sampler`) wakes every `bar_interval_s` seconds (1 s while a UI process or the timer is running) and builds an `Arc<Snapshot>`:

- CPU split from Mach tick counters, memory breakdown from `host_statistics64`, GPU / disks / network / sensors from `sysinfo` with selective refresh kinds, battery and Bluetooth from the IORegistry (`iokit.rs`), Wi-Fi from CoreWLAN.
- History is a handful of 90-sample ring buffers. The process table exists only while the Processes tab is open.
- Network totals for today are persisted every five minutes; the outage log whenever an outage opens or closes.

Ping, DNS probing, captive-portal checks and the public-IP lookup are async tasks on a two-worker tokio runtime (`ping.rs`). ICMP uses unprivileged datagram sockets, so no root and no helper tool.

## Status items

`bar.rs` creates one `TrayIcon` per module (newest item is leftmost on macOS, so they are created last to first). A face is a native title plus a 36 px template image drawn in `widget.rs`. The image is sent to macOS only when its pixels changed (measured cost of one status item update: about 7 ms of main-thread time, which is the bar's dominant CPU cost). Every item opens the same native menu on a right click, except those with a menu of their own (`itemmenu.rs`: Shortcuts, accounts, and the chevron when it lists the hidden icons).

## Hide

macOS 27 only. There are two ways to hide an icon, because each does what the other cannot:

- **The switch of one app** (`switches.rs`), the one under System Settings › Menu Bar. macOS 27 keeps the list of switches from other apps and does not ask, but an app may read and change it once the user has chosen its folder in an open panel. `switches::ask` opens that panel right at the folder, so it takes one click on Allow (the way Dimble does it). Full Disk Access covers it as well. A switch takes away the icons of the apps in Hidden and Always Hidden and nothing else. macOS keeps these switches in the preferences of Control Center's group (`trackedApplications`); Top Frame changes only `isAllowed` of the apps you picked, through `cfprefsd`, and the menu bar follows at once. The switches outlive the process, so every app switched off is first written to `menu-bar-off.json`, and switched on again when Top Frame quits, also on `SIGTERM`, or when it starts after a crash. macOS forgets the switch of an app it knows by path when that app quits, so `watch_apps` switches a picked app off again when it sees a new process. A switch works on the icons in `menuItemLocations`, not on the app it is named after, and macOS gets those wrong at times: an app that ran elsewhere before it was moved to the Applications folder keeps its old path there, and the icon of an app that another app started takes the place of that app's own. So an icon that is missing is put behind the switch of its app first, and a switch is never used when an icon behind it is to stay. The menu bar ignores a flip that comes together with a new icon, so then the switch goes the wrong way first and the right way 0.7 s later. That also brings back an icon that macOS took from behind a switch while it was off.
- **An allow-list** (`hide.rs`): a private "assessment mode" assertion in `MenuBarClientCore`, loaded with `dlopen`, with every selector checked before a message is sent. While it is held, every icon that is not on the list is gone. Only this can hide macOS's own items, every app that is not in Visible, and an app that shares its switch with one that stays, and it is held for those alone (`needs_list`). macOS ignores the list for icons it knows by the path of their program, which is how it knows many apps outside the Applications folder. So a list is never held just for picked apps when it would take another icon along (`spares_others`): the pick stays visible, and Settings asks for the switches or says why. The same goes for Top Frame itself: run from another folder it would lose CPU, RAM and the rest, so then no list is held at all and Settings offers to move the app (`own_goes`). The first list goes up only once every icon of Top Frame's own is on the bar (`hide_after_placed`). A changed list replaces the old one with an overlap of 0.3 s: letting go of the old one at once shows every hidden icon for half a second. The assertion ends with the process.

Four things change what the rules say, each only while its setting is on:

- `moments.rs` brings Battery and Wi-Fi back while they matter, shows one icon alone for a few seconds, and lets a display show everything (`follow_displays` looks three times a second which display the pointer is on).
- `when.rs` holds the conditions of your own, for icons and for switching layouts and modes. The decisions are pure: `needs` tells the sampler what to read for the conditions in use, `when_tick` hands the readings in, and an answer has to last five seconds before something goes away or the layout changes.
- `liveact.rs` lets go of the allow-list while a Live Activity runs, because macOS draws none as long as a list is held. macOS tells about them only in its log, so `log stream` runs with a narrow filter, and only while a list is wanted.
- `axbar.rs` finds real icons through the Accessibility tree of MenuBarAgent, and clicks them or moves them with a ⌘-drag. It asks for Accessibility the first time it is needed and does nothing until then.

`mouse.rs` adds a global mouse monitor for hover reveal and click-away, only while those options are on.

`scripts/hide-test/run.sh` checks all this with the real app on a real menu bar: small apps with coloured icons stand in for other people's, and screenshots show which ones macOS draws. The `Hide icons` workflow runs it on macOS 27.

## RPC

`rpc.rs` serves `{"v": 1, "cmd": ..., "args": ...}`, one line per request and per answer, on a Unix socket (mode 0600): `$TMPDIR/topframe.sock` on macOS and a UID-scoped `topframe-<uid>.sock` in the temp directory on Linux. `v` is the protocol version, so an app and a dashboard of different releases never misread each other. `app::dispatch` is the single place that implements commands; the UI process, the command line and `topframe://` URLs all go through it. The same socket doubles as the single-instance guard.

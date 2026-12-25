+++
title = "topframe command line reference with examples"
description = "Every topframe command: hide menu bar icons, awake, timer, pomodoro, power bank, lid, schedule, charge limit, status and more, each with an example."
template = "page.html"
[extra]
short = "Command line"
blurb = "Every topframe command, with an example."
h1 = "The topframe command line"
llms_title = "topframe command line reference"
llms_blurb = "every command with an example"
llms_order = 13
+++

`topframe` is the command line client for the menu bar app. Each command sends a request to the running Top Frame and prints its reply, so start the app first. A command that needs no app (`help`, `version`, `guide`, `platform`) works without it. Run `topframe help` for the same list on your Mac.

`topframe` is the command-line tool that comes with Top Frame. It runs the app's features from Terminal, including hiding icons, keep-awake, timers, the power bank mode, the charge limit and status. The program is inside the app. Give it its short name once, then open a new Terminal window:

```
echo "alias topframe='\"/Applications/Top Frame.app/Contents/MacOS/barwatch\"'" >> ~/.zshrc
```

Scripts, Shortcuts and other apps do not know this name. Use the full path `"/Applications/Top Frame.app/Contents/MacOS/barwatch"` there.

## Menu bar icons

- `topframe toggle`: reveal the hidden icons, or hide them again. Example: `$ topframe toggle`. The icons move; the command prints the app's reply.
- `topframe hide`: hide the icons. Example: `$ topframe hide`. The menu bar section is hidden.
- `topframe reveal` (alias `topframe show`): reveal the Hidden section. Example: `$ topframe reveal`.
- `topframe reveal-all` (alias `topframe show-all`): reveal everything, including Always Hidden. Example: `$ topframe reveal-all`.
- `topframe reveal-always`: reveal only what is Always Hidden, or hide it again. Example: `$ topframe reveal-always`.
- `topframe show-icon <icon>`: bring one hidden icon back for a few seconds. Example: `$ topframe show-icon Tailscale`.
- `topframe open-icon <icon>`: open an icon's own menu, hidden or not. Example: `$ topframe open-icon wifi`. Needs Accessibility for Top Frame; without it, the icon only comes back for a few seconds. `topframe://` links cannot do this, so that no web page can click for you.
- `topframe notification-center`: open Notification Center, also while the clock is hidden. Example: `$ topframe notification-center`. Needs Accessibility.
- `topframe icons`: print the icons on the menu bar from left to right, as JSON. Example: `$ topframe icons`. Needs Accessibility.
- `topframe move <icon> before|after <icon>`: put a real icon next to another one, as a ⌘-drag does. Example: `$ topframe move Tailscale after Wi-Fi`. The pointer is busy for a second. Needs Accessibility.
- `topframe move <app> visible|hidden|always-hidden|forget`: put a menu bar app's icon in that section. Example: `$ topframe move Tailscale hidden`. Reply: the app's reply to the move.
- `topframe layout`: print the Hide sections as JSON. Example: `$ topframe layout`. Expected output: a JSON object with `visible`, `hidden` and `always_hidden` lists. `topframe layout set JSON|FILE` sets them.
- `topframe separator add|remove [after|before <item>]` (alias `topframe add-separator` and `topframe remove-separator`): add or remove a menu bar separator, at the end or next to one of your items. Example: `$ topframe separator add after cpu`.
- `topframe reveal-on hover|click [on|off]`: whether hovering the menu bar, or a click on its empty space, brings hidden icons back. Without `on` or `off` it switches. Example: `$ topframe reveal-on hover off`.
- `topframe folder [list|cycle|open NAME]`: inspect or open a menu bar folder. Example: `$ topframe folder list`.
- `topframe snapshot [list|save NAME|restore NAME|delete NAME]`: manage menu bar layout snapshots. Example: `$ topframe snapshot save before-meeting`.
- `topframe snapshot use NAME|auto|status`: switch to a saved layout without changing your settings, let your rules choose again, or print the layout in use. Example: `$ topframe snapshot use Travel`. Expected output: `{"by": "hand", "name": "Travel"}`.

An `<icon>` is an app's name, its bundle id, a short name you gave it, or one of macOS's own: `battery`, `bluetooth` (or `bt`), `clock`, `displays`, `keyboard`, `sound`, `wifi`, `screen mirroring`, `control center`.

## Windows and the dashboard

- `topframe open` (aliases `topframe dashboard`): open the dashboard. Example: `$ topframe open`. The popover window appears under the menu bar.
- `topframe settings`: open the settings window. Example: `$ topframe settings`.
- `topframe search <text>`: open the menu bar app finder with the text typed in. Example: `$ topframe search wifi`.
- `topframe theme install ID|URL`: apply a built-in or validated color theme. Example: `$ topframe theme install ID`, with `ID` replaced by a theme's name. Expected output: the app's reply; an unknown theme is an error.

## Monitoring and state

- `topframe status`: print the current state as JSON. Example: `$ topframe status`. Expected output: one JSON object with the mode, timers and monitoring state.
- `topframe stats`: print CPU, memory, disk, network, battery and ping as plain text. Example: `$ topframe stats`.
- `topframe pause` and `topframe resume`: stop or restart monitoring. Example: `$ topframe pause`.
- `topframe doctor`: inspect the live sampler and the config. Example: `$ topframe doctor`. Expected output: JSON diagnostics, useful when a reading looks stuck.
- `topframe dvr [minutes]`: read the local history of samples. Example: `$ topframe dvr 10`.
- `topframe insights`: print the system insight pack (disk fill forecast, SMART verdict, thermal history, memory leaks, crash digest, listening ports) as JSON. Example: `$ topframe insights`. Needs the insight pack switched on in Settings.
- `topframe battery-insights`: print the battery insight pack (charger, charge-rate graph, sleep/wake, overnight drain, aging forecast) as JSON. Example: `$ topframe battery-insights`.

## Keep awake, timers and modes

- `topframe awake [on|off|min]`: keep the Mac awake, for `<min>` minutes (1 to 1440) or until stopped. With no argument it toggles. Example: `$ topframe awake 90`. Expected output: the app's reply; the Mac then stays awake for that many minutes, or until `topframe awake off`.
- `topframe timer <minutes>`: start a timer for 1 to 1440 minutes. Example: `$ topframe timer 25`. `topframe timer stop` cancels it.
- `topframe pomodoro [work [break [rounds]]]`: focus rounds with breaks, in minutes. The default is 25 / 5 / 4. Example: `$ topframe pomodoro 50 10 3`. `topframe pomodoro off` stops it.
- `topframe powerbank [on|off]`: power bank mode, which keeps the Mac awake with the lid closed and stops before the battery is drained or the Mac gets too hot. Example: `$ topframe powerbank on`.
- `topframe mode [name|off|status|list]`: inspect or select a runtime mode. Example: `$ topframe mode list`. `topframe mode off` turns the current mode off.
- `topframe helper install`: reinstall the root power helper (asks for your password once). Needed to pick up Low Power Mode support after an update. Example: `$ topframe helper install`.

## Lid, schedule and charge limit

- `topframe lid [on|off|min]`: arm the lid action (power off on lid close) for `<min>` minutes. It is off unless you turn it on. Or run `topframe lid skip`, `cancel`, `status`, `preview`, `report` or `test [seconds]`. Example: `$ topframe lid 60`.
- `topframe schedule [HH:MM|on|off|cancel|postpone [min]|skip|status]`: shut down or restart at a clock time, every day by default. Example: `$ topframe schedule 23:30 restart`. `topframe schedule status` reports the schedule.
- `topframe charge [80-100|off|full]`: battery charge limit on macOS 26.4 and later. It stops charging at that level, switches the limit off, or charges to 100% once. Example: `$ topframe charge 80`. With no argument it prints the current limit.

## Plugins, updates and the app

- `topframe plugin [list|install SOURCE|enable ID|disable ID|run ID|remove ID]`: manage sandboxed local plugins. Example: `$ topframe plugin list`. `SOURCE` can be an app code such as `kiosk`, a folder, plugin JSON, or `gallery:ID`.
- `topframe bar-rects`: print where each menu bar item is placed, as JSON. Example: `$ topframe bar-rects`.
- `topframe plugin-rects`: print where each plugin's menu bar item is placed, as JSON. Example: `$ topframe plugin-rects`.
- `topframe update`: install the latest release now. Example: `$ topframe update`. Expected output: a quoted message, `"up to date (VERSION)"` when you already have the latest, or `"updated to TAG, restarting"`.
- `topframe guide`: print how to make your own app show up in the menu bar. Example: `$ topframe guide`. Works without the app running.
- `topframe platform`: print what this build can do on this operating system, as text and JSON. Example: `$ topframe platform`.
- `topframe quit`: quit the menu bar app. Example: `$ topframe quit`.

## Automation and help

- `topframe rules`: print the automation rules and their conditions as JSON. Example: `$ topframe rules`.
- `topframe webhooks`: print the configured outgoing webhooks as JSON. Example: `$ topframe webhooks`. Secrets are never printed.
- `topframe mcp`: serve local MCP over stdio, for an AI agent to call. `topframe mcp token` prints a token; put it in `TOPFRAME_MCP_TOKEN` to let the agent use the tools that change things. Example: `$ topframe mcp token`. [Setting it up with an agent](@/keep-mac-awake-ai-agents.md#also-useful-for-agents).
- `topframe help` (or `topframe --help`): print the command list. Example: `$ topframe help`. Expected output: the usage text.
- `topframe version` (or `topframe --version`): print the version. Example: `$ topframe version`. Expected output: `topframe` followed by the version number.

Links with the same actions also work from a browser or script: `topframe://toggle`, `topframe://reveal-all`, `topframe://timer?minutes=25`, `topframe://move?icon=Tailscale&to=hidden`, `topframe://move?icon=Tailscale&after=Bluetooth`, `topframe://show-icon?icon=Tailscale`, `topframe://add-separator?after=cpu`, `topframe://search?q=wifi`.

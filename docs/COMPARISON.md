# Top Frame vs Bartender, Ice, Hidden Bar, Stats and iStat Menus

A free, open-source Mac menu bar app compared with the apps people use to hide menu bar icons (Bartender, Ice, Hidden Bar, Dimble) and to monitor the system (Stats, iStat Menus). Detailed tables cover Dimble, PingBar, Stats, iStat Menus, Amphetamine and AlDente; Top Frame's icon hiding is still experimental and needs macOS 27, while Bartender's is mature.

Top Frame merges the ideas of three open-source menu bar apps into one small native tool, and adds
keep-awake, a charge limit, a lid action and more. This page is the detailed, feature-by-feature
comparison. The README keeps only the summary.

Legend: ✅ done · 🟡 partly · ❌ not implemented.

## The bundle it replaces

| | Bartender + iStat Menus + Amphetamine + AlDente | Top Frame |
|---|---|---|
| **Cost** | ~$35+ in licences | **Free, GPL-3.0 open source** |
| **Memory** | ~250+ MB across four apps | **About 21 MB idle** |
| **Privacy** | Separate accounts and telemetry settings | **Zero telemetry, no account** |
| **Approach** | Four separate menu bar apps | One app, one menu bar process |

---

## Dimble

| Dimble feature | Top Frame |
| --- | --- |
| Hide and reveal menu bar icons on macOS 27 | ✅ same system mechanism |
| Visible / Hidden / Always hidden sections | ✅ per app |
| Layout editor with app icons and drag and drop | ✅ three sections with app icons; drag, the › button or ← → |
| Reveal: hotkeys ⌥⌘, and ⌃⌥⌘, | ✅ |
| Reveal on hover with delay | ✅ |
| Reveal by clicking empty menu bar space, middle click | ✅ both (empty-space click is opt-in; clicks that open a menu or hit an icon are ignored) |
| Auto-hide after a delay or on click elsewhere | ✅ |
| Animation styles (instant, smooth, fade) | ❌ macOS' own animation |
| Panel or row with hidden icons, type to find | 🟡 type-to-find list of menu bar apps (Tools tab); picking one reveals its icon |
| Search the menu bar (⌥⌘K) | 🟡 ⌥⌘K opens that finder |
| Keep Live Activities | ❌ |
| Shortcuts actions, `dimble://` links | ✅ CLI and `topframe://` links incl. `layout` get / set and `move` (use them from Shortcuts with "Open URLs" or "Run Shell Script") |
| Per-display behavior | ❌ |
| Built-in replacements (media, AirDrop, camera pill, focus…) | 🟡 AirDrop, Lock screen, Shortcut buttons, keep-awake and timer, Now Playing (Music, Spotify), a ● CAM / MIC privacy indicator (text, not a notch pill); no Focus (private API) |
| Separators, app launchers | ✅ |
| Menu bar icon styles | ✅ nine chevron styles |
| Tighter icon spacing | 🟡 one-click Tight / Compact / Roomy / default, with a "Restart menu bar" button to apply it to the system's icons |
| Update checks | ✅ daily check with a notification (can be switched off), plus a one-line installer |

## PingBar

| PingBar feature | Top Frame |
| --- | --- |
| Latency in the menu bar, loss ring | ✅ ring widget and a status dot (centre: latency, ring: loss) |
| Packet loss passive / active, window, thresholds | ✅ |
| Sparkline with avg / min / max | ✅ plus jitter and grade |
| Interface addresses, DNS resolvers | ✅ plus resolver latency |
| One-click DNS presets incl. dnscrypt-proxy | ✅ plus custom servers and flush |
| Captive portal detection, DNS auto-revert | ✅ |
| Preferences (interval, host, thresholds, login item) | ✅ |
| HTTP HEAD probes of a URL | ✅ `https://` targets: time to first byte of a HEAD reply, 5xx counts as down |

## Stats

| Stats feature | Top Frame |
| --- | --- |
| CPU (usage, split, cores, load, uptime, top processes) | ✅ |
| CPU frequency | ✅ per cluster, plus GPU clock (IOReport, no privileges) |
| GPU utilization | ✅ |
| Memory (breakdown, swap, pressure, top processes) | ✅ |
| Disk (usage, I/O, SMART, top processes) | ✅ |
| Network (speed, totals, Wi-Fi, public IP, top processes) | ✅ |
| Battery (health, cycles, power, adapter, top energy) | ✅ |
| Sensors: temperatures | ✅ |
| Sensors: voltage, power, fans | ✅ SMC + IOReport, menu bar modules for power and fans |
| Fan control | ❌ needs a root helper writing the SMC (unmaintained in Stats too) |
| Bluetooth device batteries | 🟡 Apple HID peripherals |
| Multiple time zone clock | ✅ |
| Widgets: mini, line, bar, pie, text, speed, battery | ✅ bars, line, gauge, ring, pie, text (monochrome) |
| Notifications and thresholds | ✅ |
| Update interval, Dock icon, launch at login | ✅ |
| Remote dashboard, macOS desktop widgets | ❌ by design: no account, no server |

## iStat Menus

| iStat Menus feature | Top Frame |
| --- | --- |
| CPU, memory, GPU, disk, network, battery, sensors in the menu bar | ✅ |
| Per-core CPU, load average, temperatures | ✅ grouped by efficiency / performance cores |
| Fans, voltages, currents, power draw, clocks | ✅ Power & fans card and menu bar modules |
| Weather, news and other extras | ❌ not a kitchen sink: only Mac telemetry |
| Historical graphs in the menu bar | ✅ history bars and line, at most every 6 s |

## Amphetamine

| Amphetamine feature | Top Frame |
| --- | --- |
| Keep the Mac awake, timed or open-ended | ✅ any length up to 24 h, a clock time, or open-ended |
| Triggers (apps, adapter, CPU, downloads, displays…) | ✅ plus calls, audio and a weekly schedule |
| AI agents | ✅ stays awake while a coding agent works, sleeps when it is done |
| Keep awake with the lid closed | ✅ via macOS clamshell mode and a process-scoped assertion; requires AC power, external display and input devices, no admin helper |
| Power bank mode (charge a device in a bag) | ✅ with a battery floor and a CPU-temperature limit |
| Display-only sleep, session notifications | ✅ |

## AlDente

| AlDente feature | Top Frame |
| --- | --- |
| Battery charge limit (80–95%) | ✅ uses macOS's native charge limit (macOS 26.4+), holds while asleep |
| Charge to 100% once | ✅ `topframe charge full` |
| Battery health, cycles, temperature | ✅ plus an estimate of the cycles avoided by running from the adapter |
| Heat / discharge protection | 🟡 power bank mode stops at a CPU-temperature limit; no active discharge |

---

## Where Top Frame differs on purpose

- **No account and no server.** Nothing syncs anywhere; there is no remote dashboard and no cloud.
- **No browser at idle.** The menu bar process has no web view; the dashboard is a short-lived second
  process. See [RAM.md](RAM.md).
- **Fan control is left out.** It needs a root helper writing the SMC — a privilege and a risk Top
  Frame does not take on.
- **Icon hiding is experimental** and macOS 27 only. See the README's
  [Transparency and limits](../README.md#transparency-and-limits) section.
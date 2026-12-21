# Roadmap

> These are candidates, not commitments. What actually ships depends on time, a clear problem to solve,
> and the memory budget. Last updated: 2026-12-16 (2.7.1).

---

## Where this is going

**One calm, tiny app that replaces four.** Bartender's icon hiding, iStat Menus' stats, PingBar's
network view and Amphetamine's keep-awake — in a single menu bar app at about **20 MB instead of ~250**
across four downloads, running entirely on your Mac, with no account, no telemetry and nothing phoning
home.

The end state we are chasing is simple to say and hard to do: **the Mac menu bar done right.** Every
stat worth watching, every icon you don't want, a network view you can actually trust, and a Mac that
stays awake exactly when you need it — as one small, quiet, native app you never have to think about.
Not a dashboard you visit, not a service you subscribe to: a thing that is just *there*, and better than
the sum of the four apps it replaces.

The constraint is the whole point. One menu bar process, no web view until the dashboard opens, no
background daemons, and every new surface has to earn the memory it costs. That is why Top Frame is
small, and why it will stay small.

---

## 🔭 Top Frame 2 — the vision

Top Frame 5.0 is the last major release of Top Frame 1; the next generation, **Top Frame 2**, is
expected in early 2027. The direction is **the Mac's quiet copilot**: the same tiny, local-first engine
answering questions about the Mac, replaying what happened, acting on it, and showing up wherever you
already look — still about 20 MB idle for the core, opt-in and GPL-3.0.

**[Read the Top Frame 2 vision and its eight concept prototypes → docs/TOP-FRAME-2.md](docs/TOP-FRAME-2.md)**
· [see the gallery on the website](https://top-frame.github.io/top-frame/#top-frame-2)
· **[the build plan (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf)** — how the next
few weeks would turn into a bench of working prototypes on the code that already ships, plus a long
list of 62 more ideas and 36 rough mockups.

*Concept prototypes only — not shipping software, not a commitment.* The prototypes sketch Ask Top
Frame, System replay, Agent cockpit, Flow studio, Everywhere widgets, Pulse, In your pocket and
Energy autopilot.

---

## ✨ Suggest a feature

**We build this in the open, and the best ideas come from people who actually use the app.** It takes
about a minute:

- **💡 Have a clear idea?** → **[Open a feature request](https://github.com/top-frame/top-frame/issues/new?template=feature_request.yml)**
  — the template asks for the problem first, which is the part that matters most.
- **🗣️ Thinking out loud?** → **[Start a Discussion](https://github.com/top-frame/top-frame/discussions)**
  — a sentence is enough; we'll help shape it.
- **🔎 Not sure it's new?** → check this page and the [open issues](https://github.com/top-frame/top-frame/issues).
  If it is here already, add a 👍 or a comment — demand moves things up the list.
- **🛠️ Want to build it yourself?** → grab a **[good first issue](https://github.com/top-frame/top-frame/labels/good%20first%20issue)**;
  see [CONTRIBUTING.md](CONTRIBUTING.md).

Every request is read. The only filter is honest: does it make the app better **without** making it
bigger than it has to be?

---

## What Top Frame does today

Everything below ships in the current release. Grouped by what you'd reach for — details in the
[README](README.md).

**Menu bar**
- **Hide icons** (macOS 27, experimental) — per-app **Visible / Hidden / Always hidden** sections, keep
  quit apps in the editor, reveal with the **chevron** (`⌥⌘,`, `⌃⌥⌘,`, hover, middle click…), nine
  chevron styles and an icon-spacing choice.
- **Menu bar folders**, a drag-and-drop **layout editor**, **display-triggered layout snapshots**, app
  launchers, Shortcut buttons, separators, plus **Date / Today / Load / Privacy** items.

**Monitor** — live in the menu bar or on the dashboard: **CPU** (incl. per-core, load, temp), **Memory**,
**GPU**, **Disks**, **Network**, **Battery** (capacity, cycles, charger, cycle-care), **Sensors**,
**Bluetooth peripheral batteries**, **Clocks**, and **Power & fans**. History bars / line / ring / pie /
number per module, a global *Numbers only* switch, and a **Simple** + **Detailed** dashboard.

**Network** — **ping** (ICMP and `tcp:` probes, no root), packet loss, jitter, a quality grade and a
status dot; **DNS** latency, presets (Cloudflare / Google / Quad9 / 114 / dnscrypt-proxy), cache flush;
**captive portal** detection with an **outage log**; a **speed test** with a bufferbloat grade; **per-app
data usage**; **network tools** (port check, DNS lookup, Wake-on-LAN); and the **VPN** card.

**Keep awake** — sessions up to 24 h or until a clock time, triggers (adapter, battery, CPU, apps,
Wi-Fi, display, download, call, audio, schedule), **AI-agent keep-awake** (Claude Code, OpenCode, Codex,
Gemini CLI, Aider…), and **Power bank mode**.

**Power & lid** — **charge limit** (80 / 85 / 90 / 95 %), **lid action** with a countdown, conditions and
an optional hook, the on-demand **root helper**, and a **Mac toolbox** (dark mode, desktop icons, Finder
/ Dock restart, eject disks, sleep…).

**Platform & polish** — **plugins** (xbar/SwiftBar-style, with a validated gallery, self-describing
metadata and dashboard cards), **runtime modes** (Gaming / Work / Meeting / Battery Saver / Cooldown), a
local **MCP bridge** for agents, **System history**, **33 themes**, a command palette, the **`topframe`**
CLI and `topframe://` URLs, Homebrew + one-line install, and in-app auto-updates.

**Windows and Linux** ship as preview builds (a smaller feature set — see [docs/PLATFORMS.md](docs/PLATFORMS.md)).

### By release

| Release | What landed |
| --- | --- |
| **2.7.1** | Assistive-technology polish: the command palette and shortcut sheet behave as real modal dialogs — focus stays inside while open and returns to the control that opened them. |
| **2.7.0** | **The roll-up** — every build from 2.3 to 2.6 in the one version to install. No features of its own. |
| **2.3–2.6** | The **VPN**, the five-group **Battery** account, **self-describing plugins** (+ dashboard cards), keep-quit-apps in the hide-icons editor, a tidied Settings, and the new **website built from the app's own front end**. All folded into 2.7.0. |
| **2.1–2.2** | Icon hiding that hides **only** what you pick, and brings re-shown icons back. |
| **2.0.0** | Windows and Linux (preview) plus the reliability release: the audit backlog fixed, four community PRs merged, new tiles, one-click DNS. |
| **1.0.0–1.4.0** | **The platform** (released at the time as 2.0.0–2.4.0): folders, plugins + gallery, runtime modes, the MCP bridge, Simple view, Activity Rings, 33 themes, Christmas lights, power bank, charge limit, speed test, one-word app install. |
| **Before 1.0** | 0.1–0.20: the one-app start (Dimble + PingBar + Stats), the layout editor, AI-agent keep-awake, sensors, the refined dashboard, themes and the performance pass. |

---

## 🔧 On the bench right now — 4.0

The next feature release is about the things that make a small app feel **finished**: trust,
accessibility and reach. Each one is an issue you can follow or help with.

- [ ] **Sign and notarize the app** — [**#262**](https://github.com/top-frame/top-frame/issues/262).
      Retire the "Top Frame is damaged" dialog and the `xattr` line for good.
- [ ] **Move the power helper to `SMAppService`** — [**#263**](https://github.com/top-frame/top-frame/issues/263).
      The one root helper becomes something macOS itself shows and manages.
- [x] **Finish the accessibility pass** — [**#264**](https://github.com/top-frame/top-frame/issues/264).
      A VoiceOver sweep, full keyboard reach, Reduce Motion / Increase Contrast / 200 % text.
- [ ] **Per-display hide / reveal** — [**#265**](https://github.com/top-frame/top-frame/issues/265).
      Follow the display you are looking at.

**Follow the whole release:** [the 4.0 milestone](https://github.com/top-frame/top-frame/milestone/1).

---

## 🌱 On the workbench — thinking about

Ideas we're turning over. Not committed; listed so you can see where it's heading and say if it's the
right direction.

- **Battery health over time** — [**#266**](https://github.com/top-frame/top-frame/issues/266). Wear as a
  trend over months, not a snapshot of today.
- **Smart charging** — [**#273**](https://github.com/top-frame/top-frame/issues/273). The charge limit is
  already there; this is the thinking on top of it — hold at the limit and top up so the pack is full by
  a time you choose, and pause while it is hot. (macOS only offers 80–100 %, so it can add a top-up but
  never hold lower.)
- **Battery calibration — log it, remind when it's due** — [**#274**](https://github.com/top-frame/top-frame/issues/274).
  A charge limit keeps the pack off 100 %, so record the occasional full cycle and be reminded, with the
  run tracked for you rather than trusting memory.
- **Battery advice — "should I let it drain?"** — [**#277**](https://github.com/top-frame/top-frame/issues/277).
  The app measures wear but never advises. Say it plainly when the pack is parked hot at 100 % on the
  adapter, and — on Macs too old for a charge limit — fall back to the habit: unplug once full, don't sit
  at 100 % for days. Advice only; there is no active discharge. First slice: the quiet **let-it-drain
  nudge** — [**#279**](https://github.com/top-frame/top-frame/issues/279), time at 95 %+ on AC.
- **A local system DVR — "what happened at 14:32?"** — [**#267**](https://github.com/top-frame/top-frame/issues/267).
  Grow System history into a rolling day you can scrub.
- **Layout presets — desk / travel / presentation** — [**#268**](https://github.com/top-frame/top-frame/issues/268).
  One-click menu bar profiles, built on the existing snapshots.

---

## 🧭 How we decide

- Keep the idle footprint around 20–25 MB, the whole app under ~150 MB with windows open.
- Work offline; keep data on the Mac.
- No new background daemons — the single root power helper is the only exception (for `pmset`).
- Prefer one clear switch over a page of knobs.
- Nothing needs a browser engine at idle.

## Not planned

Fan control (root SMC writes) · accounts, cloud, telemetry, subscriptions · a remote dashboard or cloud
relay · desktop widgets or an iOS app · kernel extensions or extra daemons · App Store builds (private
API).

## Where the bugs live

- **Open, reproducible issues** — the GitHub [issue tracker](https://github.com/top-frame/top-frame/issues).
- **The 0.19.0 audit backlog** — [docs/KNOWN-BUGS.md](docs/KNOWN-BUGS.md), the 31 issues audited before
  1.0, kept as a record of what it cost to make the app reliable.

## Maintenance

- Confirm the reveal regression on macOS 27, then close it with a note.
- Add a headless Playwright smoke test for the mock Settings pages to CI.
- Measure memory after each release; keep zero WebKit processes while the dashboard is closed.
- Keep the tag/version check and the SHA256SUMS verification in the release workflow.
- Keep `Casks/top-frame.rb` version and SHA updated by the workflow.

## The build brief

The full spec behind the shipped platform — features, acceptance criteria, phases and the quality bar —
is **[docs/1.0-BRIEF.md](docs/1.0-BRIEF.md)**, the brief the 1.0 line was built from.

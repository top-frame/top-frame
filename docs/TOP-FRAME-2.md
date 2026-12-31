# Top Frame 2 — the vision

> **Concept prototypes. Not shipping software, not a roadmap and not a promise.**
> Top Frame 5.0 is the last major release of Top Frame 1. These are rough prototype screens of ideas
> we are exploring for **Top Frame 2**, the next generation expected in early 2027 (around late
> January–February). Nothing on this page is in 5.0 or committed to any release. The mockups were
> drawn in HTML for the concept and use sample data.
>
> **How these get built:** [Top Frame 2 — The prototype plan (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf)
> — a three-week bench of 25 small prototypes on the existing Rust + Tauri 2 code, and which small
> prototype each of the eight concepts is waiting on. A plan with estimates, not a commitment.

**[Try four of the concepts in your browser](https://top-frame.github.io/top-frame/top-frame-2/)**: replay a
sample day, ask about it, test a rule on it, and keep coding agents cool. Made-up data, nothing to install.

## The idea in one line

**The Mac's quiet copilot.** Top Frame 2 takes the same tiny, local-first engine that already replaces
four menu bar apps — and lets it answer questions, explain what happened, act on the Mac, and show up
wherever you already look.

## What stays the same

- **Still tiny** — the goal is to keep the core as light as today’s menu bar process, which can run with as little
  as 12 MB RAM at idle. [See the measurement](RAM.md).
- **Local-first** — answers, history and automations stay on your Mac. There is no account and no
  telemetry.
- **Opt-in** — every new surface, sensor and automation is off until you ask for it.
- **Open source** — GPL-3.0-or-later, and the code is readable on GitHub.

## Eight prototypes

### 01 · Ask Top Frame

Ask your Mac anything in plain words. It reads Top Frame's own local history and answers on-device —
nothing leaves the Mac.

![Prototype of Ask Top Frame: a glass search panel answering "Why is my Mac slow right now?" with CPU, memory and thermal evidence and an action to pause Claude Code](top-frame-2/01-ask.png)

### 02 · System replay

Scrub the whole Mac back and forth like a video — find out what happened at 14:32, and why.

![Prototype of System replay: a scrubber over CPU, memory, network and battery lanes with a cursor at 14:32 and an event summary for Claude Code](top-frame-2/02-replay.png)

### 03 · Agent cockpit

Every coding agent in one lane: CPU, memory, runtime, stay-awake and guardrails so agents never cook
the Mac.

![Prototype of the Agent cockpit: cards for Claude Code, Codex, OpenCode and Gemini CLI with CPU, memory, runtime, tokens and stay-awake switches over a guardrails strip](top-frame-2/03-agents.png)

### 04 · Flow studio

Say the automation in a sentence. Top Frame draws the flow, shows what it will do, and waits for your
OK.

![Prototype of Flow studio: a natural-language prompt drawing three connected nodes — when Claude Code is running, if on battery, then hold charge at 80% and pause on lid open](top-frame-2/04-flows.png)

### 05 · Everywhere widgets

The same tiny engine behind desktop, Lock Screen and Control Center widgets, Standby, and a live pill
in the notch.

![Prototype of Top Frame everywhere: desktop widgets for vitals, network, charge and agents, plus Control Center tiles, a live notch pill and a Lock Screen card](top-frame-2/05-widgets.png)

### 06 · Pulse

One gesture for the whole Mac: the menu bar expands into a live HUD of readings, answers and actions,
no window needed.

![Prototype of Pulse: a radial HUD around a 92 "All clear" score with nodes for CPU, memory, battery, network, awake and agents, plus quick action cards](top-frame-2/06-pulse.png)

### 07 · In your pocket

A companion for iPhone, iPad and Apple Watch: live activities for agents, your menu bar modules, and
actions from across the room.

![Prototype of Top Frame in your pocket: an iPhone Live Activity with Mac stats and actions, a pairing QR code, and an Apple Watch battery complication](top-frame-2/07-pocket.png)

### 08 · Energy autopilot

Charge plans, heat pauses and a wear forecast that learn your routine — and change nothing you didn't
ask for.

![Prototype of Energy autopilot: a day-long charge plan with hold and top-up bands, run-out forecast, thermal pause card, wear outlook and an energy budget by app](top-frame-2/08-energy.png)

## How the prototypes were made

Each screen is a hand-built HTML/CSS mockup rendered to a PNG. They use made-up sample data (Claude
Code at 34% CPU, 14:32, 83% battery) to show what the interface could feel like. No real app code, no
real users and no measurements are behind these numbers.

## How they would be built

**[Top Frame 2 — The prototype plan (PDF)](https://top-frame.github.io/top-frame/top-frame-2-plan.pdf)**
lays out a few weeks of work on the code that already ships: 25 small prototypes on the existing Rust
core and Tauri 2 dashboard, no rewrite, assembled into the eight concepts above. Around them it keeps
a long list of 62 more ideas and 36 more rough mockups, most of which will never be built. It is a
plan with estimates — nothing in it is built yet, and nothing in it is promised.

## Tell us what to build

The vision is a conversation, not an announcement. If one of these would actually help you:

- **[Start a Discussion](https://github.com/top-frame/top-frame/discussions)** — a sentence is enough.
- **[Open a feature request](https://github.com/top-frame/top-frame/issues/new?template=feature_request.yml)**
  — the template asks for the problem first, which is the part that matters most.
- Or add a 👍 to an existing idea in [the roadmap](../ROADMAP.md).

Demand moves things up the list. So does a clear problem that the app can solve without growing bigger
than it has to be.

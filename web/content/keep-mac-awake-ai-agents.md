+++
title = "Keep your Mac awake while Claude Code or Codex works"
description = "Top Frame keeps a Mac awake while an AI coding agent in your terminal is working, then lets it sleep and tells you when the agent is done. Free, open source."
updated = 2026-12-22
template = "page.html"
[extra]
short = "Keep awake for AI agents"
blurb = "Stay awake while Claude Code, Codex or Aider works, then sleep."
h1 = "Keep your Mac awake while an AI coding agent works"
llms_title = "Keep your Mac awake for AI agents"
llms_blurb = "Claude Code, Codex, Aider and others; sleep when done"
llms_order = 9
+++

Top Frame keeps a Mac awake while an AI coding agent such as Claude Code or Codex is working, then lets it sleep when the agent finishes. A long agent run is the worst time for a Mac to fall asleep. You start Claude Code or Codex on a refactor, walk away, and come back to a sleeping laptop and a task that stopped halfway. `caffeinate` or a keep-awake app fixes that, but then the Mac stays awake long after the agent finished. Top Frame watches the agent itself, so the Mac sleeps as soon as the work is done.

## Which agents it knows

Out of the box: **Claude Code, OpenCode, Kilo Code, Codex, Gemini CLI, Aider, Cursor Agent, Goose, Amp, Crush and Qwen Code**. The list is a set of command names under **Settings, Keep awake, AI agents**, so you can add any other command-line agent by its process name. The desktop Claude app is not the `claude` command, and it does not count.

## How it decides an agent is working

- **Terminal output.** Every one of these agents animates a spinner while it works and sits still at its prompt, so fresh output on the agent's terminal counts as working.
- **CPU.** The agent and everything it started (tool runs, builds, tests) using 2 % of a core or more also counts. That catches agents without a terminal.
- **Done.** Once the agent has been quiet for the time you pick (1, 2, 5, 10 or 30 minutes; 2 by default), the session ends and you get a notification.

The process table is read with `libproc` every few seconds, without spawning anything. The screen may sleep while the agent works; only system sleep is held off.

## What happens when it is done

Choose one under **When the agents are done**:

1. **Notify only** (the default).
2. **Sleep the display.**
3. **Sleep the Mac**, but only when nothing else is keeping it awake.

## With the lid closed

Turn on **Keep agents working with the lid closed** and a long run can continue in a bag or on a shelf. It uses Top Frame's power helper, which asks for your password once; normal sleep comes back as soon as the agents are done. Mind the heat on a closed laptop.

## Also useful for agents

- **Agent sessions.** Turn on **Track agent sessions** under **Settings, System history** to keep a local timeline of each run with its CPU and GPU peaks.
- **A shortcut.** Option-Command-A starts or stops a keep-awake session by hand; `topframe awake 30` does the same from a terminal.
- **A local MCP bridge.** `topframe mcp` gives an agent six read-only tools for your Mac's status over stdio. Writes are off unless you enable them, need a token, and ask for confirmation on the Mac every time. To add it to Claude Code:

```
claude mcp add topframe -- "/Applications/Top Frame.app/Contents/MacOS/barwatch" mcp
```

Everything runs locally. There is no account and no telemetry, and the menu bar process can use as little as 12 MB of RAM at idle with a minimal layout and the dashboard closed.

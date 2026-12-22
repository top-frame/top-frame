+++
title = "Keep your Mac awake while Claude Code or Codex works"
description = "Let your Mac stay awake while an AI coding agent is working in the Terminal and sleep when it is done, with a notification. Free and open source."
updated = 2026-12-22
template = "page.html"
[extra]
guide = "Keep awake and timers"
short = "Keep awake for AI agents"
blurb = "Awake while Claude Code, Codex or Aider works, asleep when it is done."
h1 = "Keep your Mac awake while an AI agent works"
next = ["keep-mac-awake-lid-closed", "keep-mac-awake", "cli"]
llms_title = "Keep your Mac awake for AI agents"
llms_blurb = "Claude Code, Codex, Aider and others; sleep when done"
llms_order = 9
+++

You give Claude Code a long task, walk away, and come back to a sleeping Mac and half a task. `caffeinate` prevents that, but then the Mac stays awake all night. [Top Frame](@/_index.md) watches the agent instead.

## Set it up

1. [Install Top Frame](@/help.md#install).
2. In **Settings › Keep awake**, switch on the part for AI agents.
3. Choose what happens when they are done: a notification, display off, or sleep.

## Which agents it knows

Claude Code, Codex, OpenCode, Kilo Code, Gemini CLI, Aider, Cursor Agent, Goose, Amp, Crush and Qwen Code. You can add any other command by its name. Desktop apps, such as the Claude app, do not count.

## How it knows an agent is working

- Its Terminal output changes. These agents show a moving indicator while they work and stand still while they wait for you.
- Or the agent, or something it started, uses the processor.

When neither has happened for 2 minutes (you can choose 1 to 30), the agent counts as done. An agent waiting for your answer counts as done too, so the notification also tells you when you are needed.

## With the lid closed

Switch on the lid option for agents in the same place. It uses Top Frame's helper and asks for your password once. Normal sleep returns when the agents are done. [Mind the heat in a bag](@/keep-mac-awake-lid-closed.md).

## Let the agent ask about your Mac

`topframe mcp` is a local [MCP](https://modelcontextprotocol.io) server. With it an agent can read how busy, hot or full the Mac is. Changing anything is off by default, needs a token, and asks you every time.

```
claude mcp add topframe -- "/Applications/Top Frame.app/Contents/MacOS/barwatch" mcp
```

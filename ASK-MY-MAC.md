# Ask My Mac — your Mac's history, in plain language

`plugins/ask-my-mac` is a Top Frame **script plugin** that answers one plain-language question about
your own recorded history:

> "why was my fan loud yesterday?" · "what ate my battery last Tuesday?" · "is this Mac getting
> slower?"

It reads the JSONL recordings Top Frame already writes locally, folds them into a small hourly/daily
digest, and asks a model **you choose** to answer in words, naming the day, hour and metric each
claim rests on. The plugin's dropdown below the answer repeats the recordings the answer came from,
so you can check it.

- **Local by default.** Nothing is uploaded unless you deliberately configure a hosted backend.
- **Your key, or no key.** Ollama on this Mac, or any OpenAI-compatible endpoint with your own API
  key.
- Answers cite the metric and the day, and never invent a reading the recordings do not contain.

---

## Install

The plugin runs as a **folder** package, not a paste or a gallery entry: those two paths refuse
`permissions: { "network": true }`, and reaching your model requires the network.

```console
$ git clone https://github.com/top-frame/top-frame
$ topframe plugin install /path/to/top-frame/plugins/ask-my-mac
$ topframe plugin enable ask-my-mac
```

Or, without a checkout: **Settings → Plugins**, paste the absolute path of the folder into the
install field, press **Install**. The plugin lands in
`~/Library/Application Support/io.github.ollama123.barwatch/plugins/ask-my-mac`.

A plugin runs under `sandbox-exec` with an isolated `HOME`, so there is no config file to edit — all
configuration is the environment values the manifest declares, which Settings renders as fields.

## Point it at a backend

Open **Settings → Plugins → Ask My Mac**, fill in the fields, press **Save environment**, then
**Run now**. Nothing is answered until a backend is configured.

| Variable | Meaning | Example |
| --- | --- | --- |
| `ASK_QUESTION` | the question to answer; re-asked on every run | `why was my fan loud yesterday?` |
| `ASK_PROVIDER` | `ollama` (default) or `openai` (any OpenAI-compatible API) | `ollama` |
| `ASK_BASE_URL` | model endpoint; defaults to Ollama's local address | `http://localhost:11434` |
| `ASK_MODEL` | model name the backend serves | `llama3.1` |
| `ASK_API_KEY` | key for a hosted backend; blank for a local one | `sk-…` |
| `ASK_DATA_DIR` | folder holding the recordings (see below) | `/Users/you/Library/Application Support/io.github.ollama123.barwatch` |

### A local model (Ollama)

```console
$ ollama pull llama3.1
$ ollama serve            # normally already running
```

Settings values: `ASK_PROVIDER=ollama`, `ASK_MODEL=llama3.1`. Leave `ASK_BASE_URL` blank to use
`http://localhost:11434`.

### Your own hosted API key

Anything speaking the OpenAI `/chat/completions` schema works — OpenAI, Groq, OpenRouter, Together,
LM Studio, `llama.cpp`:

Settings values: `ASK_PROVIDER=openai`, `ASK_BASE_URL=https://api.openai.com/v1`,
`ASK_MODEL=gpt-4o-mini`, `ASK_API_KEY=sk-…`.

Change a value and press **Run now** to re-ask. `refreshSeconds` is 900, so an enabled plugin
re-asks every 15 minutes by itself.

## Privacy

Stated plainly, because this plugin reads your personal history:

- **A local backend sends nothing off the machine.** Ollama on `localhost` never leaves the Mac.
- **A hosted backend sends only the digest** — aggregated hourly and daily numbers, never your files
  — to the endpoint you typed, with the key you typed. There is no default hosted endpoint and no
  telemetry: with no `ASK_BASE_URL` and no `ASK_API_KEY`, the plugin cannot reach the network at all.
- **The key is stored privately.** Environment values go to `.env.json` at mode `0600`, render as a
  password field, and are redacted from anything the plugin prints.
- **Top Frame itself uploads nothing.** The recordings live in the app's data directory, created and
  pruned locally.

## What it reads

The plugin reads only the JSONL files Top Frame already writes in its data directory
(`~/Library/Application Support/io.github.ollama123.barwatch`, or `$TOPFRAME_CONFIG_DIR`):

| File | Written by | Shape | Kept |
| --- | --- | --- | --- |
| `battery_history.jsonl` | one row per local day | `{date, health, cycles, avoided_cycles, charge_limit}` | ~30 daily rows (to a size cap) |
| `dvr-<day>.jsonl` | one row per 10 s sample | `{ts, cpu, gpu, mem, read, write, down, up, battery, temp, system_watts, charger_watts, marks[], top}` | today + yesterday |
| `disk_history.jsonl` | one row per day | `{date, device, status, written, written_delta, wear_used_pct}` | ~30 daily rows |

The DVR is folded into one row per local hour (cpu average and peak, temperature peak, memory peak,
battery low, peak watts, peak throughput, and the `marks` Top Frame recorded — `High CPU`,
`Thermal pressure`, `Critical memory pressure`, `Network outage`, with the busiest process at marked
samples). Battery and disk history go in as their daily rows. That digest is all the model sees.

**Honest limits.** The DVR keeps roughly **48 hours** (`dvr.rs` prunes anything older than
yesterday), so "why was my fan loud *last Tuesday*" is answerable only if a battery- or disk-history
row covers it; the plugin tells you so instead of guessing. Questions that need weeks of trend
("is this Mac getting slower?") can lean on `battery_history` health/cycles but not on cpu/temp.

---

## Reading your recordings

The plugin declares both permissions it needs:

```json
"permissions": { "network": true, "data": true }
```

`data` is the read-only permission for the app's own data directory. With it the sandbox adds a
`file-read*` rule for that directory and exports `$TOPFRAME_CONFIG_DIR`, so `battery_history.jsonl`,
`dvr-*.jsonl` and `disk_history.jsonl` are readable from inside the plugin. No `file-write*` rule is
added, so a plugin can read the history the app shows you and can never rewrite it. A plugin that
does not declare `data` still cannot read any of it. See [docs/PLUGINS.md](docs/PLUGINS.md).

Set `ASK_DATA_DIR` to read somewhere else; otherwise the plugin uses `$TOPFRAME_CONFIG_DIR`.

## Verify it

```console
$ node plugins/ask-my-mac/ask-my-mac.cjs --self-check
$ topframe plugin run ask-my-mac    # runs the sandboxed script and prints its rows
```

`--self-check` (no network, no real recordings) proves the digest and the row cleaner behave; the
plugin inspector in **Settings → Plugins** shows the last run's output, exit code and stderr. To
check what would be sent, run with `ASK_BASE_URL=http://127.0.0.1:9` and read the
`No answer: curl: …` line: the digest is built and printed before the request is made.

Known-good shape of a healthy output:

```
Ask My Mac
---
Q: why was my fan loud yesterday?
Your fan was loud at 14:00 on 2026-12-17: the DVR marked 'Thermal pressure'
with a peak of 79C and WindowServer at 41% CPU.
---
From your own recordings:
2026-12-17 14:00 · Thermal pressure · cpu peak 92% · temp 79C
Battery 2026-12-16 · 91.5% health · 122 cycles
---
Backend ollama llama3.1 at http://localhost:11434
Ask My Mac guide · href=https://github.com/top-frame/top-frame/blob/main/ASK-MY-MAC.md
```

## Troubleshooting

| Symptom | Cause |
| --- | --- |
| `Ask My Mac !` and "Set ASK_QUESTION…" | `ASK_QUESTION` is blank |
| "Choose a model backend…" | `ASK_MODEL` (and for hosted, `ASK_BASE_URL`/`ASK_API_KEY`) unset |
| "Recordings not readable · the plugin sandbox does not allow reading …" | the hook above has not landed; use the stopgap, or set `ASK_DATA_DIR` to the cache folder |
| `Node not found in /opt/homebrew/bin or /usr/local/bin` | `brew install node` |
| "No answer: curl: (7) Failed to connect…" | Ollama is not running, or `ASK_BASE_URL` is wrong |
| "No answer: the model backend returned no answer" | model not pulled (`ollama pull <model>`), or a wrong model name |

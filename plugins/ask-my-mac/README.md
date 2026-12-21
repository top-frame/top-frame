# Ask My Mac

A Top Frame plugin that answers plain-language questions about **your own recorded history** —
"why was my fan loud yesterday?", "what ate my battery last Tuesday?", "is this Mac getting
slower?".

It reads the JSONL recordings Top Frame already writes locally, folds them into a small hourly /
daily digest, and asks a model **you choose** to answer the question in words, citing the day,
hour and metric each claim rests on. The dropdown below the answer shows the recordings the answer
came from, so you can check it.

See **[ASK-MY-MAC.md](../../ASK-MY-MAC.md)** for the full install, backend and privacy guide.
This file is the short version.

## Requirements

- macOS (the plugin engine runs plugins under `sandbox-exec`).
- Node in `/opt/homebrew/bin` or `/usr/local/bin` (`brew install node`). `ask-my-mac.sh` finds it
  and prints a clear message if it is missing.

## Install

Install it as a **folder** — the paste and gallery paths refuse `permissions.network`, and this
plugin needs the network to reach your model:

```console
$ topframe plugin install /path/to/top-frame/plugins/ask-my-mac
$ topframe plugin enable ask-my-mac
```

Then open **Settings → Plugins → Ask My Mac** and fill in the environment fields. A plugin runs
with an isolated `HOME`, so all configuration is these environment values, not a config file.

| Variable | Meaning | Example |
| --- | --- | --- |
| `ASK_QUESTION` | the question to answer, re-evaluated on each run | `why was my fan loud yesterday?` |
| `ASK_PROVIDER` | `ollama` (default) or `openai` (any OpenAI-compatible API) | `ollama` |
| `ASK_BASE_URL` | model endpoint; defaults to Ollama's local address | `http://localhost:11434` |
| `ASK_MODEL` | model name the backend serves | `llama3.1` |
| `ASK_API_KEY` | key for a hosted backend; leave blank for a local one | `sk-…` |
| `ASK_DATA_DIR` | folder holding `battery_history.jsonl` / `dvr-*.jsonl` / `disk_history.jsonl` | `/Users/you/Library/Application Support/io.github.ollama123.barwatch` |

`ASK_DATA_DIR` also falls back to `TOPFRAME_CONFIG_DIR`, the name Top Frame itself uses.

Change any value and press **Run now** (Settings, or **Tools**) to re-ask. `refreshSeconds` is 900,
so an enabled plugin re-asks every 15 minutes on its own.

## Privacy

- A **local** backend (Ollama at `http://localhost:11434`) sends the digest nowhere.
- A **hosted** backend sends the digest — aggregated numbers, never your files — to the endpoint you
  configured, with the API key you configured. Nothing is uploaded unless you deliberately set
  `ASK_PROVIDER` / `ASK_BASE_URL` / `ASK_API_KEY`.
- The API key is stored in `.env.json` at mode `0600`, shown as a password field, and redacted from
  anything the plugin prints.

## Files

- `plugin.json` — the manifest (network permission on, refresh 900 s, timeout 30 s).
- `ask-my-mac.sh` — entry point; locates Node inside the sandbox allowlist.
- `ask-my-mac.cjs` — reads the recordings, builds the digest, calls the backend, prints rows.

Data reading inside the plugin sandbox is currently blocked — **ASK-MY-MAC.md** explains that hook
and the stopgap that works today.

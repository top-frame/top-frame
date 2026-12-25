# Ask My Mac

Ask a question about your Mac's recent past, such as "Why was my fan loud yesterday?". A model you choose answers from the history Top Frame recorded, and the dropdown lists the recordings behind the answer.

Turn it on in **Settings › Plugins**. It asks again every 6 hours, and when you click **Run now**. The [full guide](https://github.com/top-frame/top-frame/blob/main/ASK-MY-MAC.md) has the setup for Ollama and for hosted services.

## Sample output

```text
Ask My Mac
---
Q: why was my fan loud yesterday?
Around 14:00 the CPU was at 92% and the Mac was marked "Thermal pressure".
---
From your own recordings:
2026-12-17 14:00 · Thermal pressure · cpu peak 92% · temp 79C
Battery 2026-12-16 · 91.5% health · 122 cycles
```

## Settings

| Setting | What it does |
| --- | --- |
| Question (`ASK_QUESTION`) | The question. Required |
| Model (`ASK_MODEL`) | The model's name, for example `llama3.1`. Required |
| Service (`ASK_PROVIDER`) | `ollama` (default) or `openai` for any OpenAI-compatible service |
| Service address (`ASK_BASE_URL`) | The service's address. Empty means Ollama on this Mac |
| API key (`ASK_API_KEY`) | Your key, for a hosted service only |
| Recordings folder (`ASK_DATA_DIR`) | Leave empty. For testing the script outside the app |

## Good to know

- Needs Node.js from Homebrew (`brew install node`) and *Record local system history* switched on (Settings › System history).
- With Ollama on this Mac nothing leaves it. A hosted service gets your question and a table of hourly numbers, which can name busy apps.
- A hosted service may charge for every run, so switch the plugin off when you have your answer.

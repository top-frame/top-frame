# Ask My Mac

Ask a question about your Mac's recent past in plain words:

> "Why was my fan loud yesterday?" · "What used my battery this afternoon?" · "How is my battery ageing?"

Ask My Mac is a plugin that comes with Top Frame 5.0. It reads the history Top Frame records on this Mac,
boils it down to a short table of hourly and daily numbers, and lets a language model **you choose** answer.
Below the answer it lists the recordings it used, so you can check it.

## What you need

- **Node.js** from Homebrew: `brew install node`.
- **A model.** Either [Ollama](https://ollama.com) on this Mac, or any service with an OpenAI-compatible
  address and your own key.
- **Record local system history** switched on in Settings › System history. It is off at first. Without it the
  plugin only knows your battery and disk history, one line per day.

## Set it up

1. Settings › Plugins: install **Ask My Mac**.
2. Fill in the settings and save.
3. Switch it on. **Run now** asks the question again.

| Setting | With Ollama | With a hosted service |
| --- | --- | --- |
| Question (`ASK_QUESTION`) | Your question | Your question |
| Service (`ASK_PROVIDER`) | empty, or `ollama` | `openai` |
| Service address (`ASK_BASE_URL`) | empty (`http://localhost:11434`) | The service's address, usually ending in `/v1` |
| Model (`ASK_MODEL`) | A model you have pulled, such as `llama3.1` | The model's name at that service |
| API key (`ASK_API_KEY`) | empty | Your key |
| Recordings folder (`ASK_DATA_DIR`) | empty | empty |

While it is switched on it asks the same question again every 6 hours. A hosted service may charge for that.
Switch the plugin off when you have your answer.

## What leaves your Mac

- **With Ollama on this Mac:** nothing.
- **With a hosted service:** your question and the table of numbers, sent to the address you entered. The
  table can contain the names of apps that were busy. No files are sent.
- Until a question and a model are set, the plugin does not connect to anything.
- The key is stored in a file only your user can read, and is cut out of everything the plugin prints.
- The plugin can read Top Frame's recordings and cannot change them. It cannot read the settings of the app.

## What it knows

| Recording | Contents | Used for an answer |
| --- | --- | --- |
| Samples every 10 seconds | CPU, graphics, memory, disk, network, battery, temperature, power, busiest app, and marks such as *High CPU* or *Network outage* | The last 3 days. Top Frame keeps 2 days unless you set more in Settings › System history |
| Battery, one line per day | Health, cycles, charge limit | The last 30 days |
| Disk, one line per day | Health status, data written | The last 30 days |

So "why was the fan loud last month?" cannot be answered, and the plugin says so.

## If it does not work

| It says | Do this |
| --- | --- |
| Enter a question… | Enter a question |
| Choose a model… | Enter the model, and the service address for a hosted service |
| This plugin needs Node.js | `brew install node`. Node from nvm or a download is not found, because plugins see only Homebrew's folders |
| Recordings not readable | Reinstall the plugin, so that it asks for permission to read your recordings |
| No recorded samples… | Turn on Record local system history and wait a while |
| No answer: … Failed to connect | Start Ollama, or check the service address |
| No answer: the model backend returned no answer | `ollama pull` the model, or check its name |

Models make mistakes. Compare the answer with the recordings listed under it.

For developers: `node plugins/ask-my-mac/ask-my-mac.cjs --self-check` tests the table and the output without a
network. The code is in [`plugins/ask-my-mac`](plugins/ask-my-mac).

# Write a Top Frame plugin

A plugin is a folder with a `plugin.json` and one executable script. Top Frame runs the script on a timer
and shows what it prints. This page is complete enough to paste into an AI coding agent as its
instructions.

## Start

```bash
cp -r docs/plugin-template ~/my-plugin     # the folder name must equal the "id" in plugin.json
cd ~/my-plugin
./run.sh                                   # see what it prints
/path/to/top-frame/scripts/plugin-lint.sh .
topframe plugin install . && topframe plugin enable my-plugin
```

`plugin-lint.sh` needs `jq`. It checks the manifest, runs the script with the environment, limits and
sandbox the app uses, and checks every line it prints. It shows those lines and the memory the run needed,
and ends with `OK my-plugin`, or says what is wrong.

## What the script prints

```
Build 42 ✓
---
main · passed · 3 min ago
Open the build | href=https://ci.example.com/builds/42
```

- **First line:** the text in the menu bar. At most **24 characters**; the app cuts the rest and the lint fails.
- **`---`** on a line of its own: starts the dropdown, later a separator.
- **Every other line:** one row. Add ` | href=…` to make it clickable. `href` must be `http(s)://` or the
  scheme named in `urlScheme`.
- Add ` | color=red` to a row that needs attention. The dashboard shows it in red; the menu does not, so the words
  must say it too. Other xbar attributes and colors are accepted and ignored.
- A ` | ` inside a title would split the row, so use ` · ` in text.
- At most 250 rows are drawn. Error output is kept for the plugin's row in Settings and never shown in the
  menu.

## plugin.json

```json
{
  "id": "build-status",
  "name": "Build status",
  "description": "Latest CI result for the main branch.",
  "entry": "run.sh",
  "refreshSeconds": 300,
  "timeoutSeconds": 10,
  "environment": ["BUILD_TOKEN", "BUILD_BRANCH"],
  "plainSettings": ["BUILD_BRANCH"],
  "settingInfo": {
    "BUILD_TOKEN": { "label": "Access token", "hint": "One that may read builds" },
    "BUILD_BRANCH": { "label": "Branch", "hint": "Empty: main" }
  },
  "permissions": { "network": true, "data": false },
  "render": "both"
}
```

| Field | Rule | Default |
| --- | --- | --- |
| `id` | Required. Letters, digits, `-`, `_`, at most 64. Equal to the folder name | |
| `name` | Required. At most 120 characters | |
| `entry` | Required. Relative path to the executable script, no `..`, no symlinks | |
| `description` | One line under the name, at most 280 characters | none |
| `refreshSeconds` | 15 to 86400 | 60 |
| `timeoutSeconds` | 1 to 30. The script and everything it started is stopped then | 10 |
| `environment` | Settings the user fills in. At most 32 names of `A-Z`, `0-9`, `_` | none |
| `plainSettings` | The names from `environment` that are **not secret** (a host, a port, a city) | none |
| `settingInfo` | How Settings names each of them: a `label` of at most 40 characters, and a `hint` of at most 160 on what goes in. Without it the bare name is shown | none |
| `permissions.network` | The script needs any connection, `localhost` included | `false` |
| `permissions.data` | The script reads Top Frame's recordings or last readings | `false` |
| `render` | `menu-bar`, `dashboard` or `both` | `both` |
| `urlScheme` | One custom scheme rows may open, 2 to 32 lowercase characters | none |
| `open` | What the **Open** button opens. Without it, the first row with an `href` | none |
| `guide` | `http(s)` link behind the **Guide** button | none |
| `icon`, `category`, `quality`, `ramMb` | For plugins that ship with Top Frame: line icon, store category, how well it works without setup (1 to 5), peak memory of one run | none |

An unknown field is reported at install and ignored.

**Secret or plain?** A name in `environment` is treated as a secret: Settings hides it, it needs at least 4
characters, and every occurrence of its value in the output is replaced by `[redacted]`. A name that is
also in `plainSettings` is shown in Settings, may be short, and may appear in the output.

## What the script gets

| Variable | Value |
| --- | --- |
| `PATH` | `/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin`, always |
| `TOPFRAME_CACHE` | The one folder it can write to. It keeps its content between runs. `HOME`, `TMPDIR` and `XDG_CACHE_HOME` point there too |
| Its settings | Each name in `environment` that has a value |
| `TOPFRAME_STATUS` | With `data`: Top Frame's last readings as one line of JSON: `snapshot` (CPU, memory, disk, battery and more), `ping`, `fans`, `cpu_temp`. Not set before the first reading, and not in Top Frame 2.9 |
| `TOPFRAME_CONFIG_DIR` | With `data`: the folder with the recordings, read only |

## What the sandbox allows

- **Read:** `/System`, `/usr` (so `/usr/local` too), `/bin`, `/sbin`, `/dev`, Homebrew's `bin`, `lib`, `opt`
  and `Cellar`, the plugin's own folder and cache, certificates, resolver, hosts and time zones. Nothing in
  the home folder. Asking whether a file exists, and when it changed, works everywhere.
- **Write:** `$TOPFRAME_CACHE` and `/dev/null`. Not `/tmp`.
- **Network:** none without `permissions.network`.
- **Limits:** 32 open files (so about 8 downloads at once), 2 MB for each file it writes, and one second of
  CPU time more than `timeoutSeconds`.
- Tools that talk to a system service can fail even though they start: `ioreg` works, but test each one with
  the lint script.
- `/bin/sh` is bash 3.2. Inside `$( )`, give every `case` pattern its opening bracket, `(yes) echo 1 ;;`, or the script
  does not start. A newer bash on Linux accepts it without, so the check there does not notice.

## Rules for a good plugin

1. **Be honest.** If a value cannot be read, print a row that says so and what to do. Never a number that
   looks real.
2. **Exit 0** when you printed rows, even if a source was missing. Other codes look like a crash.
3. **One run, one answer.** No sleeping, no loop, nothing left running.
4. **Be quick.** Set a timeout on every request, such as `curl --max-time 6`, below `timeoutSeconds`.
5. **Be gentle.** Do not ask a server more often than the value changes.
6. **Keep secrets out of arguments and output.** Give a token to `curl` on standard input (`-H @-` or `-K -`),
   so it is not in the process list. `jq --arg` is an argument too: let `jq` read `env.NAME` instead.

## Before you share it

- `plugin-lint.sh` prints `OK`.
- It behaves with no network, with empty settings and with a wrong token.
- To add it to the store, open a pull request with the folder in `plugins/`, a `README.md` in the form the
  others use (the store preview is drawn from its **Sample output**), and `icon`, `category`, `quality` and
  `ramMb`. The lint prints the memory of one run: take the figure of an Apple silicon Mac, Intel ones need less.

The host is `src-tauri/src/plugins.rs`. If this page and the code disagree, the code is right: please report it.

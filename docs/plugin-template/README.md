# Plugin template

A minimal, correct Top Frame plugin: a manifest, one `sh` entry point, and nothing else. Copy this
folder, rename the copy to your plugin's id, and fill in the three files.

## What to replace

**`plugin.json`**

- `id` — lowercase letters, digits, `-` and `_` only, at most 64 characters. It **must equal the
  folder name** (the installer copies the package into a folder named after the id).
- `name` — shown in Settings and as the status-item tooltip, at most 120 characters.
- `description` — one line, at most 280 characters. No control characters (it must be one line).
- `entry` — a relative path to the executable, e.g. `run.sh` or `lib/run.sh`. No `..`, no symlinks.
- `refreshSeconds` — 15 to 86400 (default 60). How often the app may run it in the background.
- `timeoutSeconds` — 1 to 30 (default 10). The whole process group is killed after this.
- `environment` — the variables you want the user to fill in. Uppercase `A-Z`, `0-9`, `_`, at most 32.
  `PATH`, `HOME`, `TMPDIR`, `TOPFRAME_CACHE`, `TOPFRAME_CONFIG_DIR` and `DYLD_*`/`LD_*` are blocked —
  the app sets those itself.
- `permissions.network` — `true` only if the script makes network requests (loopback included).
- `permissions.data` — `true` only if the script reads Top Frame's own recordings. Read-only; the
  app never grants a write to them.
- `render` — `menu-bar`, `dashboard` or `both`.
- `urlScheme` — optional; one custom scheme your dropdown rows may open (e.g. `kiosk`).
- `open` — optional; `http(s)` link or your `urlScheme` for the Settings **Open** button.
- `guide` — optional; an `http(s)` link to your README.

**`run.sh`** — replace the body. Keep it POSIX `sh` unless you ship another interpreter. Print the
menu-bar title first, then `---`, then your rows. **Never print a secret** (a token, key or password).
If you cannot read a real value, print `not reported` — do not invent one. Exit 0 even when a value
is missing: a non-zero exit is treated as a crash.

## How to test

```sh
chmod +x run.sh                                        # the entry must be executable
sh -n run.sh                                           # syntax
../scripts/plugin-lint.sh .                            # full check (rename the folder to your id first)
topframe plugin install .                              # then install and enable it
```

The lint script runs the entry with the same fixed `PATH`, cache-shaped `HOME` and `TOPFRAME_CACHE`
the app uses, checks every output line against the row grammar, and re-runs it under a profile that
mirrors the app's sandbox. If it prints `OK <id>`, the plugin is installable.

Copy this folder and use it as the start of a new plugin; do not edit it in place if you want to
keep a clean reference.

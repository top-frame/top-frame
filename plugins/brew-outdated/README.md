# Homebrew updates

Counts the Homebrew formulae you installed that have a newer version.

Turn it on in **Settings › Plugins**. It refreshes every 6 hours.

## Sample output

```text
Brew 3
---
3 of 3 formulae have an update
ollama 0.20.2 → 0.40.25
poppler 26.04.0 → 26.12.0
Update them in Terminal with: brew upgrade
Casks and pinned formulae are not checked
```

## Good to know

- `brew` cannot run inside the plugin sandbox. The plugin reads the installed versions from Homebrew's folder and asks `formulae.brew.sh` for the current version of each one, every 6 hours.
- That means formulae.brew.sh, run by the Homebrew project, sees the names of the formulae you installed yourself. Do not turn it on if you do not want that.
- Only formulae from Homebrew's main collection that you installed yourself are checked. Dependencies, casks and other taps are not.
- Offline, it compares with the last answers.

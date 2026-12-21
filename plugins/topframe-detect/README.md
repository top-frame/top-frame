# Top Frame Detect

The menu-bar item says whether [Top Frame Detect](https://github.com/top-frame/topframe-detect) is
installed (`Detect`) or not (`Get Detect`). The dropdown links to its latest release and its guide.
`render` is `both`.

## Why it is useful

Top Frame Detect is a free, offline detector for AI-written text and AI-generated images from the
same project. This keeps it one click away from the menu bar, with its release page and guide.

## Install

```console
$ topframe plugin install plugins/topframe-detect
$ topframe plugin enable topframe-detect
```

## Sample output

```text
Detect
---
Top Frame Detect is installed
Open it from Applications to scan the clipboard and watched folders, offline
Latest release | href=https://github.com/top-frame/topframe-detect/releases/latest
How it works | href=https://github.com/top-frame/topframe-detect#readme
```

## What it reads

- Whether `Top Frame Detect.app` exists in `/Applications` or `~/Applications` (folder metadata only).

## Limits

The plugin sandbox keeps plugins away from the process list, the clipboard and other apps' files, so
this plugin cannot tell whether Detect is running, never scans anything and shows no scores. Scanning happens inside Top Frame Detect itself. No network
permission: the links open in your browser only when you click them.

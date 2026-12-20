# GitHub CI

Shows the latest GitHub Actions workflow run for one repository.

## What it shows

```text
CI failed
---
Repo: top-frame/top-frame
Workflow: CI
Status: completed (failure)
Branch: main
Updated: 2026-12-17T13:40:12Z
Latest run failure | color=red
Open run | href=https://github.com/top-frame/top-frame/actions/runs/123
```

The menu bar reads `CI ok` (completed + success), `CI failed`, `CI running`/`CI queued`, or
`CI none` when the repo has no runs at all.

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `GITHUB_TOKEN` | a GitHub token with `actions:read` (a classic `repo` token also works) | unset |
| `GITHUB_REPO` | the repository to watch, as `owner/repo` | `top-frame/top-frame` |

Set both in **Settings → Plugins → GitHub CI**. The token is stored in `.env.json` at mode `0600`,
shown as a password field, and is **never printed**: it goes only into the `Authorization` header,
and the token is a declared environment key, so Top Frame also redacts it from anything the plugin
prints.

**With no token the plugin still runs** and prints `set GITHUB_TOKEN in plugin settings` as a row —
it does not fail, and it does not fall back to an anonymous request.

## Permissions and limits

- `"permissions": { "network": true }` — required, for `api.github.com`.
- Refresh 300 s, timeout 10 s; `curl` gets `--max-time 8`. One request per run, the public REST API
  (`/repos/<repo>/actions/runs?per_page=1`).
- It shows the **latest** run only, and only for a repo the token can read; a 401/403/404 becomes a
  row naming the status code, never a fake status.
- It cannot follow a run in progress, show logs, or list other repos.

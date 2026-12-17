# GitHub notifications

Unread GitHub notification count for the token's account. `render` is `both`.

## What it shows

```text
GH 101
---
Unread notifications: 101
Read from Link header rel="last" (per_page=1)
Open notifications | href=https://github.com/notifications
```

With no token set:

```text
GH ?
---
set GITHUB_TOKEN in plugin settings
```

## Install

```console
$ topframe plugin install plugins/github-notifications
$ topframe plugin enable github-notifications
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `GITHUB_TOKEN` | a token with the `notifications` scope (a classic `repo` token also works) | unset |

Set it in **Settings → Plugins → GitHub notifications**. The token is stored in `.env.json` at mode
`0600`, shown as a password field, and is **never printed**: it goes only into the `Authorization`
header, and it is a declared environment key, so Top Frame also redacts it from anything the plugin
prints.

**With no token the plugin still runs** and prints `set GITHUB_TOKEN in plugin settings` as a row —
it does not fail, and it does not fall back to an anonymous request.

## How the count is read

One request: `/notifications?per_page=1`. With one item per page, the page number in the `Link`
header's `rel="last"` entry *is* the unread count, so no pagination walk is needed. GitHub sends no
`Link` header when there are zero notifications, so the returned array is counted instead — the row
then reads `Read from the returned array`.

## Permissions and limits

- `"permissions": { "network": true }` — required, for `api.github.com`. `curl --max-time 8`.
- Refresh 300 s, timeout 10 s.
- It shows the count only. It cannot list the notifications, open one, or mark anything read.
- A 401 (bad token or missing scope), 403 (no notifications access, or spent rate limit) or an
  unanswered request becomes a row naming what happened, never a fake count.

## Files

- `plugin.json` — manifest: refresh 300 s, timeout 10 s, network, no data access.
- `github-notifications.sh` — the entry script.

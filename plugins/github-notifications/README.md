# GitHub notifications

Your unread GitHub notifications.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
GitHub 3
---
Crash on launch · hello-world
Add a dark theme · hello-world
v2.1.0 · another-project
Open notifications | href=https://github.com/notifications
```

## Settings

| Setting | What it does |
| --- | --- |
| `GITHUB_TOKEN` | A classic token with the `notifications` scope. Required |

## Good to know

- GitHub does not offer this list to fine-grained tokens, so it has to be a [classic token](https://github.com/settings/tokens).
- Network: one request to `api.github.com` every 5 minutes.
- The token is stored on this Mac in a file only your user can read, and is sent only to GitHub.
- From 50 on it shows `50+`.

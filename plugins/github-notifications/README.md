# GitHub notifications

Your unread GitHub notifications.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
GitHub 3
---
Crash on launch · hello-world | href=https://github.com/octocat/hello-world/issues/7
Add a dark theme · hello-world | href=https://github.com/octocat/hello-world/pull/8
v2.1.0 · another-project
Open notifications | href=https://github.com/notifications
```

## Settings

| Setting | What it does |
| --- | --- |
| Access token (`GITHUB_TOKEN`) | A classic token with the `notifications` scope. Required |

## Good to know

- GitHub does not offer this list to fine-grained tokens, so it has to be a [classic token](https://github.com/settings/tokens).
- Network: one request to `api.github.com` every 5 minutes.
- The token is stored on this Mac in a file only your user can read, and is sent only to GitHub.
- A click on an issue, a pull request, a commit or a discussion opens it. The others are in the list behind Open notifications.
- From 50 on it shows `50+`.

# GitHub Actions

Whether the latest GitHub Actions run of a repository passed.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
CI ok
---
Passed: Tests on main
Fix the battery row on Intel Macs
octocat/hello-world · 21 Dec, 21:30
Open this run | href=https://github.com/octocat/hello-world/actions
```

## Settings

| Setting | What it does |
| --- | --- |
| `GITHUB_REPO` | `owner/name` of the repository. Default `top-frame/top-frame` |
| `GITHUB_TOKEN` | Optional for public repositories. For private ones: a token that may read Actions |

## Good to know

- Network: one request to `api.github.com` every 5 minutes. Without a token GitHub allows 60 requests per hour for your whole network.
- It shows the newest run of any workflow on any branch.
- The token is stored on this Mac in a file only your user can read, and is sent only to GitHub.

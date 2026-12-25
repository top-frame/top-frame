# GitHub Actions

Whether the GitHub Actions runs of the newest commit of a repository passed.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
CI failed
---
Failed: Tests on main | color=red | href=https://github.com/octocat/hello-world/actions/runs/1
Passed: Website on main | href=https://github.com/octocat/hello-world/actions/runs/2
Fix the battery row on Intel Macs
octocat/hello-world · 21 Dec, 21:30
All runs | href=https://github.com/octocat/hello-world/actions
```

## Settings

| Setting | What it does |
| --- | --- |
| Repository (`GITHUB_REPO`) | `owner/name` of the repository. Default `top-frame/top-frame` |
| Branch (`GITHUB_BRANCH`) | Optional: look at this branch only, for example `main` |
| Access token (`GITHUB_TOKEN`) | Optional for public repositories. For private ones: a token that may read Actions |

## Good to know

- Network: one request to `api.github.com` every 5 minutes. Without a token GitHub allows 60 requests per hour for your whole network.
- A commit can start several workflows. One that failed counts, even when another one of the same commit passed. A workflow that ran twice counts by its latest run.
- The token is stored on this Mac in a file only your user can read, and is sent only to GitHub.

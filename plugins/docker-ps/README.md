# Docker containers

Counts your running Docker containers and lists them.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Docker 2
---
web · Up 3 hours (healthy)
db · Up 3 hours
```

## Settings

| Setting | What it does |
| --- | --- |
| `DOCKER_SOCKET` | Only for an unusual setup: full path of the Docker socket, with or without `unix://` in front |

## Good to know

- Works with Docker Desktop, OrbStack, Colima and Rancher Desktop. It asks the local Docker socket and only reads.
- The network permission is needed because a Docker socket counts as network in the plugin sandbox. The plugin contacts nothing else.
- Containers on another machine (a remote Docker context) are not shown.

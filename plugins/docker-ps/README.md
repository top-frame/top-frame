# Docker containers

Counts your running Docker containers and lists them.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Docker 2, 1 failing
---
web · Up 3 hours (unhealthy) | color=red
db · Up 3 hours
```

## Settings

| Setting | What it does |
| --- | --- |
| Docker socket (`DOCKER_SOCKET`) | Only for an unusual setup: full path of the Docker socket, with or without `unix://` in front |

## Good to know

- Works with Docker Desktop, OrbStack, Colima and Rancher Desktop. It asks the local Docker socket and only reads.
- The network permission is needed because a Docker socket counts as network in the plugin sandbox. The plugin contacts nothing else.
- A container is failing when its health check fails, or when Docker keeps starting it again.
- Containers on another machine (a remote Docker context) are not shown.

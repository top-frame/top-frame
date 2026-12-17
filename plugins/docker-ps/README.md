# Running containers

Shows how many Docker containers are running, in the menu bar and on the dashboard.

## What it shows

```text
Docker 2
---
Running containers: 2
web
db
```

Up to three names are listed, one per row. The count comes from
`docker ps --format '{{.Names}}'`, counted line by line.

## Permissions and limits

- `"permissions": { "network": false }`. Docker's daemon socket is a socket, and sockets need the
  network permission, which this plugin does not ask for — so on a sandboxed run docker usually
  cannot be reached and the plugin says so instead of guessing.
- No environment keys. Refresh 60 s, timeout 10 s.
- Honest rows, never errors: `Docker CLI is not installed` when there is no `docker` in the fixed
  `PATH`, and `Docker is not reachable` when the CLI exists but `docker ps` fails. Neither is
  reported as a container count of zero.
- It cannot show containers from a remote context, or start/stop anything.

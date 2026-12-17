# Port check

Is `host:port` reachable, and how long did the connect take? `render` is `both`.

## What it shows

```text
up 97ms
---
Host: 1.1.1.1
Port: 443
Latency: 97 ms (last of 3 checks) | color=green
Last check: 19:30:41 UTC
Recent (this run): up · up · up
```

A refused or timed-out connect is `down`:

```text
down
---
Host: 10.255.255.1
Port: 443
Latency: not reported (the connect did not complete)
Last check: 19:30:58 UTC
Recent (this run): down · down · down
```

## Install

```console
$ topframe plugin install plugins/port-check
$ topframe plugin enable port-check
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `CHECK_HOST` | hostname or IP to connect to | `1.1.1.1` |
| `CHECK_PORT` | TCP port, 1–65535 | `443` |

Set both in **Settings → Plugins → Port check**.

## Permissions and limits

- `"permissions": { "network": true }` — required, and it covers loopback too, so `127.0.0.1` works
  only with this permission granted (which it is by default for this plugin).
- Refresh 60 s, timeout 8 s. Three probes per run, back to back, each bounded by `nc -z -G 2 -w 2`.
  Worst case is about 6.4 s, measured: a black-holed address (`10.255.255.1`) returns in 6.4 s under
  the app's sandbox, inside the 8 s timeout. It never hangs.
- **The streak is the three probes of this one run.** A plugin is a single run that exits, so a
  stored history would claim measurements that never happened — and a write to `$TOPFRAME_CACHE`
  cannot be read back anyway (write rule, no read rule). Three live probes are the honest version.
- It proves only that a **TCP connect** succeeded. A service that accepts connections and then
  fails, an expired certificate, a redirect, or a wrong vhost all still read `up`. UDP is not
  checked. A name that will not resolve reads `down`.
- `nc` is preferred; with no `nc` it falls back to a perl connect bounded by `alarm`. Latency comes
  from `perl`'s `Time::HiRes`; without perl the row says the timer is missing rather than rounding.
- The clock row carries a zone suffix because the sandbox cannot read the timezone database — inside
  it, `/bin/date` reports UTC. So the row reads `19:30:41 UTC`, not a local time that would be wrong.

## Files

- `plugin.json` — manifest: refresh 60 s, timeout 8 s, network, no data access.
- `port-check.sh` — the entry script.

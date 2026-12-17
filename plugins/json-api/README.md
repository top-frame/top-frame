# JSON API value

The general-purpose plugin: point it at any JSON URL, name the value you want with a dot-path, and it
prints that value in the menu bar. A unit suffix is optional.

## What it shows

With `JSON_API_URL=https://api.example.com/v1/weather`,
`JSON_API_PATH=data.metrics.temperature`, `JSON_API_UNIT=°C`:

```text
21.5°C
---
Value: 21.5°C
Path: data.metrics.temperature
URL: https://api.example.com/v1/weather
```

The value is rendered by its JSON type:

| JSON type | Rendering |
| --- | --- |
| number | `21.5` |
| string | the string itself |
| boolean | `true` / `false` |
| array, up to 4 scalars | `[1, 2, 3]` |
| longer array | `[12 items] 1, 2, 3, ...` |
| object | `{3 keys} id, name, status` |
| `null` or a path that is absent | an honest row, never a blank (below) |

A digit segment is an array index, so `items.0.name` reads the first element's `name`.
Keys that contain a `.` cannot be addressed (the dot is always a separator).

## The env keys

- `JSON_API_URL` — **required**. Must start with `http://` or `https://`. Anything else is refused
  rather than fetched.
- `JSON_API_PATH` — **required**. A dot-path from the JSON root, e.g. `data.metrics.temperature`.
  An empty path is refused: use `data` to read a whole top-level object.
- `JSON_API_UNIT` — **optional**. Printed straight after the value, in the menu bar and the Value row.

The `URL:` row and every failure row show the URL **without its query string**. A query string is the
one place a URL carries a key, and output is stored in Top Frame's state file, so only
`scheme://host/path` is ever printed. The request itself uses the full URL you configured.

## Degraded messages, one per failure

Nothing is ever invented. Each failure has its own row:

| Situation | Menu bar | Row |
| --- | --- | --- |
| `JSON_API_URL` unset | `json-api ?` | `set JSON_API_URL ...` |
| URL not http(s) | `json-api ?` | `JSON_API_URL must start with http:// or https://` |
| `JSON_API_PATH` unset | `json-api ?` | `set JSON_API_PATH (for example data.metrics.temperature) ...` |
| URL answers, no such path | `json-api ?` | `No value at that path in <url>` |
| URL unreachable | `json-api ?` | `<url> did not answer (offline, DNS blocked, or not reachable)` |
| URL answers non-200 | `json-api ?` | `<url> answered HTTP 500 (not a JSON 200)` |
| body is not JSON | `json-api ?` | `<url> answered, but its body is not JSON this jq can read` |
| `jq` missing | `json-api ?` | `jq is missing, so the JSON reply cannot be read` |

## Parsing, and why jq

Inside the plugin sandbox the fixed `PATH` has `jq`, `curl` and `perl` that work, but **`python3`
does not**: `/usr/bin/python3` is an xcrun shim whose first load is blocked, and `node` is not on the
plugin `PATH` at all. `jq` is therefore the parser, and it is the same tool the other networked
plugins use. If it were ever missing the plugin says so (last row above) instead of guessing.

## Permissions and settings

- `"permissions": { "network": true }` — required; the plugin makes exactly one HTTP request per run.
- Refresh 120 s, timeout 10 s.
- The response body is kept in memory only; nothing is written to the cache.

## What it cannot do

- One value per plugin instance. Two values means two installs with different `JSON_API_PATH`s (a
  folder install can be copied, or the manifest's `id` changed).
- No request headers, auth, POST bodies or query building. It is a `GET` of a fixed URL.
- No JSONPath, wildcards or filtering — only a literal dot-path.
- It does not follow a value that arrives as a JSON string containing JSON; a string is printed as
  it stands.

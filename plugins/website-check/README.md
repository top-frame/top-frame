# Website check

Whether your websites answer without an error, how fast, and since when one is down.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
example.org down
---
example.org/health: down since 21 Dec, 14:05, error 503 | color=red | href=https://example.org/health
example.com: up, 84 ms | href=https://example.com
```

## Settings

| Setting | What it does |
| --- | --- |
| Websites (`CHECK_SITES`) | Up to eight web addresses, separated by commas. `https://` is added when there is none. Required |

## Good to know

- A site is up when it answers with anything but an error. One that asks for a sign-in, or for fewer requests, is up too, and the row says so.
- Redirects are followed. The time is that of the whole request, from this Mac.
- When not one of several sites answers, it says that this Mac looks offline and blames none of them.
- Network: one request to each address every 5 minutes. For a server that is not a website, use Server check.

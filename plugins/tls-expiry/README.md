# Certificate expiry

Days until a website's certificate expires, so yours never does by surprise.

Turn it on in **Settings › Plugins**. It refreshes every 6 hours.

## Sample output

```text
Cert 37d
---
example.com: valid until 27 Jan 2027, 37 days left
```

## Settings

| Setting | What it does |
| --- | --- |
| `TLS_HOST` | Host name, for example `example.com`. Default `github.com` |

## Good to know

- The row turns red under 14 days.
- Network: one connection to port 443 of that host every 6 hours. Other ports are not checked.

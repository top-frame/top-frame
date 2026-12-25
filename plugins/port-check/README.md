# Server check

Whether a server answers on one port, and how fast.

Turn it on in **Settings › Plugins**. It refreshes every 1 minute.

## Sample output

```text
Up 14 ms
---
1.1.1.1 port 443 answers
22:33 · up, 14 ms
22:32 · up, 15 ms
22:31 · down
```

## Settings

| Setting | What it does |
| --- | --- |
| Server (`CHECK_HOST`) | Host name, IP address, or a web address you paste. Default `1.1.1.1` |
| Port (`CHECK_PORT`) | Port, for example `22` for SSH or `443` for a website. Default: the one in the address, or `443` |

## Good to know

- It opens one TCP connection per minute and closes it at once. That proves something is listening, not that the service behind it is healthy. For a website, Website check also sees errors.
- The last five results are kept in the plugin's own cache.
- For ping history with loss and jitter, use Ping in Top Frame's Network tab.

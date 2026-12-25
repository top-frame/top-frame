# Pi-hole

How many ads and trackers your Pi-hole blocked today.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
Blocked 1234
---
1234 of 9876 requests blocked today (12.5%)
Blocking is on
Open Pi-hole | href=http://pi.hole/admin/
```

## Settings

| Setting | What it does |
| --- | --- |
| Pi-hole address (`PIHOLE_URL`) | Address of the Pi-hole, for example `http://pi.hole` or `http://192.168.1.2`. Required |
| Password or API token (`PIHOLE_TOKEN`) | Pi-hole 6: your password, or better an app password. Pi-hole 5: the API token |

## Good to know

- Works with Pi-hole 5 and 6. The version 6 part was tested against a stand-in server built from its documentation, not a real Pi-hole.
- Network: only the address you set, every 5 minutes. With `http://` the password crosses your local network unencrypted; use `https://` if your Pi-hole offers it.
- Each session is closed again after the check.

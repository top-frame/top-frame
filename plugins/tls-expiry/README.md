# Certificate expiry

Days until the certificates of your servers expire, so none does by surprise.

Turn it on in **Settings › Plugins**. It refreshes every 6 hours.

## Sample output

```text
Cert 37d
---
example.com: valid until 27 Jan 2027, 37 days left
mail.example.com:993: valid until 20 Mar 2027, 89 days left
```

## Settings

| Setting | What it does |
| --- | --- |
| Servers (`TLS_HOST`) | Up to five host names, separated by commas. Add the port if it is not 443: `mail.example.com:993`. Default `github.com` |

## Good to know

- The row turns red under 14 days.
- The menu bar shows the certificate that expires first.
- While a server does not answer, the date it had last is shown, and when that was.
- The port must speak TLS from the start: 443, 465, 993 and 8443 usually do, 25 and 587 do not.
- Network: one connection to each server every 6 hours.

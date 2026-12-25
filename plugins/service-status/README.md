# Service status

Whether the services you depend on report a problem right now, so you know it is not you.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
GitHub outage
---
GitHub: Partial System Outage | color=red | href=https://www.githubstatus.com/
Incident: Delays in starting Actions runs
Claude: All Systems Operational | href=https://status.claude.com/
Cloudflare Status: All Systems Operational | href=https://www.cloudflarestatus.com/
```

## Settings

| Setting | What it does |
| --- | --- |
| Services (`STATUS_SERVICES`) | Up to eight services, separated by commas. Default `github` |

It knows these names: `github`, `claude`, `openai`, `cloudflare`, `discord`, `npm`, `vercel`, `netlify`, `atlassian`, `bitbucket`, `zoom`, `dropbox`, `reddit`, `figma`, `notion`, `linear`, `sentry`, `digitalocean`, `python`, `docker`, `twilio`, `supabase`, `1password` and `rubygems`. For any other service enter the host name of its status page, for example `status.example.com`.

## Good to know

- It shows what the service itself reports. That can lag behind a real outage by some minutes.
- A status page works when it is made with Atlassian Statuspage, as most are: `/api/v2/status.json` on it then answers.
- Network: one small request to each status page every 5 minutes, and a second one only to those that report a problem.

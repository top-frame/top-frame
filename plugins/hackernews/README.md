# Hacker News

The top story on Hacker News: its score in the menu bar, the top five with points and comments in
the dropdown. `render` is `both`.

## What it shows

```text
HN 188
---
Top story · 188 points · 117 comments
Mistral 5 Nano and Flash · 188 pts · 117 comments | href=https://mistral.ai/news/mistral-5/
Bill C-22's passage is a generational mistake · 887 pts · 241 comments | href=https://openmedia.org/press/item/bill-c-22s-passage-is-a-generational-mistake
OpenCode ditches Electron for native Rust: up to 100x faster, 40 MB RAM · 599 pts · 305 comments | href=https://opencode.ai/changelog/v2.6.0
Claude Conjectures · 239 pts · 115 comments | href=https://www.anthropic.com/conjectures
1Password Autofill Leaked Name, Email and Card Digits · 70 pts · 45 comments | href=https://www.terra.security/blog/1leak-1password-autofill-leak
```

The menu bar is `HN <score>` for the **top-ranked** story. Hacker News ranks its own front page, so
that story is not always the highest-scoring one — position 2 above has more points than position 1.
Text posts (Ask HN and the like) have no external URL, so their row links to the Hacker News thread.

## Install

```console
$ topframe plugin install plugins/hackernews
$ topframe plugin enable hackernews
```

## Settings

None. The Firebase API at `hacker-news.firebaseio.com` needs no key and no account.

## Permissions and limits

- `"permissions": { "network": true }` — required.
- Refresh 600 s, timeout 10 s. Two requests per run: the ranked id list, then one `curl` carrying all
  five item URLs (concatenated JSON objects, read by `jq` as one stream). `--max-time` is 4 s and 5 s
  so the worst case stays under the timeout.
- It shows the top five only, and the point/comment counts as of that run. It cannot open a story
  page's comments inline, list a story below the fifth, or rank by points itself.
- A run of the ranked id list is kept in `$TOPFRAME_CACHE`, but the sandbox gives the cache a write
  rule and no read rule, so the plugin cannot read it back and refetches the list each run. The write
  is kept because the TTL would start working unchanged if that read rule ever widens.

## Files

- `plugin.json` — manifest: refresh 600 s, timeout 10 s, network, no data access.
- `hackernews.sh` — the entry script.

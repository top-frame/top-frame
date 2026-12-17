# Crypto price

BTC and ETH price with their 24-hour change, from CoinGecko's keyless `simple/price` endpoint.
The bar shows one coin and its move; the dropdown shows both coins and when the reading was taken.
`render` is `both`, so the same rows appear on the dashboard.

## Install

```console
$ topframe plugin install plugins/crypto-price
$ topframe plugin enable crypto-price
```

## What it shows

```text
BTC +5.6%
---
Bitcoin: $45,972 · +5.6%
Ethereum: $1,486 · +10.6%
Reading: Dec 17 19:29 UTC
CoinGecko · Bitcoin | href=https://www.coingecko.com/en/coins/bitcoin
```

A losing coin (and a cached reading) turns red. Offline, the last good reading is shown with its
age:

```text
BTC +5.6%
---
Bitcoin: $45,972 · +5.6%
Ethereum: $1,486 · +10.6%
Reading: Dec 17 19:29 UTC · cached 39s ago | color=red
```

With no usable reading at all:

```text
Crypto n/a
---
Price unavailable (CoinGecko did not answer; no usable cached reading)
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `CRYPTO_COIN` | which coin the **bar** shows: `BTC` or `ETH` | `BTC` |

Anything other than `BTC`/`ETH` falls back to `BTC` and adds a red row saying so. Both coins are
always in the dropdown; the setting only chooses the bar.

Set it in **Settings → Plugins → Crypto price**.

## Permissions and limits

- `"permissions": { "network": true }` — one request to `api.coingecko.com` per run.
- Refresh 300 s, timeout 10 s; `curl --max-time 8`, so a dead network cannot run past the timeout.
- The last good response is written to `$TOPFRAME_CACHE/crypto-price.json` and read back when the
  network fails (the app's sandbox allows that read back). If it cannot be read, the run says
  `Price unavailable` — it never shows a made-up number.
- Reading times are printed in UTC on purpose: inside the plugin sandbox the Mac's local timezone
  is not readable, so a local clock would silently drift to UTC anyway. A label beats a wrong hour.
- Keyless: there is no token, so nothing secret can leak.

## What it cannot do

- No historical chart, market cap or per-coin volume — only the two prices and the 24 h change.
- The free CoinGecko tier rate-limits (HTTP 429) under rapid polling; the plugin then shows the
  cached reading rather than pretending the fetch succeeded.
- It cannot show a coin other than BTC/ETH without a code change.

## Files

- `plugin.json` — manifest: refresh 300 s, timeout 10 s, network, `CRYPTO_COIN`.
- `crypto-price.sh` — the entry script.

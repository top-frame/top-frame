# Plugin pack: data

Three **folder plugins** for Top Frame 4.0, all keyless, all `sandbox-exec`-safe, all matching
the stdout row grammar in [docs/PLUGINS.md](docs/PLUGINS.md). Each needs
`"permissions": { "network": true }` and none asks for `permissions.data`, so no plugin here can
touch your recorded history.

| id | what it shows | refresh | permissions | env keys | what it cannot do |
| --- | --- | --- | --- | --- | --- |
| `crypto-price` | the bar shows BTC or ETH with its 24 h move (`BTC +5.6%`); the dropdown shows **both** coins with price + 24 h change and when the reading was taken | 300 s | `network` | `CRYPTO_COIN` (`BTC`\|`ETH`, default `BTC`) — which coin the **bar** shows | no history, market cap or volume; only BTC/ETH; CoinGecko's free tier rate-limits (HTTP 429), and the plugin then shows the cached reading instead of guessing |
| `stocks-watch` | the bar shows the first ticker's day move (`AAPL +0.7%`); the dropdown lists every ticker with price + day change | 300 s | `network` | `STOCKS_TICKERS` (comma-separated, default `AAPL,MSFT`) | no intraday chart, volume, market cap or after-hours price; max 8 tickers per run; Yahoo rate-limits (HTTP 429) and there is no second source |
| `daylight` | the bar shows the daylight remaining today (`2h 1m`; `Sun down` after sunset); the dropdown shows location, sunrise, sunset and daylight length | 3600 s | `network` | `DAYLIGHT_LOCATION` (a city name, **no default** — unset prints a prompt row) | **no golden hour** (Open-Meteo publishes no such field); one place, today only; no moon phase or twilight bands |

Everything is keyless: there is no token to leak. Unavailable data is a row, never an invented
number, and every path exits 0.

## Install

```console
$ topframe plugin install plugins/crypto-price
$ topframe plugin install plugins/stocks-watch
$ topframe plugin install plugins/daylight
```

Then `topframe plugin enable <id>` (a folder installs **disabled**). Set the env key in
**Settings → Plugins → <name>**.

## Sources

- `crypto-price` — `https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum&vs_currencies=usd&include_24hr_change=true`
- `stocks-watch` — Yahoo chart JSON, `https://query1.finance.yahoo.com/v8/finance/chart/<TICKER>?range=1d&interval=1d`.
  Stooq's CSV endpoint was probed first and answered with Stooq's own *"page does not exist"* HTML, not a CSV; Yahoo needs a minimal `Mozilla/5.0` User-Agent (without a UA its edge returns `429`).
- `daylight` — `https://geocoding-api.open-meteo.com/v1/search?name=<city>` then
  `https://api.open-meteo.com/v1/forecast?latitude=..&longitude=..&daily=sunrise,sunset&timezone=auto`.

## Notes

- `crypto-price` caches the last good reading in `$TOPFRAME_CACHE` and shows its age when the
  network fails; if that cache cannot be read back it prints `Price unavailable`. `stocks-watch` and
  `daylight` keep no cache — a failed fetch is reported as such.
- Reading times in `crypto-price` are printed in **UTC** on purpose: the plugin sandbox cannot read
  the Mac's local timezone, so a local clock would silently drift to UTC anyway.
- Air quality is **not** in this pack: it is being added as a built-in Weather feature alongside the
  location setting, rather than shipped as a plugin.

## Verifying a plugin

```console
$ sh scripts/plugin-lint.sh plugins/<id>     # prints "OK <id>"
```

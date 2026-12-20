# Stocks watch

A watchlist of tickers with price and day change. The bar shows the first ticker's move; the
dropdown lists all of them. `render` is `both`, so the same rows appear on the dashboard.

## Install

```console
$ topframe plugin install plugins/stocks-watch
$ topframe plugin enable stocks-watch
```

## What it shows

```text
AAPL +0.7%
---
AAPL: $328.80 · +0.68%
MSFT: $439.01 · +3.96%
Quotes: Yahoo Finance chart API
```

A losing ticker turns red. A ticker Yahoo does not know gets an honest row instead of a guess:

```text
Stocks ?
---
NOPEXXZZ: No data found, symbol may be delisted
AAPL: $328.69 · +0.65%
Quotes: Yahoo Finance chart API
```

## Settings

| Variable | Meaning | Default |
| --- | --- | --- |
| `STOCKS_TICKERS` | comma-separated tickers, in the order you want them listed | `AAPL,MSFT` |

Set it in **Settings → Plugins → Stocks watch**. Uppercase, lowercase and spaces are tolerated
(`aapl, msft` works). At most 8 tickers per run; the rest get a `not checked` row.

## Where the quotes come from

Stooq's CSV endpoint (`https://stooq.com/q/l/?s=aapl.us&f=sd2t2ohlcv&h&e=csv`) was probed from this
network first and returned Stooq's own *"the page you requested does not exist"* page, not a CSV, so
the plugin uses Yahoo's chart JSON instead:

```text
https://query1.finance.yahoo.com/v8/finance/chart/AAPL?range=1d&interval=1d
```

Yahoo needs a `User-Agent`; with none — or with a long desktop-browser UA — its edge answers `429`.
A minimal `Mozilla/5.0` answers `200`. One request per ticker, all inside a 7 s budget.

## Permissions and limits

- `"permissions": {"network": true}` — one request per ticker to `query1.finance.yahoo.com`.
- Refresh 300 s, timeout 10 s. Per-request `curl --max-time 3`, and the run stops fetching once it
  has spent 7 s, so a hanging network cannot run the plugin past its timeout. Tickers it never
  reached say `not checked`.
- Price comes from `regularMarketPrice`; the change from `regularMarketChangePercent`, or computed
  from `chartPreviousClose` when Yahoo omits the percent. Rounding is display-only (`$328.80`,
  `+0.68%`).
- No token is needed and none is printed.
- No cache: a failed fetch is reported as such, never back-filled from an old quote.

## What it cannot do

- No intraday chart, volume, market cap or after-hours price — day price and day change only.
- Yahoo rate-limits rapid polling (HTTP 429) and the row says so; there is no second source.
- Non-US listings work only if Yahoo knows the symbol (`AAPL`, `^GSPC`, `7203.T`, …); the plugin
  passes your list through as-is.

## Files

- `plugin.json` — manifest: refresh 300 s, timeout 10 s, network, `STOCKS_TICKERS`.
- `stocks-watch.sh` — the entry script.

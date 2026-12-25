# Stocks

Prices and today's change for up to eight shares, funds, indexes or currency pairs.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
AAPL +1.26%
---
AAPL: $342.01 · +1.26%
BMW.DE: €60.00 · +2.49%
TSCO.L: GBp 529.40 · -0.82% | color=red
Yahoo Finance, change since the previous close
```

## Settings

| Setting | What it does |
| --- | --- |
| Symbols (`STOCKS_TICKERS`) | Symbols as Yahoo Finance writes them, separated by commas. The first one is in the menu bar. Default `AAPL,MSFT` |

## Good to know

- Network: one request per symbol to `query1.finance.yahoo.com` every 5 minutes. No key.
- Yahoo offers this data without a promise that it keeps working, and answers with an error when asked too often.
- While offline it shows the last prices and when they are from.
- Prices can be delayed. Not investment advice.

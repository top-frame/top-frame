# Crypto price

Bitcoin and Ether in US dollars with the change over 24 hours.

Turn it on in **Settings › Plugins**. It refreshes every 5 minutes.

## Sample output

```text
BTC -3.9%
---
Bitcoin: $44,801 · -3.9% | color=red
Ether: $1,473 · -4.8% | color=red
Change over 24 hours, as of 22:34
CoinGecko | href=https://www.coingecko.com/en/coins/bitcoin
```

## Settings

| Setting | What it does |
| --- | --- |
| `CRYPTO_COIN` | `BTC` or `ETH`: the coin in the menu bar. Default `BTC` |

## Good to know

- Network: one request to `api.coingecko.com` every 5 minutes. No key.
- While offline it shows the last prices and when they are from.
- Not investment advice, and not a real-time price.

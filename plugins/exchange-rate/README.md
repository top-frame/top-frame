# Exchange rates

What your currency is worth in others, both ways.

Turn it on in **Settings › Plugins**. It refreshes every 3 hours.

## Sample output

```text
USD 0.93502 EUR
---
1 USD = 0.93502 EUR · 1 EUR = 1.0695 USD
1 USD = 0.78278 GBP · 1 GBP = 1.2775 USD
1 USD = 161.95 JPY · 1 JPY = 0.0061746 USD
Rates of 24 Dec 2026
European Central Bank | href=https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html
```

## Settings

| Setting | What it does |
| --- | --- |
| Your currency (`RATE_FROM`) | Your currency, as a code. Default `USD` |
| Other currencies (`RATE_TO`) | Up to eight other currencies, separated by commas. The first one is in the menu bar. Default `EUR,GBP,JPY` |

## Good to know

- These are the reference rates the European Central Bank publishes once per working day, for about 30 currencies. A bank or a card adds its own margin.
- For a rate during the day, use Stocks with a symbol such as `EURUSD=X`.
- Network: one request to `api.frankfurter.dev` every 3 hours. No key. It is not told which currencies you look at.
- While offline it shows the last rates and their date.

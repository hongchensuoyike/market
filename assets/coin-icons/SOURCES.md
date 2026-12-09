# Coin icons

One file per ticker, matched case-insensitively against the exchange's base asset:
`<ticker>.svg` first, then `<ticker>.png`. A multiplier ticker falls back to the coin
(`1000PEPE` -> `pepe`, `1MBABYDOGE` -> `babydoge`); a ticker with no file draws a monogram.

Built from these open-source repositories by `scripts/fetch-coin-icons.ps1`:

| Source | Licence | Used for |
|---|---|---|
| [0xa3k5/web3icons](https://github.com/0xa3k5/web3icons) | MIT | `tokens/branded/*.svg`, keyed by ticker |
| [spothq/cryptocurrency-icons](https://github.com/spothq/cryptocurrency-icons) | CC0-1.0 | `svg/color/*.svg`, tickers web3icons lacks |
| [ErikThiart/cryptocurrency-icons](https://github.com/ErikThiart/cryptocurrency-icons) | MIT | 64 px PNGs, tickers neither SVG set has |

The script downloads the tickers Binance and OKX list today and only files those, so this
directory is a snapshot, not a full icon library. Each logo is the trademark of its project and
is bundled only for this personal viewer.
# Coin icons

One file per ticker, matched case-insensitively against the row's badge:

- a **pair** by its base ticker (`BTC`, `1000PEPE`), with a multiplier ticker falling back to
  the coin (`1000PEPE` -> `pepe`, `1MBABYDOGE` -> `babydoge`);
- a **listed share or index** by the name its source gives it (`苹果`, `上证指数`) — the code is
  the line under the title, not the art's key.

`<ticker>.svg` wins over `<ticker>.png`. A badge with no file draws a monogram.

Crypto art comes from these open-source repositories, refilled by
`scripts/fetch-coin-icons.ps1`:

| Source | Licence | Used for |
|---|---|---|
| [0xa3k5/web3icons](https://github.com/0xa3k5/web3icons) | MIT | `tokens/branded/*.svg`, keyed by ticker |
| [spothq/cryptocurrency-icons](https://github.com/spothq/cryptocurrency-icons) | CC0-1.0 | `svg/color/*.svg`, tickers web3icons lacks |
| [ErikThiart/cryptocurrency-icons](https://github.com/ErikThiart/cryptocurrency-icons) | MIT | 64 px PNGs, tickers neither SVG set has |

The script downloads the tickers Binance and OKX list today and only files those, so this
directory is a snapshot, not a full icon library. Each logo is the trademark of its project and
is bundled only for this personal viewer.

The indices the script cannot cover are drawn by hand, in the app's own flat style (a disc in
the market's colour with one white mark): `上证指数` (red, arrow), `深证成指` (blue, bars),
`纳斯达克` (cyan, wave) and `道琼斯` (navy, factory). Adding one is dropping the file into this
directory and rebuilding; no script edit is needed.

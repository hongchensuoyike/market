//! Exchange adapters and the one registry the rest of the app talks to.
//!
//! Only public market data. Each adapter owns its own metadata cache; a failed exchange is
//! reported separately so the other one keeps working.

pub(crate) mod binance;
pub(crate) mod coingecko;
pub(crate) mod eastmoney;
pub(crate) mod okx;

use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;

use crate::model::{
    Candle, ExchangeId, FetchError, Interval, Quote, SearchHit, Watched, year_candles,
};

pub use binance::Binance;
pub use coingecko::CoinGecko;
pub use eastmoney::Eastmoney;
pub use okx::Okx;

#[derive(Clone, Debug, Default)]
pub struct SearchOutcome {
    pub hits: Vec<SearchHit>,
    pub errors: Vec<(ExchangeId, FetchError)>,
}

#[derive(Clone, Debug, Default)]
pub struct FeedOutcome {
    pub quotes: Vec<(String, Quote)>,
    pub errors: Vec<(ExchangeId, FetchError)>,
}

pub struct Registry {
    binance: Binance,
    okx: Okx,
    /// One adapter for both stock sources: a US listing and a Chinese one are the same
    /// portal, the same request shape and the same id space (105.AAPL, 1.600000).
    eastmoney: Eastmoney,
    coingecko: CoinGecko,
}

/// How many market-cap leaders the markets tab shows in one page.
pub const TOP_ROWS: usize = 100;

impl Registry {
    pub fn new() -> Self {
        let mut builder = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .user_agent("market/0.1 (personal)");
        // Respect the usual outbound proxy variables; no in-app proxy settings page.
        if let Some(proxy) = proxy_from_env() {
            builder = builder.proxy(Some(proxy));
        }
        let agent = builder.build().new_agent();
        Self {
            binance: Binance::new(agent.clone()),
            okx: Okx::new(agent.clone()),
            eastmoney: Eastmoney::new(agent.clone()),
            coingecko: CoinGecko::new(agent),
        }
    }

    /// Warm the contract lists after the first frame. Failures are ignored; a later search
    /// retries the fetch.
    pub fn prefetch(&self) {
        let _ = self.binance.instruments();
        let _ = self.okx.instruments();
        // The markets tab opens instantly when the ranking and the contract list are warm.
        let _ = self.market_rows();
    }

    /// The markets tab: Binance's top coins by market cap, in rank order. The ranking comes
    /// from CoinGecko (Binance has no market-cap field); the pairs are Binance's own, so a
    /// coin the exchange does not trade is skipped and the next one fills the page.
    pub fn market_rows(&self) -> Result<Vec<Watched>, FetchError> {
        let rank = self.coingecko.rank()?;
        let instruments = self.binance.instruments()?;
        Ok(rows_from_rank(&rank, &instruments, TOP_ROWS))
    }

    pub fn search(&self, query: &str, enabled: &[ExchangeId]) -> SearchOutcome {
        let mut out = SearchOutcome::default();
        for exchange in enabled {
            let result = match exchange {
                ExchangeId::Binance => self.binance.search(query, 15),
                ExchangeId::Okx => self.okx.search(query, 15),
                ExchangeId::UsStock | ExchangeId::CnStock | ExchangeId::Index => {
                    self.eastmoney.search(query, *exchange, 15)
                }
            };
            match result {
                Ok(hits) => out.hits.extend(hits),
                Err(error) => out.errors.push((*exchange, error)),
            }
        }
        if out.hits.len() > 30 {
            out.hits.truncate(30);
        }
        out
    }

    /// One K-line series for one pair and interval, oldest candle first. A year is requested
    /// as UTC months and folded into one candle per year; 300 months is 25 years, inside OKX's
    /// per-request maximum, and no listed pair is older than that.
    pub fn candles(
        &self,
        exchange: ExchangeId,
        symbol: &str,
        interval: Interval,
        limit: usize,
    ) -> Result<Vec<Candle>, FetchError> {
        const YEAR_MONTHS: usize = 300;
        let limit = if interval == Interval::Year {
            YEAR_MONTHS
        } else {
            limit
        };
        let candles = match exchange {
            ExchangeId::Binance => self.binance.candles(symbol, interval, limit),
            ExchangeId::Okx => self.okx.candles(symbol, interval, limit),
            ExchangeId::UsStock | ExchangeId::CnStock | ExchangeId::Index => {
                self.eastmoney.candles(symbol, interval, limit)
            }
        }?;
        Ok(if interval == Interval::Year {
            year_candles(candles)
        } else {
            candles
        })
    }

    pub fn feed(&self, rows: &[Watched], enabled: &[ExchangeId]) -> FeedOutcome {
        let mut out = FeedOutcome::default();
        for exchange in enabled {
            let rows: Vec<Watched> = rows.iter().filter(|row| row.exchange == *exchange).cloned().collect();
            if rows.is_empty() {
                continue;
            }
            let result = match exchange {
                ExchangeId::Binance => self.binance.quotes(&rows),
                ExchangeId::Okx => self.okx.quotes(&rows),
                ExchangeId::UsStock | ExchangeId::CnStock | ExchangeId::Index => {
                    self.eastmoney.quotes(&rows)
                }
            };
            match result {
                Ok(quotes) => out.quotes.extend(quotes),
                Err(error) => out.errors.push((*exchange, error)),
            }
        }
        out
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn shared() -> Arc<Registry> {
    Arc::new(Registry::new())
}

/// The first `limit` ranked tickers Binance trades against USDT, in rank order. A coin with no
/// USDT spot pair is skipped rather than quoted against another asset.
pub(crate) fn rows_from_rank(rank: &[String], instruments: &[binance::Instrument], limit: usize) -> Vec<Watched> {
    let mut by_base = std::collections::HashMap::with_capacity(instruments.len());
    for instrument in instruments {
        if instrument.quote == "USDT" {
            by_base.entry(instrument.base.as_str()).or_insert(instrument);
        }
    }
    let mut out = Vec::with_capacity(limit.min(rank.len()));
    for symbol in rank {
        let Some(instrument) = by_base.get(symbol.as_str()) else {
            continue;
        };
        out.push(Watched::new(
            ExchangeId::Binance,
            instrument.symbol.clone(),
            instrument.base.clone(),
            instrument.quote.clone(),
        ));
        if out.len() == limit {
            break;
        }
    }
    out
}

fn proxy_from_env() -> Option<ureq::Proxy> {
    ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .and_then(|url| ureq::Proxy::new(&url).ok())
}

fn get_json<T: serde::de::DeserializeOwned>(
    agent: &Agent,
    url: &str,
    query: &[(&str, &str)],
) -> Result<T, FetchError> {
    let mut request = agent.get(url).header("accept", "application/json");
    for (key, value) in query {
        request = request.query(*key, *value);
    }
    let mut response = request.call().map_err(map_ureq)?;
    // Binance's exchangeInfo is ~18 MB decompressed; the default reader caps bodies at
    // 10 MB. Every endpoint here is small except that one, so one generous ceiling is fine.
    let text = response
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| FetchError::Network)?;
    serde_json::from_str(&text).map_err(|_| FetchError::Parse)
}

fn map_ureq(error: ureq::Error) -> FetchError {
    match error {
        ureq::Error::StatusCode(code) if code == 429 || code == 418 => FetchError::Rate,
        ureq::Error::StatusCode(code) => FetchError::Http(code),
        ureq::Error::Timeout(_) => FetchError::Timeout,
        _ => FetchError::Network,
    }
}
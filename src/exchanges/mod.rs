//! Exchange adapters and the one registry the rest of the app talks to.
//!
//! Only public market data. Each adapter owns its own metadata cache; a failed exchange is
//! reported separately so the other one keeps working.

pub(crate) mod binance;
pub(crate) mod eastmoney;
pub(crate) mod okx;

use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;

use crate::model::{
    Candle, ExchangeId, FetchError, Interval, Quote, SearchHit, Watched, year_candles,
};

pub use binance::Binance;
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
}

/// The portal's quote hosts drop a connection whose User-Agent is not browser-like, so the
/// listed-share adapter presents a normal desktop browser string while the crypto adapters
/// keep the app's own. No cookies or credentials are sent.
const EASTMONEY_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

fn agent_with(user_agent: &str) -> Agent {
    let mut builder = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .user_agent(user_agent);
    // Respect the usual outbound proxy variables; no in-app proxy settings page.
    if let Some(proxy) = proxy_from_env() {
        builder = builder.proxy(Some(proxy));
    }
    builder.build().new_agent()
}

impl Registry {
    pub fn new() -> Self {
        let agent = agent_with("market/0.1 (personal)");
        Self {
            binance: Binance::new(agent.clone()),
            okx: Okx::new(agent),
            eastmoney: Eastmoney::new(agent_with(EASTMONEY_UA)),
        }
    }

    /// Warm the contract lists after the first frame. Failures are ignored; a later search
    /// retries the fetch.
    pub fn prefetch(&self) {
        let _ = self.binance.instruments();
        let _ = self.okx.instruments();
    }

    /// Every source is asked: the app has no per-source switch.
    pub fn search(&self, query: &str) -> SearchOutcome {
        let mut out = SearchOutcome::default();
        for exchange in ExchangeId::ALL {
            let result = match exchange {
                ExchangeId::Binance => self.binance.search(query, 15),
                ExchangeId::Okx => self.okx.search(query, 15),
                ExchangeId::UsStock | ExchangeId::CnStock | ExchangeId::Index => {
                    self.eastmoney.search(query, exchange, 15)
                }
            };
            match result {
                Ok(hits) => out.hits.extend(hits),
                Err(error) => out.errors.push((exchange, error)),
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

    pub fn feed(&self, rows: &[Watched]) -> FeedOutcome {
        let mut out = FeedOutcome::default();
        for exchange in [ExchangeId::Binance, ExchangeId::Okx] {
            let rows: Vec<Watched> = rows.iter().filter(|row| row.exchange == exchange).cloned().collect();
            if rows.is_empty() {
                continue;
            }
            let result = match exchange {
                ExchangeId::Binance => self.binance.quotes(&rows),
                ExchangeId::Okx => self.okx.quotes(&rows),
                _ => unreachable!(),
            };
            match result {
                Ok(quotes) => out.quotes.extend(quotes),
                Err(error) => out.errors.push((exchange, error)),
            }
        }
        // All listed instruments share one portal request, whatever their class: one
        // request per refresh instead of one concurrent request per row.
        let listed: Vec<Watched> = rows
            .iter()
            .filter(|row| matches!(row.exchange, ExchangeId::UsStock | ExchangeId::CnStock | ExchangeId::Index))
            .cloned()
            .collect();
        if !listed.is_empty() {
            match self.eastmoney.quotes(&listed) {
                Ok(quotes) => out.quotes.extend(quotes),
                Err(error) => {
                    for exchange in [ExchangeId::UsStock, ExchangeId::CnStock, ExchangeId::Index] {
                        if listed.iter().any(|row| row.exchange == exchange) {
                            out.errors.push((exchange, error));
                        }
                    }
                }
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

/// The usual outbound proxy variables, resolved once per caller. Sync uses this too.
pub(crate) fn proxy_from_env() -> Option<ureq::Proxy> {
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
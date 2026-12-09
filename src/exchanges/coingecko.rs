//! CoinGecko's market-cap page. One public, key-less call, cached for hours.
//!
//! Binance quotes a coin but does not rank it: market cap is not in any public Binance
//! response. This adapter supplies only the ordering; every price the markets tab shows still
//! comes from Binance.

use std::sync::Mutex;

use serde::Deserialize;
use ureq::Agent;

use super::{FetchError, get_json};
use crate::model::now_ms;
use crate::prefs::{self, RankCache};

const MARKETS: &str = "https://api.coingecko.com/api/v3/coins/markets";
/// The top of a market-cap table moves slowly; four refreshes a day sit far below the
/// anonymous rate limit.
const TTL_MS: i64 = 6 * 60 * 60 * 1000;
/// One page is enough: the first hundred names are mostly stablecoins and tokens Binance does
/// not trade, so the tab needs roughly twice that many to fill a page of tradable pairs.
const PAGE: &str = "250";

pub struct CoinGecko {
    agent: Agent,
    lock: Mutex<()>,
}

impl CoinGecko {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            lock: Mutex::new(()),
        }
    }

    /// Market-cap order as upper-case tickers, de-duplicated. A stale cache is better than no
    /// page, so a failed refresh falls back to it.
    pub fn rank(&self) -> Result<Vec<String>, FetchError> {
        let _fetching = self.lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let cached = prefs::load_rank();
        if let Some(cache) = &cached {
            if now_ms().saturating_sub(cache.fetched_at) < TTL_MS {
                return Ok(cache.symbols.clone());
            }
        }
        match self.fetch() {
            Ok(symbols) => {
                let cache = RankCache {
                    fetched_at: now_ms(),
                    symbols: symbols.clone(),
                };
                let _ = prefs::save_rank(&cache);
                Ok(symbols)
            }
            Err(error) => cached.map(|cache| cache.symbols).ok_or(error),
        }
    }

    fn fetch(&self) -> Result<Vec<String>, FetchError> {
        let rows: Vec<Coin> = get_json(
            &self.agent,
            MARKETS,
            &[
                ("vs_currency", "usd"),
                ("order", "market_cap_desc"),
                ("per_page", PAGE),
                ("page", "1"),
                ("sparkline", "false"),
            ],
        )?;
        Ok(symbols_from(rows))
    }
}

/// Ranked, de-duplicated tickers. Several coins share a ticker (wrapped or re-issued tokens),
/// and the first one in market-cap order is the one worth quoting.
fn symbols_from(mut rows: Vec<Coin>) -> Vec<String> {
    rows.sort_by_key(|coin| coin.market_cap_rank.unwrap_or(u64::MAX));
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    let mut out = Vec::with_capacity(rows.len());
    for coin in rows {
        let symbol = coin.symbol.trim().to_ascii_uppercase();
        if symbol.is_empty() || !seen.insert(symbol.clone()) {
            continue;
        }
        out.push(symbol);
    }
    out
}

#[cfg(test)]
pub(crate) fn parse_rank(text: &str) -> Result<Vec<String>, FetchError> {
    let rows: Vec<Coin> = serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    Ok(symbols_from(rows))
}

#[derive(Deserialize)]
struct Coin {
    symbol: String,
    #[serde(default)]
    market_cap_rank: Option<u64>,
}

use std::sync::Mutex;

use serde::Deserialize;
use ureq::Agent;

use super::{get_json, FetchError};
use crate::model::{
    quote_rank, rank_hit, row_key, Candle, ExchangeId, Interval, Quote, SearchHit, Watched,
};

const EXCHANGE_INFO: &str = "https://api.binance.com/api/v3/exchangeInfo";
const TICKER_24H: &str = "https://api.binance.com/api/v3/ticker/24hr";
const KLINES: &str = "https://api.binance.com/api/v3/klines";

#[derive(Clone, Debug)]
pub struct Instrument {
    pub symbol: String,
    pub base: String,
    pub quote: String,
    #[allow(dead_code)]
    pub decimals: u8,
}

pub struct Binance {
    agent: Agent,
    cache: Mutex<Option<Vec<Instrument>>>,
    fetch_lock: Mutex<()>,
}

impl Binance {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            cache: Mutex::new(None),
            fetch_lock: Mutex::new(()),
        }
    }

    pub fn instruments(&self) -> Result<Vec<Instrument>, FetchError> {
        let _fetching = self.fetch_lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(cached) = self.cache.lock().ok().and_then(|cache| cache.clone()) {
            return Ok(cached);
        }
        let envelope: ExchangeInfo = get_json(&self.agent, EXCHANGE_INFO, &[])?;
        let out = instruments_from(envelope);
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some(out.clone());
        }
        Ok(out)
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, FetchError> {
        let (compact, pair) = crate::model::normalize_query(query);
        if compact.is_empty() {
            return Ok(Vec::new());
        }
        let list = self.instruments()?;
        let mut ranked: Vec<(u8, u8, usize, SearchHit)> = Vec::new();
        for instrument in &list {
            let Some(rank) = rank_hit(
                &instrument.base,
                &instrument.quote,
                &instrument.symbol,
                &compact,
                pair.as_ref(),
            ) else {
                continue;
            };
            ranked.push((
                rank,
                quote_rank(&instrument.quote),
                instrument.base.len(),
                SearchHit {
                    exchange: ExchangeId::Binance,
                    symbol: instrument.symbol.clone(),
                    base: instrument.base.clone(),
                    quote: instrument.quote.clone(),
                    name: String::new(),
                },
            ));
        }
        ranked.sort_by(|a, b| (a.0, a.1, a.2, &a.3.symbol).cmp(&(b.0, b.1, b.2, &b.3.symbol)));
        Ok(ranked.into_iter().take(limit).map(|(_, _, _, hit)| hit).collect())
    }

    pub fn quotes(&self, rows: &[Watched]) -> Result<Vec<(String, Quote)>, FetchError> {
        let symbols: Vec<&str> = rows.iter().map(|row| row.symbol.as_str()).collect();
        if symbols.is_empty() {
            return Ok(Vec::new());
        }
        let json = serde_json::to_string(&symbols).map_err(|_| FetchError::Parse)?;
        let tickers: Vec<Ticker> = get_json(&self.agent, TICKER_24H, &[("symbols", &json)])?;
        let now = crate::model::now_ms();
        let mut out = Vec::new();
        for ticker in tickers {
            let key = row_key(ExchangeId::Binance, &ticker.symbol);
            out.push((
                key,
                Quote {
                    last: ticker.last_price,
                    change_pct: ticker.price_change_percent.parse().ok(),
                    high: Some(ticker.high_price),
                    low: Some(ticker.low_price),
                    at_ms: if ticker.close_time > 0 { ticker.close_time } else { now },
                },
            ));
        }
        Ok(out)
    }

    /// One K-line series, oldest candle first.
    pub fn candles(
        &self,
        symbol: &str,
        interval: Interval,
        limit: usize,
    ) -> Result<Vec<Candle>, FetchError> {
        let limit = limit.to_string();
        let rows: Vec<Vec<serde_json::Value>> = get_json(
            &self.agent,
            KLINES,
            &[
                ("symbol", symbol),
                ("interval", interval.binance()),
                ("limit", limit.as_str()),
            ],
        )?;
        candles_from(rows)
    }
}

fn candles_from(rows: Vec<Vec<serde_json::Value>>) -> Result<Vec<Candle>, FetchError> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if row.len() < 8 {
            return Err(FetchError::Parse);
        }
        let field = |at: usize| row[at].as_str().map(str::to_owned).ok_or(FetchError::Parse);
        out.push(Candle {
            time_ms: row[0].as_i64().ok_or(FetchError::Parse)?,
            open: field(1)?,
            high: field(2)?,
            low: field(3)?,
            close: field(4)?,
            volume: field(5)?,
            quote_volume: field(7)?,
        });
    }
    Ok(out)
}

fn instruments_from(envelope: ExchangeInfo) -> Vec<Instrument> {
    let mut out = Vec::with_capacity(envelope.symbols.len());
    for symbol in envelope.symbols {
        if symbol.status != "TRADING" {
            continue;
        }
        let decimals = symbol
            .filters
            .iter()
            .find(|filter| filter.filter_type == "PRICE_FILTER")
            .map_or(8, |filter| decimals_for_tick(&filter.tick_size));
        out.push(Instrument {
            symbol: symbol.symbol,
            base: symbol.base_asset,
            quote: symbol.quote_asset,
            decimals,
        });
    }
    out
}

#[cfg(test)]
pub(crate) fn parse_instruments(text: &str) -> Result<Vec<Instrument>, FetchError> {
    let envelope: ExchangeInfo = serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    Ok(instruments_from(envelope))
}

#[cfg(test)]
pub(crate) fn parse_klines(text: &str) -> Result<Vec<Candle>, FetchError> {
    let rows: Vec<Vec<serde_json::Value>> =
        serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    candles_from(rows)
}

fn decimals_for_tick(tick: &str) -> u8 {
    let tick = tick.trim();
    let Some((_, fraction)) = tick.split_once('.') else {
        return 0;
    };
    fraction.trim_end_matches('0').len().min(8) as u8
}

#[derive(Deserialize)]
struct ExchangeInfo {
    symbols: Vec<SymbolInfo>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SymbolInfo {
    symbol: String,
    status: String,
    base_asset: String,
    quote_asset: String,
    #[serde(default)]
    filters: Vec<SymbolFilter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SymbolFilter {
    filter_type: String,
    #[serde(default)]
    tick_size: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ticker {
    symbol: String,
    last_price: String,
    price_change_percent: String,
    high_price: String,
    low_price: String,
    close_time: i64,
}
use std::sync::Mutex;

use serde::Deserialize;
use ureq::Agent;

use super::{get_json, FetchError};
use crate::model::{
    quote_rank, rank_hit, Candle, ExchangeId, Interval, Quote, SearchHit, Watched,
};

const INSTRUMENTS: &str = "https://www.okx.com/api/v5/public/instruments?instType=SPOT";
const TICKER: &str = "https://www.okx.com/api/v5/market/ticker";
const CANDLES: &str = "https://www.okx.com/api/v5/market/candles";

#[derive(Clone, Debug)]
pub struct Instrument {
    pub symbol: String,
    pub base: String,
    pub quote: String,
    #[allow(dead_code)]
    pub decimals: u8,
}

pub struct Okx {
    agent: Agent,
    cache: Mutex<Option<Vec<Instrument>>>,
    fetch_lock: Mutex<()>,
}

impl Okx {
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
        let envelope: Envelope<InstrumentRow> = get_json(&self.agent, INSTRUMENTS, &[])?;
        let out = instruments_from(envelope)?;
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
                    exchange: ExchangeId::Okx,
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
        let now = crate::model::now_ms();
        // One request per instrument, all in flight together: a slow or blocked pair cannot
        // hold every later row behind it. A personal watchlist is small enough for this.
        let mut out = Vec::with_capacity(rows.len());
        let mut failure = None;
        std::thread::scope(|scope| {
            let handles: Vec<_> = rows
                .iter()
                .map(|row| scope.spawn(|| fetch_quote(&self.agent, &row.symbol, now)))
                .collect();
            for (row, handle) in rows.iter().zip(handles) {
                match handle.join() {
                    Ok(Ok(Some(quote))) => out.push((row.key(), quote)),
                    Ok(Ok(None)) => {}
                    Ok(Err(error)) => failure = Some(error),
                    Err(_) => failure = Some(FetchError::Network),
                }
            }
        });
        if let Some(error) = failure {
            return Err(error);
        }
        Ok(out)
    }

    /// One K-line series, oldest candle first. OKX answers newest first, so it is reversed.
    pub fn candles(
        &self,
        symbol: &str,
        interval: Interval,
        limit: usize,
    ) -> Result<Vec<Candle>, FetchError> {
        let limit = limit.to_string();
        let envelope: Envelope<Vec<String>> = get_json(
            &self.agent,
            CANDLES,
            &[
                ("instId", symbol),
                ("bar", interval.okx()),
                ("limit", limit.as_str()),
            ],
        )?;
        candles_from(envelope)
    }
}

fn candles_from(envelope: Envelope<Vec<String>>) -> Result<Vec<Candle>, FetchError> {
    if envelope.code != "0" {
        return Err(FetchError::Parse);
    }
    let mut out = Vec::with_capacity(envelope.data.len());
    for row in envelope.data {
        if row.len() < 7 {
            return Err(FetchError::Parse);
        }
        out.push(Candle {
            time_ms: row[0].parse().map_err(|_| FetchError::Parse)?,
            open: row[1].clone(),
            high: row[2].clone(),
            low: row[3].clone(),
            close: row[4].clone(),
            volume: row[5].clone(),
            quote_volume: row[6].clone(),
        });
    }
    out.reverse();
    Ok(out)
}

fn fetch_quote(agent: &Agent, symbol: &str, now: i64) -> Result<Option<Quote>, FetchError> {
    let envelope: Envelope<TickerRow> = get_json(agent, TICKER, &[("instId", symbol)])?;
    if envelope.code != "0" {
        return Err(FetchError::Parse);
    }
    let Some(ticker) = envelope.data.into_iter().next() else {
        return Ok(None);
    };
    let last: f64 = ticker.last.parse().unwrap_or(0.0);
    let open: f64 = ticker.open_24h.parse().unwrap_or(0.0);
    let change = (open > 0.0).then(|| (last - open) / open * 100.0);
    let at_ms = ticker.ts.parse::<i64>().unwrap_or(now);
    Ok(Some(Quote {
        last: ticker.last,
        change_pct: change,
        high: Some(ticker.high_24h),
        low: Some(ticker.low_24h),
        at_ms,
    }))
}

fn instruments_from(envelope: Envelope<InstrumentRow>) -> Result<Vec<Instrument>, FetchError> {
    if envelope.code != "0" {
        return Err(FetchError::Parse);
    }
    let mut out = Vec::with_capacity(envelope.data.len());
    for row in envelope.data {
        if row.state != "live" {
            continue;
        }
        out.push(Instrument {
            symbol: row.inst_id,
            base: row.base_ccy,
            quote: row.quote_ccy,
            decimals: decimals_for_tick(&row.tick_sz),
        });
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) fn parse_instruments(text: &str) -> Result<Vec<Instrument>, FetchError> {
    let envelope: Envelope<InstrumentRow> = serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    instruments_from(envelope)
}

#[cfg(test)]
pub(crate) fn parse_candles(text: &str) -> Result<Vec<Candle>, FetchError> {
    let envelope: Envelope<Vec<String>> =
        serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    candles_from(envelope)
}

fn decimals_for_tick(tick: &str) -> u8 {
    let tick = tick.trim();
    let Some((_, fraction)) = tick.split_once('.') else {
        return 0;
    };
    fraction.trim_end_matches('0').len().min(8) as u8
}

#[derive(Deserialize)]
struct Envelope<T> {
    code: String,
    data: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstrumentRow {
    inst_id: String,
    base_ccy: String,
    quote_ccy: String,
    state: String,
    tick_sz: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TickerRow {
    last: String,
    open_24h: String,
    high_24h: String,
    low_24h: String,
    ts: String,
}
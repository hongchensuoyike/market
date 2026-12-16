//! Eastmoney's public quote endpoints: US-listed shares and Chinese A-shares.
//!
//! No key, no account, no signature. One bulk JSON request for every quote in the list, one
//! for a K-line series, one for a search. The portal throttles by IP and silently drops
//! connections after a burst, so quote fetches are batched and never sent per instrument. Eastmoney is a quotation portal, not an exchange, so every
//! figure is the venue's own last print passed through unchanged; the symbol this adapter
//! stores is Eastmoney's own instrument id (`105.AAPL`, `1.600000`), because that is what each
//! request is built from and a share has no exchange-native pair name to rebuild it from.
//!
//! K-lines are requested unadjusted (`fqt=0`). Forward adjustment subtracts dividends and
//! splits from history, and on a long-listed, heavily paying stock that walks the old bars
//! below zero (600000 in 1999 comes back at `-1.48`); the unadjusted bar is always the price
//! that printed that day and the newest one matches the row's quote exactly.
//!
//! Volume is the field whose unit follows the market: Eastmoney counts an A-share in lots
//! (手, 100 shares) and a US listing in shares, so the A-share series is shifted to shares
//! here and `Candle::volume` means shares on both.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;
use ureq::Agent;

use super::{FetchError, get_json};
use crate::model::{
    Candle, ExchangeId, Interval, Quote, SearchHit, Watched, parse_date_ms, shift_decimal,
};

/// The bulk quote endpoint, plus its independent delay cluster as a fallback: `push2`'s
/// servers cut off every request from an IP that polls too hard, while `push2delay` keeps
/// answering from its own hosts. One request carries every listed row instead of one
/// concurrent request per row.
const QUOTE: &str = "https://push2.eastmoney.com/api/qt/ulist.np/get";
const QUOTE_DELAY: &str = "https://push2delay.eastmoney.com/api/qt/ulist.np/get";
const QUOTE_HOSTS: [&str; 2] = [QUOTE, QUOTE_DELAY];
const KLINE: &str = "https://push2his.eastmoney.com/api/qt/stock/kline/get";
const SUGGEST: &str = "https://searchapi.eastmoney.com/api/suggest/get";

/// The public token the suggest endpoint asks for. It is a constant its own web page sends,
/// not a user credential.
const SUGGEST_TOKEN: &str = "D43BF722C8E33BDC906FB84D85E326E8";
/// The portal's own web quote token, also a public constant rather than an account key.
const QUOTE_TOKEN: &str = "bd1d9ddb04089700cf9c27f6f7426281";

/// The batch quote fields: last, change percent, code, market, high, low, previous close and
/// the quote's own Unix time. `fltt=2` gives their decimal values directly.
const QUOTE_FIELDS: &str = "f2,f3,f12,f13,f15,f16,f18,f124";
/// Eastmoney rejects a long `secids` query, so very large lists are split into requests of
/// this many symbols each (the portal's own client uses the same ceiling).
const QUOTE_BATCH: usize = 80;
/// The shortest gap between two portal quote refreshes, however often the feed runs. The
/// portal throttles by IP with silent connection drops, so listed rows refresh at most every
/// 15 seconds while the crypto feeds keep the user's own refresh interval.
const QUOTE_MIN_INTERVAL: Duration = Duration::from_secs(15);
/// After a failed portal request, wait five minutes before trying the portal again. Retrying
/// while the IP is throttled extends the ban; the footer keeps showing the error meanwhile.
const QUOTE_ERROR_COOLDOWN: Duration = Duration::from_secs(300);
/// Date, open, close, high, low, volume, turnover. Eastmoney orders open, close, high, low.
const KLINE_FIELDS: &str = "f51,f52,f53,f54,f55,f56,f57";
/// `end` far in the future plus `lmt` is the only pair that returns the last *n* bars: with
/// `beg` present Eastmoney ignores `lmt` and answers the whole history.
const KLINE_END: &str = "20500101";

pub struct Eastmoney {
    agent: Agent,
    /// Which quote host worked last. A banned primary host is skipped on later refreshes so
    /// the app stops hitting the cluster that closed the connection.
    quote_host: AtomicUsize,
    /// The last quote refresh's instant and answers, so bursts of feed ticks inside
    /// `QUOTE_MIN_INTERVAL` reuse them instead of asking the portal again.
    quote_pacing: Mutex<QuotePacing>,
}

#[derive(Default)]
struct QuotePacing {
    last_attempt: Option<Instant>,
    last_error: Option<FetchError>,
    quotes: HashMap<String, Quote>,
}

impl Eastmoney {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            quote_host: AtomicUsize::new(0),
            quote_pacing: Mutex::new(QuotePacing::default()),
        }
    }

    /// One bulk request for every listed row (chunked only for a very long list). A share the
    /// portal has no row for, or a suspended one, is skipped instead of failing the refresh.
    /// Requests are spaced by `QUOTE_MIN_INTERVAL`; inside that window the last answers are
    /// returned instead of touching the portal again.
    pub fn quotes(&self, rows: &[Watched]) -> Result<Vec<(String, Quote)>, FetchError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        {
            let pacing = self
                .quote_pacing
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(last) = pacing.last_attempt {
                let wait = if pacing.last_error.is_some() {
                    QUOTE_ERROR_COOLDOWN
                } else {
                    QUOTE_MIN_INTERVAL
                };
                if last.elapsed() < wait {
                    if let Some(error) = pacing.last_error {
                        return Err(error);
                    }
                    return Ok(rows
                        .iter()
                        .filter_map(|row| {
                            let key = row.key();
                            pacing.quotes.get(&key).map(|quote| (key, quote.clone()))
                        })
                        .collect());
                }
            }
        }
        let result = self.fetch_all(rows);
        let mut pacing = self
            .quote_pacing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pacing.last_attempt = Some(Instant::now());
        match &result {
            Ok(quotes) => {
                pacing.last_error = None;
                for (key, quote) in quotes {
                    pacing.quotes.insert(key.clone(), quote.clone());
                }
            }
            Err(error) => pacing.last_error = Some(*error),
        }
        result
    }

    fn fetch_all(&self, rows: &[Watched]) -> Result<Vec<(String, Quote)>, FetchError> {
        let mut out = Vec::with_capacity(rows.len());
        for chunk in rows.chunks(QUOTE_BATCH) {
            let secids = chunk
                .iter()
                .map(|row| row.symbol.as_str())
                .collect::<Vec<_>>()
                .join(",");
            let envelope = self.fetch_quotes(&secids)?;
            let Some(data) = envelope.data else {
                continue;
            };
            for item in data.diff.unwrap_or_default() {
                let Some(symbol) = item.symbol() else {
                    continue;
                };
                let Some(row) = chunk.iter().find(|row| row.symbol == symbol) else {
                    continue;
                };
                if let Some(quote) = quote_from(item) {
                    out.push((row.key(), quote));
                }
            }
        }
        Ok(out)
    }

    /// Ask the current host, falling back to the other cluster on a network error.
    fn fetch_quotes(&self, secids: &str) -> Result<QuoteEnvelope, FetchError> {
        let start = self.quote_host.load(Ordering::Relaxed) % QUOTE_HOSTS.len();
        let mut last_error = FetchError::Network;
        for step in 0..QUOTE_HOSTS.len() {
            let host = (start + step) % QUOTE_HOSTS.len();
            match get_json::<QuoteEnvelope>(
                &self.agent,
                QUOTE_HOSTS[host],
                &[
                    ("secids", secids),
                    ("fields", QUOTE_FIELDS),
                    ("fltt", "2"),
                    ("invt", "2"),
                    ("ut", QUOTE_TOKEN),
                ],
            ) {
                Ok(envelope) => {
                    self.quote_host.store(host, Ordering::Relaxed);
                    return Ok(envelope);
                }
                Err(error) => last_error = error,
            }
        }
        Err(last_error)
    }

    /// One K-line series, oldest candle first. A year is folded from monthly bars by the
    /// registry, the same way the pairs' years are.
    pub fn candles(
        &self,
        symbol: &str,
        interval: Interval,
        limit: usize,
    ) -> Result<Vec<Candle>, FetchError> {
        let limit = limit.to_string();
        let envelope: Envelope<Klines> = get_json(
            &self.agent,
            KLINE,
            &[
                ("secid", symbol),
                ("klt", interval.eastmoney()),
                ("fqt", "0"),
                ("end", KLINE_END),
                ("lmt", limit.as_str()),
                ("fields1", "f1,f2,f3"),
                ("fields2", KLINE_FIELDS),
            ],
        )?;
        let Some(data) = envelope.data else {
            return Ok(Vec::new());
        };
        candles_from(symbol, data.klines.unwrap_or_default())
    }

    /// The portal's own search: it matches a code, a ticker or a name, and it is the only way
    /// to find a Chinese listing by its name. Its order is kept; results of another kind
    /// (bonds, funds, other markets) are dropped.
    pub fn search(
        &self,
        query: &str,
        exchange: ExchangeId,
        limit: usize,
    ) -> Result<Vec<SearchHit>, FetchError> {
        let text = query.trim();
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let count = (limit.max(1) * 3).to_string();
        let envelope: Suggest = get_json(
            &self.agent,
            SUGGEST,
            &[
                ("input", text),
                ("type", "14"),
                ("token", SUGGEST_TOKEN),
                ("count", count.as_str()),
            ],
        )?;
        Ok(hits_from(envelope, exchange, limit))
    }
}

fn hits_from(envelope: Suggest, exchange: ExchangeId, limit: usize) -> Vec<SearchHit> {
    envelope
        .table
        .data
        .into_iter()
        .flatten()
        .filter(|row| classified(exchange, &row.classify) && code_fits(exchange, &row.code))
        .take(limit)
        .map(|row| SearchHit {
            exchange,
            symbol: row.quote_id,
            base: row.code,
            quote: exchange.quote_unit().to_string(),
            name: row.name,
        })
        .collect()
}

/// The portal files indices, funds, bonds and other markets in the same search as shares, so
/// the result's own classification is what keeps it a result of the source that asked.
fn classified(exchange: ExchangeId, classify: &str) -> bool {
    match exchange {
        ExchangeId::CnStock => classify == "AStock",
        ExchangeId::UsStock => classify == "UsStock",
        // The A-share indices, the US ones, and the Nasdaq's own index series.
        _ => matches!(classify, "Index" | "UniversalIndex" | "NDI"),
    }
}

/// A batch quote's symbol rebuilt from its market and code (`105.AAPL`, `1.600000`).
impl BatchQuote {
    fn symbol(&self) -> Option<String> {
        let code = raw_text(self.code.as_ref()?)?;
        let market = raw_text(self.market.as_ref()?)?;
        Some(format!("{market}.{code}"))
    }
}

/// A batch quote, or `None` for a row the portal lists but does not price (a suspended share
/// answers `"-"` where the price would be). Prices stay the exact decimal text of the JSON
/// number; only the change may be an `f64`.
fn quote_from(item: BatchQuote) -> Option<Quote> {
    let last = raw_text(item.last.as_ref()?)?;
    let previous_close = item.previous_close.as_ref().and_then(raw_text);
    let change = item
        .change_pct
        .as_ref()
        .and_then(raw_text)
        .and_then(|value| value.parse::<f64>().ok())
        .map(|pct| pct / 100.0)
        .or_else(|| {
            let previous: f64 = previous_close.as_deref()?.parse().ok()?;
            let last: f64 = last.parse().ok()?;
            (previous > 0.0).then(|| (last - previous) / previous * 100.0)
        });
    Some(Quote {
        last,
        change_pct: change,
        high: item.high.as_ref().and_then(raw_text),
        low: item.low.as_ref().and_then(raw_text),
        at_ms: item
            .at
            .as_ref()
            .and_then(raw_text)
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|seconds| *seconds > 0)
            .map_or_else(crate::model::now_ms, |seconds| seconds * 1000),
    })
}

/// A JSON number or text value as its decimal string, with `"-"` meaning no value.
fn raw_text(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => {
            let text = text.trim();
            (!text.is_empty() && text != "-").then(|| text.to_string())
        }
        _ => None,
    }
}

fn candles_from(symbol: &str, rows: Vec<String>) -> Result<Vec<Candle>, FetchError> {
    let lots = counts_lots(symbol);
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut fields = row.split(',');
        let date = fields.next().ok_or(FetchError::Parse)?;
        let open = fields.next().ok_or(FetchError::Parse)?;
        let close = fields.next().ok_or(FetchError::Parse)?;
        let high = fields.next().ok_or(FetchError::Parse)?;
        let low = fields.next().ok_or(FetchError::Parse)?;
        let volume = fields.next().ok_or(FetchError::Parse)?;
        let turnover = fields.next().ok_or(FetchError::Parse)?;
        out.push(Candle {
            time_ms: parse_date_ms(date).ok_or(FetchError::Parse)?,
            open: open.to_string(),
            high: high.to_string(),
            low: low.to_string(),
            close: close.to_string(),
            // A lot is a hundred shares; the app counts shares.
            volume: if lots {
                shift_decimal(volume, 2)
            } else {
                volume.to_string()
            },
            quote_volume: turnover.to_string(),
        });
    }
    Ok(out)
}

/// An A-share instrument counts its volume in lots (手, 100 shares) while a US one counts
/// shares; the instrument's own market prefix says which, and an index follows its market the
/// same way (the CSI 300 in lots, the Nasdaq 100 in shares).
fn counts_lots(symbol: &str) -> bool {
    symbol.starts_with("0.") || symbol.starts_with("1.")
}

/// A US ticker is letters (with `.` or `_` for a share class); the portal also files notes and
/// rights under a code with digits in it (`AAPL22`), which are not shares. An index code may
/// carry digits of its own (`NDX100`), so it only has to be a plausible code.
fn code_fits(exchange: ExchangeId, code: &str) -> bool {
    let shaped = |limit: usize| {
        !code.is_empty()
            && code.len() <= limit
            && code
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'_')
    };
    match exchange {
        ExchangeId::CnStock => code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()),
        ExchangeId::Index => shaped(10),
        _ => !code.is_empty()
            && code.len() <= 6
            && code
                .bytes()
                .all(|byte| byte.is_ascii_alphabetic() || byte == b'.' || byte == b'_'),
    }
}

#[cfg(test)]
pub(crate) fn parse_quotes(text: &str, rows: &[Watched]) -> Vec<(String, Quote)> {
    let Ok(envelope) = serde_json::from_str::<QuoteEnvelope>(text) else {
        return Vec::new();
    };
    let Some(data) = envelope.data else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in data.diff.unwrap_or_default() {
        let Some(symbol) = item.symbol() else {
            continue;
        };
        let Some(row) = rows.iter().find(|row| row.symbol == symbol) else {
            continue;
        };
        if let Some(quote) = quote_from(item) {
            out.push((row.key(), quote));
        }
    }
    out
}

#[cfg(test)]
pub(crate) fn parse_candles(text: &str, symbol: &str) -> Result<Vec<Candle>, FetchError> {
    let envelope: Envelope<Klines> = serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    let Some(data) = envelope.data else {
        return Ok(Vec::new());
    };
    candles_from(symbol, data.klines.unwrap_or_default())
}

#[cfg(test)]
pub(crate) fn parse_search(text: &str, exchange: ExchangeId, limit: usize) -> Vec<SearchHit> {
    match serde_json::from_str::<Suggest>(text) {
        Ok(envelope) => hits_from(envelope, exchange, limit),
        Err(_) => Vec::new(),
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: Option<T>,
}

#[derive(Deserialize)]
struct QuoteEnvelope {
    data: Option<QuoteData>,
}

#[derive(Deserialize)]
struct QuoteData {
    diff: Option<Vec<BatchQuote>>,
}

#[derive(Deserialize)]
struct BatchQuote {
    #[serde(rename = "f2")]
    last: Option<Value>,
    #[serde(rename = "f3")]
    change_pct: Option<Value>,
    #[serde(rename = "f12")]
    code: Option<Value>,
    #[serde(rename = "f13")]
    market: Option<Value>,
    #[serde(rename = "f15")]
    high: Option<Value>,
    #[serde(rename = "f16")]
    low: Option<Value>,
    #[serde(rename = "f18")]
    previous_close: Option<Value>,
    #[serde(rename = "f124")]
    at: Option<Value>,
}

#[derive(Deserialize)]
struct Klines {
    klines: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Suggest {
    #[serde(rename = "QuotationCodeTable")]
    table: SuggestTable,
}

#[derive(Deserialize)]
struct SuggestTable {
    #[serde(rename = "Data")]
    data: Option<Vec<SuggestRow>>,
}

#[derive(Deserialize)]
struct SuggestRow {
    #[serde(rename = "Code")]
    code: String,
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "Classify")]
    classify: String,
    #[serde(rename = "QuoteID")]
    quote_id: String,
}
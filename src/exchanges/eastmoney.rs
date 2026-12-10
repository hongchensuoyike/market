//! Eastmoney's public quote endpoints: US-listed shares and Chinese A-shares.
//!
//! No key, no account, no signature. One JSON request per instrument for its quote, one for a
//! K-line series, one for a search. Eastmoney is a quotation portal, not an exchange, so every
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

use serde::Deserialize;
use serde_json::Value;
use ureq::Agent;

use super::{FetchError, get_json};
use crate::model::{
    Candle, ExchangeId, Interval, Quote, SearchHit, Watched, parse_date_ms, shift_decimal,
};

const QUOTE: &str = "https://push2.eastmoney.com/api/qt/stock/get";
const KLINE: &str = "https://push2his.eastmoney.com/api/qt/stock/kline/get";
const SUGGEST: &str = "https://searchapi.eastmoney.com/api/suggest/get";

/// The public token the suggest endpoint asks for. It is a constant its own web page sends,
/// not a user credential.
const SUGGEST_TOKEN: &str = "D43BF722C8E33BDC906FB84D85E326E8";

/// Last, high, low, open, volume, turnover, code, name, decimal places, previous close, quote
/// time and change percent.
const QUOTE_FIELDS: &str = "f43,f44,f45,f46,f47,f48,f57,f58,f59,f60,f86,f170";
/// Date, open, close, high, low, volume, turnover. Eastmoney orders open, close, high, low.
const KLINE_FIELDS: &str = "f51,f52,f53,f54,f55,f56,f57";
/// `end` far in the future plus `lmt` is the only pair that returns the last *n* bars: with
/// `beg` present Eastmoney ignores `lmt` and answers the whole history.
const KLINE_END: &str = "20500101";

pub struct Eastmoney {
    agent: Agent,
}

impl Eastmoney {
    pub fn new(agent: Agent) -> Self {
        Self { agent }
    }

    /// One request per instrument, all in flight together, exactly like OKX: a share the
    /// portal has no row for is skipped instead of failing the whole refresh.
    pub fn quotes(&self, rows: &[Watched]) -> Result<Vec<(String, Quote)>, FetchError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::with_capacity(rows.len());
        let mut failure = None;
        std::thread::scope(|scope| {
            let handles: Vec<_> = rows
                .iter()
                .map(|row| scope.spawn(|| fetch_quote(&self.agent, row)))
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

fn fetch_quote(agent: &Agent, row: &Watched) -> Result<Option<Quote>, FetchError> {
    let envelope: Envelope<StockQuote> = get_json(
        agent,
        QUOTE,
        &[("secid", row.symbol.as_str()), ("fields", QUOTE_FIELDS)],
    )?;
    let Some(data) = envelope.data else {
        return Ok(None);
    };
    Ok(quote_from(data))
}

/// A quote, or `None` for a row the portal lists but does not price (a suspended share
/// answers `"-"` where the price would be).
fn quote_from(data: StockQuote) -> Option<Quote> {
    let decimals = data.decimals.unwrap_or(2.0).clamp(0.0, 6.0) as i32;
    let last = scaled(&data.last, decimals)?;
    let previous_close = scaled(&data.previous_close, decimals);
    let change = data
        .change_pct
        .and_then(|value| value.as_f64())
        .map(|pct| pct / 100.0)
        .or_else(|| {
            let previous: f64 = previous_close.as_deref()?.parse().ok()?;
            let last: f64 = last.parse().ok()?;
            (previous > 0.0).then(|| (last - previous) / previous * 100.0)
        });
    Some(Quote {
        last,
        change_pct: change,
        high: scaled(&data.high, decimals),
        low: scaled(&data.low, decimals),
        at_ms: data
            .at
            .filter(|seconds| *seconds > 0)
            .map_or_else(crate::model::now_ms, |seconds| seconds * 1000),
    })
}

/// A field the portal scales to an integer, as the decimal string every price is. `None` when
/// the field is missing or is the `"-"` a suspended instrument answers.
fn scaled(value: &Option<Value>, decimals: i32) -> Option<String> {
    let value = value.as_ref()?;
    let raw = match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|float| float.round() as i64))?
            .to_string(),
        Value::String(text) => text.trim().parse::<i64>().ok()?.to_string(),
        _ => return None,
    };
    Some(shift_decimal(&raw, -decimals))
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
pub(crate) fn parse_quote(text: &str) -> Option<Quote> {
    let envelope: Envelope<StockQuote> = serde_json::from_str(text).ok()?;
    quote_from(envelope.data?)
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
struct StockQuote {
    #[serde(rename = "f43")]
    last: Option<Value>,
    #[serde(rename = "f44")]
    high: Option<Value>,
    #[serde(rename = "f45")]
    low: Option<Value>,
    #[serde(rename = "f59")]
    decimals: Option<f64>,
    #[serde(rename = "f60")]
    previous_close: Option<Value>,
    #[serde(rename = "f86")]
    at: Option<i64>,
    #[serde(rename = "f170")]
    change_pct: Option<Value>,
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
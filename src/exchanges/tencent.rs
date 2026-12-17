//! Tencent's public quote, K-line and search endpoints: US-listed shares, Chinese A-shares
//! and share indices.
//!
//! No key, no account, no signature. One GBK text request carries every watched code's quote,
//! one JSON request carries a K-line series, and one search request feeds the three listed
//! classes. Tencent is a quotation portal, not an exchange, so every figure is the venue's own
//! last print passed through unchanged; the symbol this adapter stores is Tencent's own code
//! (`usAAPL.OQ`, `sh600000`, `usNDX`), because that is what each request is built from.
//!
//! K-lines come from Tencent's `newfqkline/get` endpoint without an adjust suffix: it serves
//! unadjusted series for shares and full history for US indices, and carries turnover in
//! column 8. A-share and A-share-index turnover arrives in 万元 (shifted to yuan here), US
//! share turnover in dollars; Tencent's US-index column is the volume multiplied by the index
//! level, not a traded amount, so that class leaves `Candle::quote_volume` empty.
//!
//! Volume is the field whose unit follows the market: Tencent counts an A-share (and its
//! indices) in lots (手, 100 shares) and a US listing in shares, so the A-share series is
//! shifted to shares here and `Candle::volume` means shares on both.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::Value;
use ureq::Agent;

use super::{FetchError, get_gbk, get_json};
use crate::model::{
    Candle, ExchangeId, Interval, Quote, SearchHit, Watched, parse_date_ms, shift_decimal,
};

const QUOTES: &str = "https://qt.gtimg.cn/q";
const SEARCH: &str = "https://smartbox.gtimg.cn/s3/";
/// Unadjusted K-lines for every listed class, with the turnover column the older endpoints omit.
const KLINE: &str = "https://web.ifzq.gtimg.cn/appstock/app/newfqkline/get";
/// Tencent drops a query with too many codes; the portal's own page keeps batches small too.
const QUOTE_BATCH: usize = 80;

pub struct Tencent {
    agent: Agent,
    /// The smartbox search answers one query; the registry asks the three listed classes of
    /// that same query in a row, so keep the last response instead of fetching it three times.
    hints: Mutex<Option<(String, Vec<Hint>)>>,
}

impl Tencent {
    pub fn new(agent: Agent) -> Self {
        Self {
            agent,
            hints: Mutex::new(None),
        }
    }

    /// One bulk quote request for every listed row (chunked only for a very long list). A row
    /// the portal has no answer for, or a suspended one, is skipped instead of failing the
    /// refresh.
    pub fn quotes(&self, rows: &[Watched]) -> Result<Vec<(String, Quote)>, FetchError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let now = crate::model::now_ms();
        let mut out = Vec::with_capacity(rows.len());
        for chunk in rows.chunks(QUOTE_BATCH) {
            let codes = chunk
                .iter()
                .map(|row| quote_symbol(&row.symbol))
                .collect::<Vec<_>>()
                .join(",");
            let body = get_gbk(&self.agent, QUOTES, &[("q", codes.as_str())])?;
            out.extend(parse_quotes(&body, chunk, now));
        }
        Ok(out)
    }

    /// One K-line series, oldest candle first. A year is requested as monthly bars and folded
    /// by year in the registry, the same way the pairs are.
    pub fn candles(
        &self,
        symbol: &str,
        interval: Interval,
        limit: usize,
    ) -> Result<Vec<Candle>, FetchError> {
        let period = interval.tencent();
        let param = format!("{symbol},{period},,,{limit},");
        let envelope: KlineEnvelope = get_json(&self.agent, KLINE, &[("param", param.as_str())])?;
        candles_from(envelope, symbol, period, limit)
    }

    /// The portal's own code search: it matches a code, a ticker or a Chinese name, and its
    /// order is kept; results of another class (funds, bonds, other markets) are dropped.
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
        let hints = self.hints_for(text)?;
        let mut out = Vec::new();
        for hint in &hints {
            if let Some(hit) = hint.hit(exchange) {
                out.push(hit);
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    fn hints_for(&self, text: &str) -> Result<Vec<Hint>, FetchError> {
        if let Some((cached, hints)) = self
            .hints
            .lock()
            .ok()
            .and_then(|cache| cache.clone())
        {
            if cached == text {
                return Ok(hints);
            }
        }
        let body = get_gbk(
            &self.agent,
            SEARCH,
            &[("v", "2"), ("q", text), ("t", "all"), ("c", "1")],
        )?;
        let hints = parse_hints(&body);
        if let Ok(mut cache) = self.hints.lock() {
            *cache = Some((text.to_string(), hints.clone()));
        }
        Ok(hints)
    }
}

/// The code sent to `qt.gtimg.cn` for a stored symbol: US shares keep the exchange suffix
/// for K-lines but the quote host answers `usAAPL` without it. Class shares keep their
/// middle dot (`usBRK.B.N` quotes as `usBRK.B`).
fn quote_symbol(symbol: &str) -> String {
    if symbol.starts_with("us") {
        if let Some((head, _suffix)) = symbol.rsplit_once('.') {
            if head.len() > 2 {
                return head.to_string();
            }
        }
    }
    symbol.to_string()
}

fn quote_from_fields(fields: &[&str], now: i64) -> Option<Quote> {
    if fields.len() <= 34 {
        return None;
    }
    let last = fields[3].trim();
    if last.is_empty() || last == "-" || !last.bytes().any(|byte| (b'1'..=b'9').contains(&byte)) {
        return None;
    }
    let previous_close = clean_field(fields[4]);
    let change = fields[32]
        .trim()
        .parse::<f64>()
        .ok()
        .map(|pct| pct / 100.0)
        .or_else(|| {
            let previous: f64 = previous_close.as_deref()?.parse().ok()?;
            let last: f64 = last.parse().ok()?;
            (previous > 0.0).then(|| (last - previous) / previous * 100.0)
        });
    Some(Quote {
        last: last.to_string(),
        change_pct: change,
        high: clean_field(fields[33]),
        low: clean_field(fields[34]),
        at_ms: quote_time(fields[30], now),
    })
}

fn clean_field(raw: &str) -> Option<String> {
    let raw = raw.trim();
    (!raw.is_empty() && raw != "-").then(|| raw.to_string())
}

/// The quote's own time: A-share quotes stamp 14 digits in Beijing time (UTC+8); US quotes
/// stamp New York local time, which this app keeps as the fetch time since it is not shown.
fn quote_time(raw: &str, now: i64) -> i64 {
    let raw = raw.trim();
    if raw.len() == 14 && raw.bytes().all(|byte| byte.is_ascii_digit()) {
        let date = format!("{}-{}-{}", &raw[0..4], &raw[4..6], &raw[6..8]);
        if let Some(midnight) = parse_date_ms(&date) {
            let seconds = raw[8..10].parse::<i64>().ok().zip(raw[10..12].parse::<i64>().ok()).zip(raw[12..14].parse::<i64>().ok());
            if let Some(((hour, minute), second)) = seconds {
                return midnight + (hour * 3600 + minute * 60 + second) * 1000 - 8 * 3600 * 1000;
            }
        }
    }
    now
}

fn parse_quotes(text: &str, rows: &[Watched], now: i64) -> Vec<(String, Quote)> {
    let lookup: HashMap<String, &Watched> = rows
        .iter()
        .map(|row| (quote_symbol(&row.symbol).to_ascii_lowercase(), row))
        .collect();
    let mut out = Vec::with_capacity(rows.len());
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("v_") else {
            continue;
        };
        let Some((code, value)) = rest.split_once("=\"") else {
            continue;
        };
        let value = value.trim_end_matches(';').trim_end_matches('"');
        let Some(row) = lookup.get(&code.to_ascii_lowercase()) else {
            continue;
        };
        let fields: Vec<&str> = value.split('~').collect();
        if let Some(quote) = quote_from_fields(&fields, now) {
            out.push((row.key(), quote));
        }
    }
    out
}

#[derive(Deserialize)]
struct KlineEnvelope {
    code: Option<i64>,
    data: Option<HashMap<String, Value>>,
}

fn candles_from(
    envelope: KlineEnvelope,
    symbol: &str,
    period: &str,
    limit: usize,
) -> Result<Vec<Candle>, FetchError> {
    if envelope.code != Some(0) {
        return Err(FetchError::Parse);
    }
    let data = envelope.data.unwrap_or_default();
    let Some(rows) = data
        .values()
        .find_map(|value| value.get(period).and_then(Value::as_array))
    else {
        return Ok(Vec::new());
    };
    let lots = symbol.starts_with("sh") || symbol.starts_with("sz") || symbol.starts_with("bj");
    // A US index has no '.' in its symbol; Tencent's amount column for it is volume × index
    // level, not a traded amount, so it is not turnover.
    let us_index = symbol.starts_with("us") && !symbol.contains('.');
    let mut out = Vec::with_capacity(rows.len().min(limit));
    for row in rows.iter().rev().take(limit).rev() {
        let row = row.as_array().ok_or(FetchError::Parse)?;
        let field = |index: usize| -> Result<String, FetchError> {
            match row.get(index) {
                Some(Value::String(text)) => Ok(text.clone()),
                Some(Value::Number(number)) => Ok(number.to_string()),
                _ => Err(FetchError::Parse),
            }
        };
        let date = field(0)?;
        let open = field(1)?;
        let close = field(2)?;
        let high = field(3)?;
        let low = field(4)?;
        let volume = field(5)?;
        let amount = match row.get(8) {
            Some(Value::String(text)) => text.trim().to_string(),
            Some(Value::Number(number)) => number.to_string(),
            _ => String::new(),
        };
        let quote_volume = if amount.is_empty() || amount == "-" || us_index {
            String::new()
        } else if lots {
            // A-share turnover is reported in 万元; the candle keeps it in yuan.
            shift_decimal(&amount, 4)
        } else {
            amount
        };
        out.push(Candle {
            time_ms: parse_date_ms(&date).ok_or(FetchError::Parse)?,
            open,
            high,
            low,
            close,
            volume: if lots {
                shift_decimal(&volume, 2)
            } else {
                volume
            },
            quote_volume,
        });
    }
    Ok(out)
}

#[derive(Clone, Debug)]
struct Hint {
    market: String,
    code: String,
    name: String,
    kind: String,
}

impl Hint {
    fn symbol(&self) -> Option<String> {
        match self.market.as_str() {
            "sh" | "sz" | "bj" => Some(format!("{}{}", self.market, self.code)),
            "us" => Some(format!("us{}", self.code.to_ascii_uppercase())),
            _ => None,
        }
    }

    fn hit(&self, exchange: ExchangeId) -> Option<SearchHit> {
        match exchange {
            ExchangeId::CnStock if matches!(self.market.as_str(), "sh" | "sz" | "bj") => {
                if !self.kind.starts_with("GP-A") {
                    return None;
                }
                Some(SearchHit {
                    exchange,
                    symbol: self.symbol()?,
                    base: self.code.to_ascii_uppercase(),
                    quote: exchange.quote_unit().to_string(),
                    name: self.name.clone(),
                })
            }
            ExchangeId::UsStock if self.market == "us" && self.kind == "GP" => {
                let (base, _) = self.code.rsplit_once('.')?;
                let base = base.to_ascii_uppercase();
                let shaped = !base.is_empty()
                    && base.len() <= 6
                    && base
                        .bytes()
                        .all(|byte| byte.is_ascii_alphabetic() || byte == b'.' || byte == b'_');
                if !shaped {
                    return None;
                }
                Some(SearchHit {
                    exchange,
                    symbol: self.symbol()?,
                    base,
                    quote: exchange.quote_unit().to_string(),
                    name: self.name.clone(),
                })
            }
            ExchangeId::Index
                if self.kind == "ZS" && matches!(self.market.as_str(), "sh" | "sz" | "us") =>
            {
                Some(SearchHit {
                    exchange,
                    symbol: self.symbol()?,
                    base: self.code.to_ascii_uppercase(),
                    quote: exchange.quote_unit().to_string(),
                    name: self.name.clone(),
                })
            }
            _ => None,
        }
    }
}

fn parse_hints(body: &str) -> Vec<Hint> {
    let Some(error_pos) = body.find("v_hint=") else {
        return Vec::new();
    };
    let rest = &body[error_pos + "v_hint=".len()..];
    let Some(start) = rest.find('"') else {
        return Vec::new();
    };
    let quoted = &rest[start..];
    let mut end = None;
    let mut escaped = false;
    for (index, byte) in quoted.bytes().enumerate().skip(1) {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            end = Some(index + 1);
            break;
        }
    }
    let Some(end) = end else {
        return Vec::new();
    };
    let Ok(decoded) = serde_json::from_str::<String>(&quoted[..end]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in decoded.split('^') {
        let bits: Vec<&str> = row.splitn(5, '~').collect();
        if bits.len() < 5 {
            continue;
        }
        out.push(Hint {
            market: bits[0].to_string(),
            code: bits[1].to_string(),
            name: bits[2].to_string(),
            kind: bits[4].to_string(),
        });
    }
    out
}

#[cfg(test)]
pub(crate) fn parse_quotes_for_test(
    text: &str,
    rows: &[Watched],
    now: i64,
) -> Vec<(String, Quote)> {
    parse_quotes(text, rows, now)
}

#[cfg(test)]
pub(crate) fn parse_candles(text: &str, symbol: &str, period: &str, limit: usize) -> Result<Vec<Candle>, FetchError> {
    let envelope: KlineEnvelope = serde_json::from_str(text).map_err(|_| FetchError::Parse)?;
    candles_from(envelope, symbol, period, limit)
}

#[cfg(test)]
pub(crate) fn parse_search(text: &str, exchange: ExchangeId, limit: usize) -> Vec<SearchHit> {
    let hints = parse_hints(text);
    let mut out = Vec::new();
    for hint in &hints {
        if let Some(hit) = hint.hit(exchange) {
            out.push(hit);
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

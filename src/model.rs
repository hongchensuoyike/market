//! Pure types and display formatting. No Rune, no network.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeId {
    Binance,
    Okx,
}

impl ExchangeId {
    pub const ALL: [ExchangeId; 2] = [ExchangeId::Binance, ExchangeId::Okx];

    pub fn id(self) -> &'static str {
        match self {
            ExchangeId::Binance => "binance",
            ExchangeId::Okx => "okx",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ExchangeId::Binance => crate::t!("exchange.binance"),
            ExchangeId::Okx => crate::t!("exchange.okx"),
        }
    }

}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pair {
    pub base: String,
    pub quote: String,
}

impl Pair {
    pub fn new(base: impl Into<String>, quote: impl Into<String>) -> Self {
        Self {
            base: base.into().to_ascii_uppercase(),
            quote: quote.into().to_ascii_uppercase(),
        }
    }

    pub fn display(&self) -> String {
        format!("{} / {}", self.base, self.quote)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watched {
    pub exchange: ExchangeId,
    pub symbol: String,
    pub base: String,
    pub quote: String,
}

impl Watched {
    pub fn new(exchange: ExchangeId, symbol: impl Into<String>, base: impl Into<String>, quote: impl Into<String>) -> Self {
        Self {
            exchange,
            symbol: symbol.into(),
            base: base.into().to_ascii_uppercase(),
            quote: quote.into().to_ascii_uppercase(),
        }
    }

    pub fn pair(&self) -> Pair {
        Pair::new(self.base.clone(), self.quote.clone())
    }

    pub fn key(&self) -> String {
        row_key(self.exchange, &self.symbol)
    }
}

/// One chart interval. The K-line modal fetches exactly one series at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interval {
    Day,
    Week,
    Month,
}

impl Interval {
    pub const ALL: [Interval; 3] = [Interval::Day, Interval::Week, Interval::Month];

    pub fn index(self) -> usize {
        match self {
            Interval::Day => 0,
            Interval::Week => 1,
            Interval::Month => 2,
        }
    }

    pub fn from_index(index: usize) -> Interval {
        *Interval::ALL.get(index).unwrap_or(&Interval::Day)
    }

    /// A stable id for element keys and scene names.
    pub fn id(self) -> &'static str {
        match self {
            Interval::Day => "day",
            Interval::Week => "week",
            Interval::Month => "month",
        }
    }

    /// Binance's interval parameter.
    pub fn binance(self) -> &'static str {
        match self {
            Interval::Day => "1d",
            Interval::Week => "1w",
            Interval::Month => "1M",
        }
    }

    /// OKX's bar parameter.
    pub fn okx(self) -> &'static str {
        match self {
            Interval::Day => "1D",
            Interval::Week => "1W",
            Interval::Month => "1M",
        }
    }
}

/// One candle, oldest first in a series. Every value is the exchange's raw decimal string;
/// only the chart's geometry turns one into a coordinate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candle {
    /// The candle's open time, as the exchange sent it, in Unix milliseconds.
    pub time_ms: i64,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
}

#[derive(Clone, Debug, Default)]
pub struct Quote {
    pub last: String,
    pub change_pct: Option<f64>,
    pub high: Option<String>,
    pub low: Option<String>,
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub exchange: ExchangeId,
    pub symbol: String,
    pub base: String,
    pub quote: String,
}

impl SearchHit {
    pub fn key(&self) -> String {
        row_key(self.exchange, &self.symbol)
    }

    pub fn pair(&self) -> Pair {
        Pair::new(self.base.clone(), self.quote.clone())
    }

    pub fn watched(&self) -> Watched {
        Watched::new(self.exchange, self.symbol.clone(), self.base.clone(), self.quote.clone())
    }
}

pub fn row_key(exchange: ExchangeId, symbol: &str) -> String {
    format!("{}/{}", exchange.id(), symbol)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    Timeout,
    Network,
    Rate,
    Http(u16),
    Parse,
}

impl FetchError {
    pub fn text(self) -> String {
        match self {
            FetchError::Timeout => crate::t!("error.timeout").to_string(),
            FetchError::Network => crate::t!("error.network").to_string(),
            FetchError::Rate => crate::t!("error.rate").to_string(),
            FetchError::Http(code) => crate::tf!("error.http", &[("code", &code)]),
            FetchError::Parse => crate::t!("error.parse").to_string(),
        }
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The exchange sends a decimal string. Keep every digit it sent; trim only the padded zeros.
pub fn format_price(raw: &str) -> String {
    let raw = raw.trim();
    let (integer, fraction) = match raw.split_once('.') {
        Some((integer, fraction)) => (integer, fraction.trim_end_matches('0')),
        None => (raw, ""),
    };
    let grouped = group_digits(integer);
    if fraction.is_empty() {
        grouped
    } else {
        format!("{grouped}.{fraction}")
    }
}

fn group_digits(digits: &str) -> String {
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", digits),
    };
    if digits.len() <= 3 {
        return format!("{sign}{digits}");
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    out.push_str(sign);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn format_pct(value: f64) -> String {
    format!("{value:+.2}%")
}

/// A candle's open time as a calendar day in UTC, `YYYY-MM-DD`. A chart only ever asks for
/// daily, weekly or monthly bars, so the day is the whole date it needs.
pub fn format_date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since the Unix epoch to a proleptic Gregorian `(year, month, day)`, in UTC. Howard
/// Hinnant's `civil_from_days`: integer only, no clock and no table.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// A candle's volume in one compact unit. Volume is not a price, so the quote's "keep every
/// digit" rule does not apply here; a chart header reads 1.23M, not 1,234,567.89012345.
pub fn format_volume(raw: &str) -> String {
    let raw = raw.trim();
    let Ok(value) = raw.parse::<f64>() else {
        return raw.to_string();
    };
    if !value.is_finite() || value.abs() < 1_000.0 {
        return format_price(raw);
    }
    let (scaled, unit) = if value.abs() >= 1_000_000_000.0 {
        (value / 1_000_000_000.0, "B")
    } else if value.abs() >= 1_000_000.0 {
        (value / 1_000_000.0, "M")
    } else {
        (value / 1_000.0, "K")
    };
    format!("{scaled:.2}{unit}")
}

/// One query, normalized: `BTC/USDT`, `BTC-USDT` and `BTCUSDT` all arrive as a compact
/// upper-case string; a separator also yields the base and quote halves.
pub fn normalize_query(query: &str) -> (String, Option<(String, String)>) {
    let trimmed = query.trim();
    let pair = trimmed
        .split_once(['/', '-', '_'])
        .map(|(base, quote)| {
            (
                base.trim().to_ascii_uppercase(),
                quote.trim().to_ascii_uppercase(),
            )
        })
        .filter(|(base, quote)| !base.is_empty() && !quote.is_empty());
    let compact: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    (compact, pair)
}

/// Stable quote ranking: stablecoins first, then the big cross pairs, then the rest.
pub fn quote_rank(quote: &str) -> u8 {
    match quote {
        "USDT" => 0,
        "USDC" => 1,
        "FDUSD" => 2,
        "USD" => 3,
        "BTC" => 4,
        "ETH" => 5,
        "BNB" => 6,
        _ => 7,
    }
}

pub fn rank_hit(base: &str, quote: &str, symbol: &str, compact: &str, pair: Option<&(String, String)>) -> Option<u8> {
    if let Some((wanted_base, wanted_quote)) = pair {
        return (base == wanted_base && quote == wanted_quote).then_some(0);
    }
    if compact.is_empty() {
        return None;
    }
    if base == compact || symbol == compact {
        Some(0)
    } else if base.starts_with(compact) || symbol.starts_with(compact) {
        Some(1)
    } else if symbol.contains(compact) {
        Some(2)
    } else {
        None
    }
}

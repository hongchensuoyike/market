//! Pure types and display formatting. No Rune, no network.

use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeId {
    Binance,
    Okx,
    /// US-listed shares and ETFs, quoted by Tencent.
    UsStock,
    /// Shanghai, Shenzhen and Beijing listed shares, quoted by Tencent.
    CnStock,
    /// Share and equity indices from the same portal: the A-share indices and the US ones.
    Index,
}

impl ExchangeId {
    pub const ALL: [ExchangeId; 5] = [
        ExchangeId::Binance,
        ExchangeId::Okx,
        ExchangeId::UsStock,
        ExchangeId::CnStock,
        ExchangeId::Index,
    ];

    /// The order search results group in: the indices lead, then the rest as every other page
    /// orders its sources. A name query is usually after the index, not the fund or the share
    /// that mentions it, so the index earns the top section. The registry still asks every
    /// source in `ALL` order — this only orders the results page.
    pub const SEARCH_GROUPS: [ExchangeId; 5] = [
        ExchangeId::Index,
        ExchangeId::Binance,
        ExchangeId::Okx,
        ExchangeId::UsStock,
        ExchangeId::CnStock,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ExchangeId::Binance => "binance",
            ExchangeId::Okx => "okx",
            ExchangeId::UsStock => "us_stock",
            ExchangeId::CnStock => "cn_stock",
            ExchangeId::Index => "index",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ExchangeId::Binance => crate::t!("exchange.binance"),
            ExchangeId::Okx => crate::t!("exchange.okx"),
            ExchangeId::UsStock => crate::t!("exchange.us_stock"),
            ExchangeId::CnStock => crate::t!("exchange.cn_stock"),
            ExchangeId::Index => crate::t!("exchange.index"),
        }
    }

    /// A listed share is not a pair: it has one ticker and the currency it trades in.
    pub fn is_stock(self) -> bool {
        matches!(self, ExchangeId::UsStock | ExchangeId::CnStock)
    }

    pub fn is_index(self) -> bool {
        self == ExchangeId::Index
    }

    /// What a listed row's quote half says: the currency a share trades in, or the point unit
    /// an index is counted in (an index has no currency). A pair carries its own quote asset.
    pub fn quote_unit(self) -> &'static str {
        match self {
            ExchangeId::CnStock => "CNY",
            ExchangeId::UsStock => "USD",
            ExchangeId::Index => "PTS",
            _ => "USDT",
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
    /// The instrument's own name from its source (`浦发银行`, `苹果`). Empty for a pair: its
    /// two tickers already say what it is.
    #[serde(default)]
    pub name: String,
}

impl Watched {
    pub fn new(exchange: ExchangeId, symbol: impl Into<String>, base: impl Into<String>, quote: impl Into<String>) -> Self {
        Self {
            exchange,
            symbol: symbol.into(),
            base: base.into().to_ascii_uppercase(),
            quote: quote.into().to_ascii_uppercase(),
            name: String::new(),
        }
    }

    /// A listed instrument: `symbol` is the source's own id (`usAAPL.OQ`, `sh600000`, `usNDX`),
    /// `code` the ticker or index code it is quoted under, and the quote half is that source's
    /// unit — a currency for a share, points for an index.
    pub fn listed(
        exchange: ExchangeId,
        symbol: impl Into<String>,
        code: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            exchange,
            symbol: symbol.into(),
            base: code.into().to_ascii_uppercase(),
            quote: exchange.quote_unit().to_string(),
            name: name.into(),
        }
    }

    pub fn pair(&self) -> Pair {
        Pair::new(self.base.clone(), self.quote.clone())
    }

    /// The row's own line: a pair's two tickers, a share's ticker, or an index's name — an
    /// index is the one instrument whose name is the thing people know, and its code is not.
    pub fn title(&self) -> String {
        if self.exchange.is_index() && !self.name.is_empty() {
            return self.name.clone();
        }
        if self.exchange.is_stock() {
            self.base.clone()
        } else {
            self.pair().display()
        }
    }

    /// The line under the title: the instrument's name when its source gave one, the index's
    /// own code beneath its name, otherwise the source itself.
    pub fn subtitle(&self) -> String {
        if self.exchange.is_index() {
            return self.base.clone();
        }
        if self.name.is_empty() {
            self.exchange.name().to_string()
        } else {
            self.name.clone()
        }
    }

    /// What the avatar falls back to. A share has no bundled logo, and a Chinese listing's
    /// ticker is a number, so the name's first character reads better than `6`.
    pub fn badge(&self) -> &str {
        if self.name.is_empty() { &self.base } else { &self.name }
    }

    pub fn key(&self) -> String {
        row_key(self.exchange, &self.symbol)
    }

    /// Whether the K-line modal can stack this row against BTC: a crypto pair whose base
    /// asset is not BTC itself. Shares, indices and BTC pairs have no benchmark.
    pub fn can_compare(&self) -> bool {
        matches!(self.exchange, ExchangeId::Binance | ExchangeId::Okx) && self.base != "BTC"
    }

    /// The BTC/USDT pair on the row's own exchange, used as the comparison benchmark so both
    /// series share bar timestamps and session boundaries.
    pub fn btc_benchmark(&self) -> Option<Watched> {
        if !self.can_compare() {
            return None;
        }
        Some(match self.exchange {
            ExchangeId::Binance => Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            ExchangeId::Okx => Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
            _ => return None,
        })
    }
}

/// One chart interval. The K-line modal fetches exactly one series at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    Day,
    Week,
    Month,
    /// One bar per calendar year, folded from monthly candles (see `year_candles`).
    Year,
}

impl Interval {
    pub const ALL: [Interval; 4] = [
        Interval::Day,
        Interval::Week,
        Interval::Month,
        Interval::Year,
    ];

    pub fn index(self) -> usize {
        match self {
            Interval::Day => 0,
            Interval::Week => 1,
            Interval::Month => 2,
            Interval::Year => 3,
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
            Interval::Year => "year",
        }
    }

    /// Binance's interval parameter. A year has no bar of its own: it is requested as UTC
    /// months and folded into one candle per year by `year_candles`.
    pub fn binance(self) -> &'static str {
        match self {
            Interval::Day => "1d",
            Interval::Week => "1w",
            Interval::Month => "1M",
            Interval::Year => "1M",
        }
    }

    /// OKX's bar parameter. The year takes the UTC monthly bar (`1Mutc`), not OKX's default
    /// UTC+8 `1M`, so folding by UTC year cannot move January into the year before.
    pub fn okx(self) -> &'static str {
        match self {
            Interval::Day => "1D",
            Interval::Week => "1W",
            Interval::Month => "1M",
            Interval::Year => "1Mutc",
        }
    }

    /// Tencent's K-line period. A share has no yearly bar either, so a year is folded from
    /// the monthly one the same way the pairs are.
    pub fn tencent(self) -> &'static str {
        match self {
            Interval::Day => "day",
            Interval::Week => "week",
            Interval::Month | Interval::Year => "month",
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
    /// Volume in the base asset, for the candle's interval.
    pub volume: String,
    /// Turnover in the quote asset (USDT for the app's pairs), for the same interval.
    pub quote_volume: String,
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
    pub name: String,
}

impl SearchHit {
    pub fn key(&self) -> String {
        row_key(self.exchange, &self.symbol)
    }

    /// The avatar key, the same one [`Watched::badge`] gives the row after an add.
    pub fn badge(&self) -> &str {
        if self.name.is_empty() { &self.base } else { &self.name }
    }

    pub fn watched(&self) -> Watched {
        let mut row = Watched::new(
            self.exchange,
            self.symbol.clone(),
            self.base.clone(),
            self.quote.clone(),
        );
        row.name = self.name.clone();
        row
    }
}

pub fn row_key(exchange: ExchangeId, symbol: &str) -> String {
    format!("{}/{}", exchange.id(), symbol)
}

/// Objective relative-strength figures for a compare chart. Every figure comes from the
/// pair's own candles and the aligned BTC slots; nothing infers who traded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompareStats {
    /// Slots where both the pair and BTC have a candle.
    pub shared: usize,
    /// Shared slots where the pair rose (close above open) while BTC fell (close below open).
    pub counter_up: usize,
    /// Shared slots where the pair fell (close below open) while BTC rose (close above open).
    pub counter_down: usize,
    /// Mean turnover on the counter-up slots divided by the median turnover of all shared
    /// slots. `None` when there are no counter-up bars or no usable turnover.
    pub up_volume_ratio: Option<f64>,
    /// The same multiple over the counter-down slots.
    pub down_volume_ratio: Option<f64>,
    /// The pair's return over the shared window minus BTC's, in percentage points.
    pub relative_pct: Option<f64>,
}

/// Compare a pair with its aligned BTC benchmark, oldest first. Bar direction is decided from
/// the exact decimal strings, matching the candle colours; only the summary ratios parse a
/// price into `f64`, and none is shown as a price.
pub fn compare_stats(candles: &[Candle], benchmark: &[Option<Candle>]) -> CompareStats {
    let mut shared = 0usize;
    let mut counter_up = 0usize;
    let mut counter_down = 0usize;
    let mut first: Option<(&Candle, &Candle)> = None;
    let mut last: Option<(&Candle, &Candle)> = None;
    let mut all_turnover = Vec::new();
    let mut up_turnover = Vec::new();
    let mut down_turnover = Vec::new();
    for (pair, slot) in candles.iter().zip(benchmark) {
        let Some(btc) = slot.as_ref() else {
            continue;
        };
        shared += 1;
        if first.is_none() {
            first = Some((pair, btc));
        }
        last = Some((pair, btc));
        let pair_dir = compare_price(&pair.close, &pair.open);
        let btc_dir = compare_price(&btc.close, &btc.open);
        let up = pair_dir == Ordering::Greater && btc_dir == Ordering::Less;
        let down = pair_dir == Ordering::Less && btc_dir == Ordering::Greater;
        if up {
            counter_up += 1;
        } else if down {
            counter_down += 1;
        }
        if let Some(turnover) = positive_decimal(&pair.quote_volume) {
            all_turnover.push(turnover);
            if up {
                up_turnover.push(turnover);
            } else if down {
                down_turnover.push(turnover);
            }
        }
    }

    all_turnover.sort_by(f64::total_cmp);
    let turnover_ratio = |selected: &[f64]| -> Option<f64> {
        if selected.is_empty() || all_turnover.is_empty() {
            return None;
        }
        let mid = all_turnover.len() / 2;
        let median = if all_turnover.len() % 2 == 0 {
            (all_turnover[mid - 1] + all_turnover[mid]) / 2.0
        } else {
            all_turnover[mid]
        };
        let mean = selected.iter().sum::<f64>() / selected.len() as f64;
        (median > 0.0 && mean.is_finite()).then_some(mean / median)
    };
    let up_volume_ratio = turnover_ratio(&up_turnover);
    let down_volume_ratio = turnover_ratio(&down_turnover);

    let relative_pct = (|| {
        let (first_pair, first_btc) = first?;
        let (last_pair, last_btc) = last?;
        let pair_open = positive_decimal(&first_pair.open)?;
        let btc_open = positive_decimal(&first_btc.open)?;
        let pair_close = positive_decimal(&last_pair.close)?;
        let btc_close = positive_decimal(&last_btc.close)?;
        let value = ((pair_close / pair_open - 1.0) - (btc_close / btc_open - 1.0)) * 100.0;
        value.is_finite().then_some(value)
    })();

    CompareStats {
        shared,
        counter_up,
        counter_down,
        up_volume_ratio,
        down_volume_ratio,
        relative_pct,
    }
}

fn positive_decimal(raw: &str) -> Option<f64> {
    let value = raw.trim().parse::<f64>().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

/// Matches a benchmark series to the viewed series by K-line open time, one slot per viewed
/// candle. A missing benchmark bar leaves an empty slot (`None`) rather than shifting the
/// later bars, so both charts keep the same horizontal timeline. Both inputs are oldest first.
pub fn align_benchmark(candles: &[Candle], benchmark: &[Candle]) -> Vec<Option<Candle>> {
    let mut aligned = Vec::with_capacity(candles.len());
    let mut next = 0usize;
    for candle in candles {
        while next < benchmark.len() && benchmark[next].time_ms < candle.time_ms {
            next += 1;
        }
        if next < benchmark.len() && benchmark[next].time_ms == candle.time_ms {
            aligned.push(Some(benchmark[next].clone()));
            next += 1;
        } else {
            aligned.push(None);
        }
    }
    aligned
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

/// A candle's year in UTC, as `YYYY`. The year series has one bar per calendar year, so the
/// year is the whole date it needs.
pub fn format_year(ms: i64) -> String {
    let (year, _, _) = civil_from_days(ms.div_euclid(86_400_000));
    format!("{year:04}")
}

/// `YYYY-MM-DD` from a data source, at UTC midnight, as Unix milliseconds. A chart only
/// needs the calendar day, and a source's date label is already the day its own market
/// traded it, so the label round-trips through `format_date` unchanged.
pub fn parse_date_ms(date: &str) -> Option<i64> {
    let mut parts = date.trim().split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day) * 86_400_000)
}

/// Multiply a plain decimal string by ten to the power of `places`, exactly: the digits move,
/// no float is involved and no digit is invented. A negative `places` divides. Used where a
/// source counts a lot (100 shares) while the app counts a share, and to turn a source's
/// scaled integer into the decimal string every price is.
pub fn shift_decimal(raw: &str, places: i32) -> String {
    let raw = raw.trim();
    let (sign, digits) = match raw.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", raw),
    };
    let (integer, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let mut all = String::with_capacity(integer.len() + fraction.len());
    all.push_str(integer);
    all.push_str(fraction);
    if all.is_empty() {
        return "0".to_string();
    }
    let point = integer.len() as i64 + places as i64;
    let mut out = String::with_capacity(all.len() + 2);
    out.push_str(sign);
    if point <= 0 {
        out.push_str("0.");
        for _ in 0..-point {
            out.push('0');
        }
        out.push_str(&all);
    } else if point as usize >= all.len() {
        out.push_str(&all);
        for _ in all.len()..point as usize {
            out.push('0');
        }
    } else {
        let point = point as usize;
        out.push_str(&all[..point]);
        out.push('.');
        out.push_str(&all[point..]);
    }
    out
}

/// Fold an oldest-first monthly series into one candle per UTC calendar year. Open and close
/// are the first and last months' own strings, high and low are the months' extremes compared
/// exactly, and only the two volume sums are arithmetic. A pair's first and last years are
/// partial (listing and the current year) and stay as they are.
pub fn year_candles(months: Vec<Candle>) -> Vec<Candle> {
    let mut out: Vec<Candle> = Vec::new();
    for month in months {
        let year = year_of(month.time_ms);
        if let Some(current) = out.last_mut() {
            if year_of(current.time_ms) == year {
                if compare_price(&month.high, &current.high) == Ordering::Greater {
                    current.high = month.high;
                }
                if compare_price(&month.low, &current.low) == Ordering::Less {
                    current.low = month.low;
                }
                current.close = month.close;
                current.volume = sum_volume(&current.volume, &month.volume);
                current.quote_volume = sum_volume(&current.quote_volume, &month.quote_volume);
                continue;
            }
        }
        out.push(Candle {
            time_ms: year_start_ms(year),
            open: month.open,
            high: month.high,
            low: month.low,
            close: month.close,
            volume: month.volume,
            quote_volume: month.quote_volume,
        });
    }
    out
}

fn year_of(ms: i64) -> i64 {
    civil_from_days(ms.div_euclid(86_400_000)).0
}

fn year_start_ms(year: i64) -> i64 {
    days_from_civil(year, 1, 1) * 86_400_000
}

/// A date to days since the Unix epoch, the inverse of `civil_from_days`.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Compare two non-negative exchange decimal strings exactly, without a float in the way.
fn compare_price(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim(), b.trim());
    let (a_int, a_frac) = a.split_once('.').unwrap_or((a, ""));
    let (b_int, b_frac) = b.split_once('.').unwrap_or((b, ""));
    let a_int = a_int.trim_start_matches('0');
    let b_int = b_int.trim_start_matches('0');
    let a_int = if a_int.is_empty() { "0" } else { a_int };
    let b_int = if b_int.is_empty() { "0" } else { b_int };
    match a_int.len().cmp(&b_int.len()) {
        Ordering::Equal => {}
        order => return order,
    }
    match a_int.cmp(b_int) {
        Ordering::Equal => {}
        order => return order,
    }
    for i in 0..a_frac.len().max(b_frac.len()) {
        let x = a_frac.as_bytes().get(i).copied().unwrap_or(b'0');
        let y = b_frac.as_bytes().get(i).copied().unwrap_or(b'0');
        match x.cmp(&y) {
            Ordering::Equal => {}
            order => return order,
        }
    }
    Ordering::Equal
}

fn sum_volume(current: &str, add: &str) -> String {
    // A source that publishes no turnover leaves both empty; keep the fold empty too.
    if current.trim().is_empty() || add.trim().is_empty() {
        return String::new();
    }
    let total = current.trim().parse::<f64>().unwrap_or(0.0)
        + add.trim().parse::<f64>().unwrap_or(0.0);
    format!("{total:.8}")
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

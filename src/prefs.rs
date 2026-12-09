//! Preferences and the small last-quote cache. No secrets.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::{ExchangeId, Quote, Watched};
use crate::store;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    pub fn index(self) -> usize {
        match self {
            Appearance::System => 0,
            Appearance::Light => 1,
            Appearance::Dark => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Appearance::Light,
            2 => Appearance::Dark,
            _ => Appearance::System,
        }
    }

    pub fn dark(self, system_dark: bool) -> bool {
        match self {
            Appearance::System => system_dark,
            Appearance::Light => false,
            Appearance::Dark => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpDown {
    #[default]
    RedUp,
    GreenUp,
}

impl UpDown {
    pub fn index(self) -> usize {
        match self {
            UpDown::RedUp => 0,
            UpDown::GreenUp => 1,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => UpDown::GreenUp,
            _ => UpDown::RedUp,
        }
    }
}

pub const REFRESH_CHOICES: [u64; 4] = [5, 10, 30, 60];

/// Layout ranges, in points. Defaults match `theme::metrics` for a fresh settings file.
pub const TOP_BAR_H_MIN: i32 = 36;
pub const TOP_BAR_H_MAX: i32 = 76;
pub const DEFAULT_TOP_BAR_H: i32 = 50;
pub const TOP_CONTENT_Y_MIN: i32 = -16;
pub const TOP_CONTENT_Y_MAX: i32 = 16;
pub const ROW_H_MIN: i32 = 52;
pub const ROW_H_MAX: i32 = 96;
pub const DEFAULT_ROW_H: i32 = 65;
pub const BOTTOM_BAR_H_MIN: i32 = 48;
pub const BOTTOM_BAR_H_MAX: i32 = 88;
pub const DEFAULT_BOTTOM_BAR_H: i32 = 65;
pub const BOTTOM_CONTENT_Y_MIN: i32 = -16;
pub const BOTTOM_CONTENT_Y_MAX: i32 = 16;
/// Extra space below the phone's safe area and above the first header. Desktop windows
/// own their titlebar band instead, so this only applies where the app runs full screen.
pub const PHONE_TOP_PAD_MIN: i32 = 0;
pub const PHONE_TOP_PAD_MAX: i32 = 120;
pub const DEFAULT_PHONE_TOP_PAD: i32 = 0;

fn yes() -> bool {
    true
}

fn ten() -> u64 {
    10
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Prefs {
    /// Empty means "follow the system locale"; otherwise a catalog id such as `zh-CN`.
    #[serde(default)]
    pub locale: String,
    #[serde(default)]
    pub appearance: Appearance,
    #[serde(default)]
    pub up_down: UpDown,
    #[serde(default = "ten")]
    pub refresh_secs: u64,
    #[serde(default = "yes")]
    pub binance: bool,
    #[serde(default = "yes")]
    pub okx: bool,
    #[serde(default)]
    pub watched: Vec<Watched>,
    /// Height of the page header, in points.
    #[serde(default = "default_top_bar_h")]
    pub top_bar_h: i32,
    /// Vertical shift of the header's content; positive moves it down.
    #[serde(default)]
    pub top_content_y: i32,
    /// Height of one watchlist row, in points.
    #[serde(default = "default_row_h")]
    pub row_h: i32,
    /// Height of the bottom navigation bar, in points.
    #[serde(default = "default_bottom_bar_h")]
    pub bottom_bar_h: i32,
    /// Vertical shift of the bottom bar's content; positive moves it down.
    #[serde(default)]
    pub bottom_content_y: i32,
    /// Extra gap between the phone's safe area and the page header.
    #[serde(default)]
    pub phone_top_pad: i32,
}

fn default_top_bar_h() -> i32 {
    DEFAULT_TOP_BAR_H
}

fn default_row_h() -> i32 {
    DEFAULT_ROW_H
}

fn default_bottom_bar_h() -> i32 {
    DEFAULT_BOTTOM_BAR_H
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            locale: String::new(),
            appearance: Appearance::System,
            up_down: UpDown::RedUp,
            refresh_secs: 10,
            binance: true,
            okx: true,
            watched: Vec::new(),
            top_bar_h: DEFAULT_TOP_BAR_H,
            top_content_y: 0,
            row_h: DEFAULT_ROW_H,
            bottom_bar_h: DEFAULT_BOTTOM_BAR_H,
            bottom_content_y: 0,
            phone_top_pad: DEFAULT_PHONE_TOP_PAD,
        }
    }
}

impl Prefs {
    pub fn sanitize(&mut self) {
        if !REFRESH_CHOICES.contains(&self.refresh_secs) {
            self.refresh_secs = 10;
        }
        self.watched.retain(|w| !w.symbol.is_empty() && !w.base.is_empty() && !w.quote.is_empty());
        let mut seen = std::collections::HashSet::new();
        self.watched.retain(|w| seen.insert(w.key()));
        if !self.binance && !self.okx {
            self.binance = true;
        }
        self.top_bar_h = self.top_bar_h.clamp(TOP_BAR_H_MIN, TOP_BAR_H_MAX);
        self.top_content_y = self.top_content_y.clamp(TOP_CONTENT_Y_MIN, TOP_CONTENT_Y_MAX);
        self.row_h = self.row_h.clamp(ROW_H_MIN, ROW_H_MAX);
        self.bottom_bar_h = self.bottom_bar_h.clamp(BOTTOM_BAR_H_MIN, BOTTOM_BAR_H_MAX);
        self.bottom_content_y = self
            .bottom_content_y
            .clamp(BOTTOM_CONTENT_Y_MIN, BOTTOM_CONTENT_Y_MAX);
        self.phone_top_pad = self.phone_top_pad.clamp(PHONE_TOP_PAD_MIN, PHONE_TOP_PAD_MAX);
    }

    pub fn enabled(&self) -> Vec<ExchangeId> {
        let mut out = Vec::new();
        if self.binance {
            out.push(ExchangeId::Binance);
        }
        if self.okx {
            out.push(ExchangeId::Okx);
        }
        out
    }

    pub fn refresh_index(&self) -> usize {
        REFRESH_CHOICES
            .iter()
            .position(|secs| *secs == self.refresh_secs)
            .unwrap_or(1)
    }
}

fn path() -> Option<PathBuf> {
    store::data_dir().map(|dir| dir.join("prefs.json"))
}

pub fn load() -> Prefs {
    let Some(path) = path() else {
        return Prefs::default();
    };
    let mut prefs = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Prefs>(&text).ok())
        .unwrap_or_default();
    prefs.sanitize();
    prefs
}

pub fn save(prefs: &Prefs) -> std::io::Result<()> {
    let Some(path) = path() else {
        return Ok(());
    };
    let text = serde_json::to_string_pretty(prefs)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    store::write_atomic(&path, &text)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CachedQuote {
    key: String,
    last: String,
    change_pct: Option<f64>,
    high: Option<String>,
    low: Option<String>,
    at_ms: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct QuoteCache {
    #[serde(default)]
    quotes: Vec<CachedQuote>,
}

fn quote_path() -> Option<PathBuf> {
    store::data_dir().map(|dir| dir.join("quotes.json"))
}

pub fn load_quotes() -> std::collections::BTreeMap<String, Quote> {
    let Some(path) = quote_path() else {
        return Default::default();
    };
    let cache: QuoteCache = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    cache
        .quotes
        .into_iter()
        .map(|q| {
            (
                q.key,
                Quote {
                    last: q.last,
                    change_pct: q.change_pct,
                    high: q.high,
                    low: q.low,
                    at_ms: q.at_ms,
                },
            )
        })
        .collect()
}

pub fn save_quotes(quotes: &std::collections::BTreeMap<String, Quote>) -> std::io::Result<()> {
    let Some(path) = quote_path() else {
        return Ok(());
    };
    let cache = QuoteCache {
        quotes: quotes
            .iter()
            .map(|(key, quote)| CachedQuote {
                key: key.clone(),
                last: quote.last.clone(),
                change_pct: quote.change_pct,
                high: quote.high.clone(),
                low: quote.low.clone(),
                at_ms: quote.at_ms,
            })
            .collect(),
    };
    let text = serde_json::to_string(&cache)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    store::write_atomic(&path, &text)
}

/// The market-cap ranking the markets tab reads before CoinGecko is asked again.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RankCache {
    pub fetched_at: i64,
    pub symbols: Vec<String>,
}

fn rank_path() -> Option<PathBuf> {
    store::data_dir().map(|dir| dir.join("markets.json"))
}

pub fn load_rank() -> Option<RankCache> {
    let path = rank_path()?;
    let cache: RankCache = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())?;
    (!cache.symbols.is_empty()).then_some(cache)
}

pub fn save_rank(cache: &RankCache) -> std::io::Result<()> {
    let Some(path) = rank_path() else {
        return Ok(());
    };
    let text = serde_json::to_string(cache)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    store::write_atomic(&path, &text)
}

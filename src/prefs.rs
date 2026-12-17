//! Preferences and the small last-quote cache. No secrets.

use std::fs;
use std::path::PathBuf;

use rune::WindowPlacement;
use serde::{Deserialize, Serialize};

use crate::model::{Interval, Quote, Watched};
use crate::store;

/// The appearance choice. Serialized as `"system"` / `"light"` / `"dark"`: the Android
/// activity reads this one field back out of `prefs.json` to tint the system bar icons
/// (`android/src/dev/market/MarketActivity.kt`), so a rename or a new value has to update both.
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
    RedUp,
    #[default]
    GreenUp,
}

impl UpDown {
    pub fn index(self) -> usize {
        match self {
            UpDown::GreenUp => 0,
            UpDown::RedUp => 1,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            0 => UpDown::GreenUp,
            _ => UpDown::RedUp,
        }
    }
}

pub const REFRESH_CHOICES: [u64; 4] = [5, 10, 30, 60];

/// Layout ranges, in points. Defaults match `theme::metrics` for a fresh settings file.
pub const ROW_H_MIN: i32 = 52;
pub const ROW_H_MAX: i32 = 96;
pub const DEFAULT_ROW_H: i32 = 65;
pub const BOTTOM_BAR_H_MIN: i32 = 48;
pub const BOTTOM_BAR_H_MAX: i32 = 88;
pub const DEFAULT_BOTTOM_BAR_H: i32 = 65;
pub const BOTTOM_CONTENT_Y_MIN: i32 = -16;
pub const BOTTOM_CONTENT_Y_MAX: i32 = 16;
/// Extra space below the phone's safe area and above the page content. Desktop windows
/// own their titlebar band instead, so this only applies where the app runs full screen.
/// Space above the phone content, in points, measured from the window's top edge — not from
/// the platform's safe area. A phone draws edge to edge under the status bar, so this is the
/// inset the scroll content starts at and the band it slides under; the slider never reaches 0,
/// because 20 pt is the smallest gap that still keeps the first row off the clock.
pub const PHONE_TOP_PAD_MIN: i32 = 20;
pub const PHONE_TOP_PAD_MAX: i32 = 200;
pub const DEFAULT_PHONE_TOP_PAD: i32 = 50;

fn ten() -> u64 {
    10
}

/// The desktop window's last frame, saved so the next launch reopens in the same place.
/// The fields are the ones `WindowPlacement` restores; the display/work-area hints are not
/// kept because Rune revalidates the saved position against the connected displays at open.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowFrame {
    pub position: (i32, i32),
    pub size: (u32, u32),
    pub scale: f64,
    pub maximized: bool,
    pub full_screen: bool,
    #[serde(default)]
    pub restore: Option<((i32, i32), (u32, u32))>,
}

impl WindowFrame {
    pub fn from_placement(placement: WindowPlacement) -> Self {
        Self {
            position: placement.position,
            size: placement.content_size,
            scale: placement.scale,
            maximized: placement.maximized,
            full_screen: placement.full_screen,
            restore: placement.restore,
        }
    }

    pub fn placement(self) -> WindowPlacement {
        WindowPlacement {
            position: self.position,
            content_size: self.size,
            scale: self.scale,
            maximized: self.maximized,
            full_screen: self.full_screen,
            restore: self.restore,
            ..WindowPlacement::default()
        }
    }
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
    #[serde(default)]
    pub watched: Vec<Watched>,
    /// Height of one watchlist row, in points.
    #[serde(default = "default_row_h")]
    pub row_h: i32,
    /// Height of the bottom navigation bar, in points.
    #[serde(default = "default_bottom_bar_h")]
    pub bottom_bar_h: i32,
    /// Vertical shift of the bottom bar's content; positive moves it down.
    #[serde(default)]
    pub bottom_content_y: i32,
    /// Extra gap between the phone's safe area and the page content.
    #[serde(default)]
    pub phone_top_pad: i32,
    /// The K-line modal's last chosen interval; every new chart opens on it.
    pub chart_interval: Interval,
    /// The desktop window's last frame; `None` opens centred on the first launch.
    #[serde(default)]
    pub window_placement: Option<WindowFrame>,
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
            up_down: UpDown::GreenUp,
            refresh_secs: 10,
            watched: Vec::new(),
            row_h: DEFAULT_ROW_H,
            bottom_bar_h: DEFAULT_BOTTOM_BAR_H,
            bottom_content_y: 0,
            phone_top_pad: DEFAULT_PHONE_TOP_PAD,
            chart_interval: Interval::Day,
            window_placement: None,
        }
    }
}

impl Prefs {
    pub fn sanitize(&mut self) {
        if !REFRESH_CHOICES.contains(&self.refresh_secs) {
            self.refresh_secs = 10;
        }
        sanitize_watched(&mut self.watched);
        self.row_h = self.row_h.clamp(ROW_H_MIN, ROW_H_MAX);
        self.bottom_bar_h = self.bottom_bar_h.clamp(BOTTOM_BAR_H_MIN, BOTTOM_BAR_H_MAX);
        self.bottom_content_y = self
            .bottom_content_y
            .clamp(BOTTOM_CONTENT_Y_MIN, BOTTOM_CONTENT_Y_MAX);
        self.phone_top_pad = self.phone_top_pad.clamp(PHONE_TOP_PAD_MIN, PHONE_TOP_PAD_MAX);
        if let Some(frame) = self.window_placement.as_mut() {
            if !frame.scale.is_finite() || frame.scale <= 0.0 {
                frame.scale = 1.0;
            }
        }
    }

    pub fn refresh_index(&self) -> usize {
        REFRESH_CHOICES
            .iter()
            .position(|secs| *secs == self.refresh_secs)
            .unwrap_or(1)
    }
}

/// Drop rows that cannot be shown and rows of the same `(exchange, symbol)` pair. Applied to
/// the saved list and to a list downloaded from R2 before it replaces the local one.
pub fn sanitize_watched(rows: &mut Vec<Watched>) {
    rows.retain(|w| !w.symbol.is_empty() && !w.base.is_empty() && !w.quote.is_empty());
    let mut seen = std::collections::HashSet::new();
    rows.retain(|w| seen.insert(w.key()));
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

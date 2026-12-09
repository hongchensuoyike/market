//! One state machine for the two tabs, the search sheet and the refresh loop.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Latest, TextEdit, Tx};
use rune_kit::SwipeState;

use crate::exchanges::{self, FeedOutcome, Registry, SearchOutcome};
use crate::i18n;
use crate::model::{
    format_time, now_ms, ExchangeId, FetchError, Quote, SearchHit, Watched,
};
use crate::prefs::{self, Appearance, Prefs, UpDown, REFRESH_CHOICES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Watchlist,
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchPhase {
    Idle,
    Loading,
    Ready,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedState {
    Idle,
    Loading,
    Ready,
    Partial(Vec<(ExchangeId, FetchError)>),
}

pub struct State {
    pub screen: Screen,
    pub prefs: Prefs,
    pub watched: Vec<Watched>,
    pub quotes: BTreeMap<String, Quote>,
    pub feed: FeedState,
    pub now: i64,
    pub next_refresh: f64,
    pub last_refresh_at: Option<i64>,

    pub search_open: bool,
    pub query: TextEdit,
    /// The text the last search was started for. The kit's TextInput does not forward an
    /// input-change hook, so `tick` watches this instead.
    last_query: String,
    pub search_phase: SearchPhase,
    pub hits: Vec<SearchHit>,
    pub search_errors: Vec<(ExchangeId, FetchError)>,

    pub clear_confirm: bool,
    pub swipe: SwipeState<String>,
    pub is_scene: bool,
    /// True when the app is the device (no desktop titlebar band). Drives the phone-only
    /// layout controls and the extra top inset.
    pub mobile: bool,

    registry: Arc<Registry>,
    search_job: Latest<SearchOutcome>,
    feed_job: Latest<FeedOutcome>,
}

impl Default for State {
    fn default() -> Self {
        let prefs = prefs::load();
        let locale = if prefs.locale.is_empty() {
            i18n::system_locale()
        } else {
            i18n::find_locale(&prefs.locale).unwrap_or(0)
        };
        i18n::set_locale(locale);
        let quotes = prefs::load_quotes();
        let last_refresh_at = quotes.values().map(|quote| quote.at_ms).max();
        Self {
            screen: Screen::Watchlist,
            watched: prefs.watched.clone(),
            prefs,
            quotes,
            feed: FeedState::Idle,
            now: now_ms(),
            next_refresh: 0.0,
            last_refresh_at,
            search_open: false,
            query: TextEdit::new(""),
            last_query: String::new(),
            search_phase: SearchPhase::Idle,
            hits: Vec::new(),
            search_errors: Vec::new(),
            clear_confirm: false,
            swipe: SwipeState::new(),
            is_scene: false,
            mobile: cfg!(any(target_os = "android", target_os = "ios")),
            registry: exchanges::shared(),
            search_job: Latest::default().debounce(Duration::from_millis(250)),
            feed_job: Latest::default(),
        }
    }
}

impl State {
    pub fn set_wakers(&mut self, waker: rune::Waker) {
        self.search_job.set_waker(waker.clone());
        self.feed_job.set_waker(waker);
    }

    pub fn begin(&mut self, tx: &mut Tx) {
        if self.is_scene {
            return;
        }
        let registry = self.registry.clone();
        let _ = rune::task::spawn("market-metadata", move || registry.prefetch());
        self.next_refresh = 0.0;
        tx.request_poll();
    }

    pub fn close(&mut self) {
        self.search_job.cancel();
        self.feed_job.cancel();
        if !self.is_scene {
            self.persist_now();
            let _ = prefs::save_quotes(&self.quotes);
        }
    }

    pub fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        self.now = now_ms();

        if self.query.text != self.last_query {
            self.query_changed();
            changed = true;
        }

        if let Some(outcome) = self.search_job.take() {
            self.apply_search(outcome);
            changed = true;
        }
        if let Some(outcome) = self.feed_job.take() {
            self.apply_feed(outcome, clock, tx);
            changed = true;
        }

        let live = !self.is_scene;
        let active = live
            && self.screen == Screen::Watchlist
            && !self.search_open
            && !self.watched.is_empty();
        if active && !matches!(self.feed, FeedState::Loading) {
            if clock >= self.next_refresh {
                self.start_feed(clock, tx);
                changed = true;
            } else {
                tx.wake_at(self.next_refresh);
            }
        }
        changed
    }

    fn start_feed(&mut self, clock: f64, tx: &mut Tx) {
        let rows = self.watched.clone();
        let enabled = self.prefs.enabled();
        let registry = self.registry.clone();
        self.feed = FeedState::Loading;
        self.feed_job
            .request(rows, move |rows| registry.feed(&rows, &enabled));
        self.next_refresh = clock + self.prefs.refresh_secs as f64;
        tx.wake_at(self.next_refresh);
    }

    fn apply_feed(&mut self, outcome: FeedOutcome, clock: f64, tx: &mut Tx) {
        for (key, quote) in outcome.quotes {
            self.quotes.insert(key, quote);
        }
        // A refresh can land after a row was removed or the list was cleared.
        self.quotes.retain(|key, _| {
            self.watched.iter().any(|row| row.key() == *key)
        });
        self.last_refresh_at = Some(now_ms());
        let interval = self.prefs.refresh_secs as f64;
        if outcome.errors.is_empty() {
            self.feed = FeedState::Ready;
            self.next_refresh = clock + interval;
        } else {
            self.next_refresh = clock + (interval * 2.0).min(60.0);
            self.feed = FeedState::Partial(outcome.errors);
        }
        tx.wake_at(self.next_refresh);
    }

    pub fn refresh_now(&mut self, tx: &mut Tx) {
        self.next_refresh = 0.0;
        tx.request_poll();
    }

    pub fn set_screen(&mut self, screen: Screen, tx: &mut Tx) {
        if self.screen == screen {
            return;
        }
        self.screen = screen;
        if screen == Screen::Watchlist {
            self.next_refresh = 0.0;
            tx.request_poll();
        }
    }

    pub fn open_search(&mut self) {
        self.search_open = true;
        self.query = TextEdit::new("");
        self.last_query.clear();
        self.hits.clear();
        self.search_errors.clear();
        self.search_phase = SearchPhase::Idle;
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
        self.query = TextEdit::new("");
        self.last_query.clear();
        self.hits.clear();
        self.search_errors.clear();
        self.search_phase = SearchPhase::Idle;
    }

    /// Seed a scene's query without making `tick` treat it as fresh typing.
    pub fn set_scene_query(&mut self, text: &str) {
        self.query = TextEdit::new(text);
        self.last_query = text.to_string();
    }

    pub fn query_changed(&mut self) {
        self.last_query = self.query.text.clone();
        let query = self.query.text.trim().to_string();
        if query.is_empty() {
            self.hits.clear();
            self.search_errors.clear();
            self.search_phase = SearchPhase::Idle;
            return;
        }
        self.search_phase = SearchPhase::Loading;
        // A scene may still be driven by a real window (`--scene`); it must stay offline.
        if self.is_scene {
            return;
        }
        let enabled = self.prefs.enabled();
        let registry = self.registry.clone();
        self.search_job
            .request(query, move |query| registry.search(&query, &enabled));
    }

    fn apply_search(&mut self, outcome: SearchOutcome) {
        if self.query.text.trim().is_empty() {
            return;
        }
        self.hits = outcome.hits;
        self.search_errors = outcome.errors;
        self.search_phase = if self.hits.is_empty() && !self.search_errors.is_empty() {
            SearchPhase::Failed
        } else {
            SearchPhase::Ready
        };
    }

    pub fn add_hit(&mut self, hit: SearchHit, tx: &mut Tx) {
        let key = hit.key();
        if self.watched.iter().any(|row| row.key() == key) {
            return;
        }
        self.watched.insert(0, hit.watched());
        self.next_refresh = 0.0;
        self.search_open = false;
        self.query = TextEdit::new("");
        self.last_query.clear();
        self.hits.clear();
        self.search_errors.clear();
        self.search_phase = SearchPhase::Idle;
        self.persist();
        // The new row goes to the top; show it.
        tx.scroll_to_y("body", 0.0);
    }

    pub fn is_added(&self, hit: &SearchHit) -> bool {
        let key = hit.key();
        self.watched.iter().any(|row| row.key() == key)
    }

    pub fn remove(&mut self, key: &str) {
        if self.swipe.open_row().is_some_and(|(id, _)| id == key) {
            let _ = self.swipe.close();
        }
        self.watched.retain(|row| row.key() != key);
        self.quotes.remove(key);
        if self.watched.is_empty() {
            self.feed = FeedState::Idle;
        }
        self.next_refresh = 0.0;
        self.persist();
    }

    pub fn clear_watchlist(&mut self) {
        let _ = self.swipe.close();
        self.watched.clear();
        self.quotes.clear();
        self.feed = FeedState::Idle;
        self.clear_confirm = false;
        self.next_refresh = 0.0;
        self.persist();
    }

    pub fn locale_choice(&self) -> usize {
        if self.prefs.locale.is_empty() {
            0
        } else {
            i18n::find_locale(&self.prefs.locale).map_or(0, |index| index + 1)
        }
    }

    pub fn set_locale_choice(&mut self, choice: usize) {
        match choice {
            0 => {
                self.prefs.locale.clear();
                i18n::set_locale(i18n::system_locale());
            }
            1 => {
                self.prefs.locale = "en".into();
                i18n::set_locale(0);
            }
            _ => {
                self.prefs.locale = "zh-CN".into();
                i18n::set_locale(1);
            }
        }
        self.persist();
    }

    pub fn set_appearance(&mut self, index: usize) {
        self.prefs.appearance = Appearance::from_index(index);
        self.persist();
    }

    pub fn set_up_down(&mut self, index: usize) {
        self.prefs.up_down = UpDown::from_index(index);
        self.persist();
    }

    pub fn set_refresh(&mut self, index: usize) {
        self.prefs.refresh_secs = REFRESH_CHOICES
            .get(index)
            .copied()
            .unwrap_or(10);
        self.next_refresh = 0.0;
        self.persist();
    }

    /// Bar and row geometry is plain UI preference: no secret, saved with the rest.
    /// Values are clamped here as well as on load.
    pub fn top_bar_h(&self) -> f32 {
        self.prefs.top_bar_h as f32
    }

    pub fn top_content_y(&self) -> f32 {
        self.prefs.top_content_y as f32
    }

    pub fn row_h(&self) -> f32 {
        self.prefs.row_h as f32
    }

    pub fn bottom_bar_h(&self) -> f32 {
        self.prefs.bottom_bar_h as f32
    }

    pub fn bottom_content_y(&self) -> f32 {
        self.prefs.bottom_content_y as f32
    }

    pub fn phone_top_inset(&self) -> f32 {
        self.prefs.phone_top_pad as f32
    }

    pub fn set_top_bar_h(&mut self, px: i32) {
        self.prefs.top_bar_h = px.clamp(prefs::TOP_BAR_H_MIN, prefs::TOP_BAR_H_MAX);
        self.persist();
    }

    pub fn set_top_content_y(&mut self, px: i32) {
        self.prefs.top_content_y = px.clamp(prefs::TOP_CONTENT_Y_MIN, prefs::TOP_CONTENT_Y_MAX);
        self.persist();
    }

    pub fn set_row_h(&mut self, px: i32) {
        self.prefs.row_h = px.clamp(prefs::ROW_H_MIN, prefs::ROW_H_MAX);
        self.persist();
    }

    pub fn set_bottom_bar_h(&mut self, px: i32) {
        self.prefs.bottom_bar_h = px.clamp(prefs::BOTTOM_BAR_H_MIN, prefs::BOTTOM_BAR_H_MAX);
        self.persist();
    }

    pub fn set_bottom_content_y(&mut self, px: i32) {
        self.prefs.bottom_content_y =
            px.clamp(prefs::BOTTOM_CONTENT_Y_MIN, prefs::BOTTOM_CONTENT_Y_MAX);
        self.persist();
    }

    pub fn set_phone_top_pad(&mut self, px: i32) {
        self.prefs.phone_top_pad = px.clamp(prefs::PHONE_TOP_PAD_MIN, prefs::PHONE_TOP_PAD_MAX);
        self.persist();
    }

    pub fn toggle_binance(&mut self) {
        if self.prefs.binance && !self.prefs.okx {
            return;
        }
        self.prefs.binance = !self.prefs.binance;
        self.next_refresh = 0.0;
        self.persist();
    }

    pub fn toggle_okx(&mut self) {
        if self.prefs.okx && !self.prefs.binance {
            return;
        }
        self.prefs.okx = !self.prefs.okx;
        self.next_refresh = 0.0;
        self.persist();
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.prefs.appearance.dark(system_dark)
    }

    pub fn locale(&self) -> usize {
        i18n::locale()
    }

    pub fn updated_text(&self) -> Option<String> {
        self.last_refresh_at.map(|at| {
            let time = format_time(at, self.locale());
            crate::tf!("watchlist.updated", &[("time", &time)])
        })
    }

    /// The one-line footer error: both exchanges down makes it a network error; one makes it
    /// that exchange's error.
    pub fn feed_error(&self) -> Option<String> {
        let FeedState::Partial(errors) = &self.feed else {
            return None;
        };
        if errors.len() >= ExchangeId::ALL.len() {
            return Some(crate::t!("watchlist.network_error").to_string());
        }
        errors.first().map(|(exchange, error)| {
            let name = exchange.name();
            let text = error.text();
            crate::tf!(
                "watchlist.exchange_error",
                &[("exchange", &name), ("reason", &text)]
            )
        })
    }

    pub fn up_color(&self) -> bool {
        matches!(self.prefs.up_down, UpDown::RedUp)
    }

    fn persist(&mut self) {
        self.prefs.watched = self.watched.clone();
        if self.is_scene {
            return;
        }
        // Rapid toggles queue several small writes; only the newest one may land.
        static LATEST: AtomicU64 = AtomicU64::new(0);
        let seq = LATEST.fetch_add(1, Ordering::Relaxed) + 1;
        let prefs = self.prefs.clone();
        let _ = rune::task::spawn("market-prefs", move || {
            if LATEST.load(Ordering::Relaxed) == seq {
                let _ = prefs::save(&prefs);
            }
        });
    }

    fn persist_now(&mut self) {
        self.prefs.watched = self.watched.clone();
        if self.is_scene {
            return;
        }
        let _ = prefs::save(&self.prefs);
    }

    pub fn scene_state(&mut self) {
        self.is_scene = true;
        self.screen = Screen::Watchlist;
        self.prefs = Prefs::default();
        self.watched.clear();
        self.quotes.clear();
        self.feed = FeedState::Idle;
        self.search_open = false;
        self.query = TextEdit::new("");
        self.last_query.clear();
        self.hits.clear();
        self.search_errors.clear();
        self.clear_confirm = false;
        self.swipe = SwipeState::new();
        self.mobile = cfg!(any(target_os = "android", target_os = "ios"));
        self.next_refresh = 0.0;
        self.last_refresh_at = None;
    }

    pub fn seed_quote(&mut self, row: Watched, last: &str, change: f64, at: i64) {
        self.quotes.insert(
            row.key(),
            Quote {
                last: last.into(),
                change_pct: Some(change),
                high: None,
                low: None,
                at_ms: at,
            },
        );
        self.watched.push(row);
        self.last_refresh_at = Some(at);
    }
}


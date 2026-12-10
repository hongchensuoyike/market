//! One state machine for the three tabs, the search sheet and the refresh loop.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Latest, TextEdit, Tx};
use rune_kit::SwipeState;

use crate::coins::CoinIcons;
use crate::exchanges::{self, FeedOutcome, Registry, SearchOutcome};
use crate::i18n;
use crate::model::{Candle, ExchangeId, FetchError, Interval, Quote, SearchHit, Watched};
use crate::prefs::{self, Appearance, Prefs, UpDown, REFRESH_CHOICES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Watchlist,
    Markets,
    Settings,
}

/// Loading the market-cap ranking and resolving it against Binance's contract list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MarketsPhase {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed(FetchError),
}

/// The markets tab: the ranked rows and the quotes for exactly those pairs.
#[derive(Clone, Debug, Default)]
pub struct Markets {
    pub rows: Vec<Watched>,
    pub quotes: BTreeMap<String, Quote>,
    pub feed: FeedState,
    pub phase: MarketsPhase,
    /// Whether the list stands off its own top. The bottom bar reads it: at rest the markets
    /// slot opens search, scrolled it scrolls back instead.
    pub scrolled: bool,
}

/// How many candles one K-line request asks for. Sixty bars is two months daily, about a
/// year weekly and five years monthly, which fills the modal's plot without scrolling. The
/// yearly series asks the registry for months instead and folds them in `year_candles`.
pub const CHART_BARS: usize = 60;

/// The K-line modal: one pair at one interval, showing the candle's fields and two volumes.
#[derive(Clone, Debug)]
pub struct ChartState {
    pub row: Watched,
    pub interval: Interval,
    pub phase: ChartPhase,
    /// Oldest first, as the chart draws them.
    pub candles: Vec<Candle>,
    /// The candle the pointer is reading, if any; the newest when `None`.
    pub hover: Option<usize>,
    /// The pointed candle's price level the pointer is at, highest first: 0 high, 1 the higher
    /// of open and close, 2 the lower of the two, 3 low. `None` off the candle card, where no
    /// price is named and no readout shows.
    pub level: Option<u8>,
    /// The plot's laid-out width in points, reported after layout. The readout puts its price
    /// box on the side the hovered candle leaves room for, so it needs the real width.
    pub plot_w: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartPhase {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed(FetchError),
}

/// A finished candle request, tagged with what asked for it so a late answer for an older
/// pair or interval is dropped instead of shown.
#[derive(Clone, Debug)]
pub struct ChartOutcome {
    pub key: String,
    pub interval: Interval,
    pub result: Result<Vec<Candle>, FetchError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchPhase {
    Idle,
    Loading,
    Ready,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FeedState {
    #[default]
    Idle,
    Loading,
    Ready,
    Partial(Vec<(ExchangeId, FetchError)>),
}

/// A press-and-hold row drag that reorders the watchlist. The list is already reordered
/// while the gesture runs, so a cancelled drag puts the original order back.
#[derive(Clone, Debug)]
pub struct Reorder {
    key: String,
    from: usize,
    original: Vec<Watched>,
}

pub struct State {
    pub screen: Screen,
    pub prefs: Prefs,
    pub watched: Vec<Watched>,
    pub quotes: BTreeMap<String, Quote>,
    pub feed: FeedState,
    pub markets: Markets,
    pub next_refresh: f64,
    /// The K-line modal, open over either list page. `None` when it is closed.
    pub chart: Option<ChartState>,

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
    /// The row being dragged to a new position, if any.
    pub reorder: Option<Reorder>,
    /// The bundled coin logos, decoded off-thread on first sight.
    pub coin_icons: CoinIcons,
    pub is_scene: bool,
    /// True when the app is the device (no desktop titlebar band). Drives the phone-only
    /// layout controls and the extra top inset.
    pub mobile: bool,

    registry: Arc<Registry>,
    search_job: Latest<SearchOutcome>,
    feed_job: Latest<FeedOutcome>,
    market_rows_job: Latest<Result<Vec<Watched>, FetchError>>,
    market_feed_job: Latest<FeedOutcome>,
    chart_job: Latest<ChartOutcome>,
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
        Self {
            screen: Screen::Watchlist,
            watched: prefs.watched.clone(),
            prefs,
            quotes,
            feed: FeedState::Idle,
            markets: Markets::default(),
            next_refresh: 0.0,
            chart: None,
            search_open: false,
            query: TextEdit::new(""),
            last_query: String::new(),
            search_phase: SearchPhase::Idle,
            hits: Vec::new(),
            search_errors: Vec::new(),
            clear_confirm: false,
            swipe: SwipeState::new(),
            reorder: None,
            coin_icons: CoinIcons::default(),
            is_scene: false,
            mobile: cfg!(any(target_os = "android", target_os = "ios")),
            registry: exchanges::shared(),
            search_job: Latest::default().debounce(Duration::from_millis(250)),
            feed_job: Latest::default(),
            market_rows_job: Latest::default(),
            market_feed_job: Latest::default(),
            chart_job: Latest::default(),
        }
    }
}

impl State {
    pub fn set_wakers(&mut self, waker: rune::Waker) {
        self.coin_icons.set_waker(waker.clone());
        self.search_job.set_waker(waker.clone());
        self.feed_job.set_waker(waker.clone());
        self.market_rows_job.set_waker(waker.clone());
        self.market_feed_job.set_waker(waker.clone());
        self.chart_job.set_waker(waker);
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
        self.market_rows_job.cancel();
        self.market_feed_job.cancel();
        self.chart_job.cancel();
        if !self.is_scene {
            self.persist_now();
            let _ = prefs::save_quotes(&self.quotes);
        }
    }

    pub fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;

        if self.query.text != self.last_query {
            self.query_changed();
            changed = true;
        }

        if let Some(outcome) = self.search_job.take() {
            self.apply_search(outcome);
            changed = true;
        }
        if let Some(outcome) = self.market_rows_job.take() {
            self.apply_market_rows(outcome, tx);
            changed = true;
        }
        if let Some(outcome) = self.feed_job.take() {
            self.apply_feed(outcome, clock, tx);
            changed = true;
        }
        if let Some(outcome) = self.market_feed_job.take() {
            self.apply_market_feed(outcome, clock, tx);
            changed = true;
        }
        if let Some(outcome) = self.chart_job.take() {
            changed |= self.apply_chart(outcome);
        }

        self.load_coin_icons(tx.scale());
        if self.is_scene {
            // A scene is a fixture: its art is part of the expected pixels.
            self.coin_icons.settle();
        }

        let live = !self.is_scene;
        // A modal over the page hides both lists, so the chart or the search sheet stops the
        // refresh loop the same way an invisible tab does.
        let visible = live && !self.search_open && self.chart.is_none();
        let (active, loading) = match self.screen {
            Screen::Watchlist => (
                visible && !self.watched.is_empty(),
                matches!(self.feed, FeedState::Loading),
            ),
            Screen::Markets => (
                visible && !self.markets.rows.is_empty(),
                matches!(self.markets.feed, FeedState::Loading),
            ),
            Screen::Settings => (false, false),
        };
        if active && !loading {
            if clock >= self.next_refresh {
                if self.screen == Screen::Markets {
                    self.start_market_feed(clock, tx);
                } else {
                    self.start_feed(clock, tx);
                }
                changed = true;
            } else {
                tx.wake_at(self.next_refresh);
            }
        }
        changed
    }

    /// Ask the image worker for the logos of the visible rows. Nothing is returned: the
    /// worker's wake redraws the rows once a decode lands, and until then they show a monogram.
    fn load_coin_icons(&mut self, scale: f32) {
        match self.screen {
            Screen::Watchlist => {
                self.coin_icons
                    .ensure(self.watched.iter().map(|row| row.base.as_str()), scale);
            }
            Screen::Markets => {
                self.coin_icons
                    .ensure(self.markets.rows.iter().map(|row| row.base.as_str()), scale);
            }
            Screen::Settings => {}
        }
        if self.search_open {
            self.coin_icons
                .ensure(self.hits.iter().map(|hit| hit.base.as_str()), scale);
        }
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

    /// Resolve the cached ranking into Binance pairs, then quote them straight away.
    fn apply_market_rows(&mut self, outcome: Result<Vec<Watched>, FetchError>, tx: &mut Tx) {
        match outcome {
            Ok(rows) => {
                self.markets.rows = rows;
                self.markets.phase = MarketsPhase::Ready;
                self.markets.feed = FeedState::Idle;
                self.markets
                    .quotes
                    .retain(|key, _| self.markets.rows.iter().any(|row| row.key() == *key));
                self.next_refresh = 0.0;
                tx.request_poll();
            }
            Err(error) => {
                self.markets.phase = MarketsPhase::Failed(error);
                self.markets.feed = FeedState::Idle;
            }
        }
    }

    /// The markets page is Binance-only by definition, so it asks Binance even when the
    /// watchlist's exchange switch has it off.
    fn start_market_feed(&mut self, clock: f64, tx: &mut Tx) {
        let rows = self.markets.rows.clone();
        let registry = self.registry.clone();
        self.markets.feed = FeedState::Loading;
        self.market_feed_job
            .request(rows, move |rows| registry.feed(&rows, &[ExchangeId::Binance]));
        self.next_refresh = clock + self.prefs.refresh_secs as f64;
        tx.wake_at(self.next_refresh);
    }

    fn apply_market_feed(&mut self, outcome: FeedOutcome, clock: f64, tx: &mut Tx) {
        for (key, quote) in outcome.quotes {
            self.markets.quotes.insert(key, quote);
        }
        let interval = self.prefs.refresh_secs as f64;
        if outcome.errors.is_empty() {
            self.markets.feed = FeedState::Ready;
            self.next_refresh = clock + interval;
        } else {
            self.next_refresh = clock + (interval * 2.0).min(60.0);
            self.markets.feed = FeedState::Partial(outcome.errors);
        }
        tx.wake_at(self.next_refresh);
    }

    pub fn refresh_now(&mut self, tx: &mut Tx) {
        self.next_refresh = 0.0;
        tx.request_poll();
    }

    pub fn set_screen(&mut self, screen: Screen, tx: &mut Tx) {
        // A press anywhere but the open delete tray belongs to the tray first: it closes and
        // stops there, so the tab under the finger never switches on that same press.
        if self.dismiss_swipe() {
            return;
        }
        // The search page stands in for the tab that opened it, so a tab press leaves it,
        // including the press on that same tab.
        if self.search_open {
            self.close_search();
        }
        if self.screen == screen {
            // A press on the tab of the page already on screen is that page's own gesture:
            // the watchlist returns to its first row and asks for fresh quotes, and settings
            // returns to its first card. The markets slot is an action of its own there, so a
            // tab press on that page has nothing left to do.
            match screen {
                Screen::Watchlist => self.watchlist_top(tx),
                Screen::Settings => Self::settings_top(tx),
                Screen::Markets => {}
            }
            return;
        }
        self.screen = screen;
        match screen {
            Screen::Watchlist => {
                self.next_refresh = 0.0;
                tx.request_poll();
            }
            Screen::Markets => self.reload_markets(tx),
            Screen::Settings => {}
        }
    }

    /// Entering the markets tab: keep the ranking if it already resolved, otherwise ask for it.
    pub fn reload_markets(&mut self, tx: &mut Tx) {
        self.next_refresh = 0.0;
        if self.markets.rows.is_empty() {
            self.load_market_rows(tx);
        } else {
            tx.request_poll();
        }
    }

    fn load_market_rows(&mut self, tx: &mut Tx) {
        if self.is_scene || matches!(self.markets.phase, MarketsPhase::Loading) {
            return;
        }
        self.markets.phase = MarketsPhase::Loading;
        let registry = self.registry.clone();
        self.market_rows_job.request((), move |_| registry.market_rows());
        tx.request_poll();
    }

    /// Whether the markets list stands scrolled off its own top, so its bottom-bar slot offers
    /// the way back instead of search. A page with no rows has no scroll to undo.
    pub fn markets_scrolled(&self) -> bool {
        self.markets.scrolled && !self.markets.rows.is_empty()
    }

    /// The markets slot in the bottom bar once the list is scrolled off its top. It reports
    /// itself at the top straight away, so the slot offers search while the glide runs.
    pub fn scroll_markets_top(&mut self, tx: &mut Tx) {
        self.markets.scrolled = false;
        tx.scroll_to_y("body", 0.0);
    }

    /// The bottom bar's watchlist slot while that tab is already on screen: back to the
    /// first row and a fresh set of quotes. A list that is already at its top still refreshes.
    pub fn watchlist_top(&mut self, tx: &mut Tx) {
        tx.scroll_to_y("body", 0.0);
        self.refresh_now(tx);
    }

    /// The bottom bar's settings slot while that tab is already on screen: back to the first
    /// card. The page has no feed, so this is the scroll alone.
    pub fn settings_top(tx: &mut Tx) {
        tx.scroll_to_y("body", 0.0);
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

    /// Open the K-line modal on a row and ask for the daily series. Used by both list pages.
    pub fn open_chart(&mut self, row: Watched) {
        // The first press outside an open tray only hides it; the row under the finger must
        // not also open its chart.
        if self.dismiss_swipe() {
            return;
        }
        self.chart = Some(ChartState {
            row,
            interval: Interval::Day,
            phase: ChartPhase::Loading,
            candles: Vec::new(),
            hover: None,
            level: None,
            plot_w: 0.0,
        });
        self.start_chart();
    }

    /// Point the header's five fields at one candle while the pointer is over the plot, or
    /// back at the newest one when it leaves. Leaving the plot also drops its price level.
    pub fn hover_chart(&mut self, index: Option<usize>) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        let index = index.filter(|i| *i < chart.candles.len());
        if index.is_none() {
            if chart.hover.is_none() && chart.level.is_none() {
                return;
            }
            chart.hover = None;
            chart.level = None;
            return;
        }
        if chart.hover == index {
            return;
        }
        chart.hover = index;
    }

    /// Point the plot at one candle and, over the candle card, one of its price levels. Over
    /// the volume card `level` is `None`: the candle is read but no price is named.
    pub fn read_chart(&mut self, index: usize, level: Option<u8>) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        if chart.candles.is_empty() {
            return;
        }
        let index = index.min(chart.candles.len() - 1);
        let level = level.map(|level| level.min(3));
        if chart.hover == Some(index) && chart.level == level {
            return;
        }
        chart.hover = Some(index);
        chart.level = level;
    }

    /// Keyboard path for the readout: Up and Down walk the candle's four price levels, highest
    /// first.
    pub fn shift_chart_level(&mut self, delta: i8) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        if chart.candles.is_empty() {
            return;
        }
        let level = match chart.level {
            Some(level) => (level as i16 + delta as i16).clamp(0, 3) as u8,
            None => 0,
        };
        chart.level = Some(level);
    }

    /// Record the plot's laid-out width. Called by the plot itself, only when it changes.
    pub fn measure_chart(&mut self, width: f32) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        if (chart.plot_w - width).abs() < 0.5 {
            return;
        }
        chart.plot_w = width;
    }

    pub fn close_chart(&mut self) {
        self.chart = None;
        self.chart_job.cancel();
    }

    pub fn set_chart_interval(&mut self, index: usize) {
        let interval = Interval::from_index(index);
        let Some(chart) = &mut self.chart else {
            return;
        };
        if chart.interval == interval {
            return;
        }
        chart.interval = interval;
        chart.candles.clear();
        chart.hover = None;
        chart.level = None;
        chart.phase = ChartPhase::Loading;
        self.start_chart();
    }

    pub fn reload_chart(&mut self) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        chart.phase = ChartPhase::Loading;
        self.start_chart();
    }

    fn start_chart(&mut self) {
        let Some(chart) = &self.chart else {
            return;
        };
        // Scenes draw seeded candles; they never touch the network.
        if self.is_scene {
            return;
        }
        let key = chart.row.key();
        let interval = chart.interval;
        let row = chart.row.clone();
        let registry = self.registry.clone();
        self.chart_job.request((), move |_| ChartOutcome {
            key,
            interval,
            result: registry.candles(row.exchange, &row.symbol, interval, CHART_BARS),
        });
    }

    /// Land a candle request, but only when the modal is still on the pair and interval that
    /// asked for it. Returns whether anything visible changed.
    fn apply_chart(&mut self, outcome: ChartOutcome) -> bool {
        let Some(chart) = &mut self.chart else {
            return false;
        };
        if chart.row.key() != outcome.key || chart.interval != outcome.interval {
            return false;
        }
        match outcome.result {
            Ok(candles) if !candles.is_empty() => {
                chart.candles = candles;
                chart.hover = None;
                chart.level = None;
                chart.phase = ChartPhase::Ready;
            }
            Ok(_) => chart.phase = ChartPhase::Failed(FetchError::Parse),
            Err(error) => chart.phase = ChartPhase::Failed(error),
        }
        true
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

    /// Add a search hit. The sheet stays open so several pairs can be added in a row; the
    /// row flips to "added" from the watchlist itself.
    pub fn add_hit(&mut self, hit: SearchHit) {
        self.add(hit.watched());
    }

    /// Add a markets row. The new row goes to the top of the watchlist.
    pub fn add(&mut self, row: Watched) {
        let key = row.key();
        if self.watched.iter().any(|watched| watched.key() == key) {
            return;
        }
        self.watched.insert(0, row);
        self.persist();
    }

    pub fn is_watched(&self, key: &str) -> bool {
        self.watched.iter().any(|row| row.key() == key)
    }

    pub fn is_added(&self, hit: &SearchHit) -> bool {
        self.is_watched(&hit.key())
    }

    /// Whether `key` is the row currently being dragged to a new position.
    pub fn is_reordering(&self, key: &str) -> bool {
        self.reorder.as_ref().is_some_and(|drag| drag.key == key)
    }

    /// Start a press-and-hold reorder on the row keyed `key`. Returns whether that row is in
    /// the list.
    pub fn begin_reorder(&mut self, key: &str) -> bool {
        if self.dismiss_swipe() {
            return false;
        }
        let Some(from) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        if self.watched.len() < 2 {
            return false;
        }
        let _ = self.swipe.close();
        self.reorder = Some(Reorder {
            key: key.to_owned(),
            from,
            original: self.watched.clone(),
        });
        true
    }

    /// Move the dragged row to the slot the pointer has travelled to. `dy` is the pointer's
    /// travel since the press that started the gesture.
    pub fn drag_reorder(&mut self, dy: f32) {
        let Some((key, from)) = self.reorder.as_ref().map(|drag| (drag.key.clone(), drag.from))
        else {
            return;
        };
        let len = self.watched.len();
        if len < 2 {
            return;
        }
        let slots = (dy / (self.row_h() + 1.0)).round();
        let target = (from as f32 + slots).clamp(0.0, (len - 1) as f32) as usize;
        let Some(current) = self.watched.iter().position(|row| row.key() == key) else {
            return;
        };
        if current == target {
            return;
        }
        let row = self.watched.remove(current);
        self.watched.insert(target, row);
    }

    /// Finish a reorder, saving the new order only when it actually moved.
    pub fn end_reorder(&mut self) {
        let Some(drag) = self.reorder.take() else {
            return;
        };
        let moved = drag.original.len() != self.watched.len()
            || drag
                .original
                .iter()
                .zip(&self.watched)
                .any(|(before, after)| before.key() != after.key());
        if moved {
            self.persist();
        }
    }

    /// Drop a cancelled reorder and put the list back the way it was.
    pub fn cancel_reorder(&mut self) {
        if let Some(drag) = self.reorder.take() {
            self.watched = drag.original;
        }
    }

    /// Move one row one slot up or down. The keyboard and assistive-technology path for a
    /// pointer reorder.
    pub fn move_row(&mut self, key: &str, delta: isize) -> bool {
        let Some(index) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        let len = self.watched.len();
        let target = (index as isize + delta).clamp(0, len as isize - 1) as usize;
        if target == index {
            return false;
        }
        let row = self.watched.remove(index);
        self.watched.insert(target, row);
        self.persist();
        true
    }

    /// Close the open swipe tray because a press landed outside its action. Returns whether a
    /// tray was open, so the caller can stop the press from also reaching the control under it.
    pub fn dismiss_swipe(&mut self) -> bool {
        if self.swipe.open_row().is_none() {
            return false;
        }
        let _ = self.swipe.close();
        true
    }

    pub fn remove(&mut self, key: &str) {
        if self.swipe.open_row().is_some_and(|(id, _)| id == key) {
            let _ = self.swipe.close();
        }
        self.reorder = None;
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
        self.reorder = None;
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

    pub fn feed_error(&self) -> Option<String> {
        feed_error(&self.feed)
    }

    pub fn markets_feed_error(&self) -> Option<String> {
        feed_error(&self.markets.feed)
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
        self.markets = Markets::default();
        self.chart = None;
        self.search_open = false;
        self.query = TextEdit::new("");
        self.last_query.clear();
        self.hits.clear();
        self.search_errors.clear();
        self.clear_confirm = false;
        self.swipe = SwipeState::new();
        self.reorder = None;
        self.mobile = cfg!(any(target_os = "android", target_os = "ios"));
        self.next_refresh = 0.0;
    }

    pub fn seed_market(&mut self, row: Watched, last: &str, change: f64, at: i64) {
        self.markets.quotes.insert(
            row.key(),
            Quote {
                last: last.into(),
                change_pct: Some(change),
                high: None,
                low: None,
                at_ms: at,
            },
        );
        self.markets.rows.push(row);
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
    }

    /// A scene's chart, already loaded: no request, no clock.
    pub fn seed_chart(&mut self, row: Watched, interval: Interval, candles: Vec<Candle>) {
        self.chart = Some(ChartState {
            row,
            interval,
            phase: ChartPhase::Ready,
            candles,
            hover: None,
            level: None,
            plot_w: 0.0,
        });
    }
}

/// The one-line footer error: both exchanges down makes it a network error; one makes it that
/// exchange's error.
fn feed_error(feed: &FeedState) -> Option<String> {
    let FeedState::Partial(errors) = feed else {
        return None;
    };
    if errors.len() >= ExchangeId::ALL.len() {
        return Some(crate::t!("feed.network_error").to_string());
    }
    errors.first().map(|(exchange, error)| {
        let name = exchange.name();
        let text = error.text();
        crate::tf!("feed.exchange_error", &[("exchange", &name), ("reason", &text)])
    })
}

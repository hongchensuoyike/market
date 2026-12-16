//! One state machine for the three tabs and the refresh loop.
//!
//! The domain actions live in submodules: `chart` (K-line modal), `search` (query and
//! hits), `watchlist` (rows and reorder), `r2` (sync with the remote list) and `settings`
//! (preferences and geometry). This file owns the state, the lifecycle and the tick.

mod chart;
mod r2;
mod search;
mod settings;
mod watchlist;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Latest, TextEdit, Tx};
use rune_kit::sortable::SortableState;

use crate::coins::CoinIcons;
use crate::exchanges::{self, FeedOutcome, Registry, SearchOutcome};
use crate::i18n;
use crate::model::{
    Candle, ExchangeId, FetchError, Interval, Quote, SearchHit, Watched, align_benchmark,
};
use crate::prefs::{self, Appearance, Prefs, UpDown, REFRESH_CHOICES};
use crate::sync::{self, R2Config, R2Error, SyncOp, SyncOutcome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Watchlist,
    Search,
    Settings,
}

/// How many candles one K-line request asks for. Sixty bars is two months daily, about a
/// year weekly and five years monthly, which fills the modal's plot without scrolling. The
/// yearly series asks the registry for months instead and folds them in `year_candles`.
pub const CHART_BARS: usize = 60;

/// Which chart the K-line modal shows: the pair alone, or its candles stacked against
/// BTC/USDT from the same exchange.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChartView {
    #[default]
    Single,
    Compare,
}

/// The K-line modal: one pair at one interval, showing the candle's fields and two volumes,
/// or in Compare only the pair and BTC as two aligned candle-and-volume panels.
#[derive(Clone, Debug)]
pub struct ChartState {
    pub row: Watched,
    pub interval: Interval,
    pub view: ChartView,
    pub phase: ChartPhase,
    /// Oldest first, as the chart draws them.
    pub candles: Vec<Candle>,
    /// The BTC benchmark in Compare, aligned one slot per candle by open time (empty in
    /// Single). A missing BTC bar is `None`.
    pub benchmark: Vec<Option<Candle>>,
    /// The candle the pointer is reading, if any; the newest when `None`.
    pub hover: Option<usize>,
    /// The plot's laid-out width in points, reported after layout. The date label uses it to
    /// centre itself on the pointed candle's vertical line.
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

/// The series a ready chart draws: the pair's candles and, in Compare, BTC's raw series.
#[derive(Clone, Debug)]
pub struct ChartData {
    pub candles: Vec<Candle>,
    pub benchmark: Option<Vec<Candle>>,
}

/// A finished candle request, tagged with what asked for it so a late answer for an older
/// pair, interval or view is dropped instead of shown.
#[derive(Clone, Debug)]
pub struct ChartOutcome {
    pub key: String,
    pub interval: Interval,
    pub view: ChartView,
    pub result: Result<ChartData, FetchError>,
}

/// The watchlist's top-bar edit mode. At most one at a time; `None` is the plain list.
/// Reorder makes every row drag freely under the finger without a hold, delete puts a delete
/// button where the quote is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListMode {
    #[default]
    None,
    Reorder,
    Delete,
}

/// Cloudflare R2: the credentials card, and whether a job is running. The error is held
/// separately because a form that failed to validate has no credentials at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SyncPhase {
    /// No credentials saved: the settings page shows the form.
    #[default]
    Off,
    /// Saved and idle; the next check is at `sync_next`.
    Idle,
    Busy(SyncOp),
}

/// The three fields of the connect form. They are edits, not saved text: only a successful
/// round trip moves them into `r2`. The bucket is not one of them — `sync::BUCKET` names it.
#[derive(Default)]
pub struct R2Form {
    pub account: TextEdit,
    pub access_key: TextEdit,
    pub secret: TextEdit,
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

pub struct State {
    pub screen: Screen,
    pub prefs: Prefs,
    pub watched: Vec<Watched>,
    pub quotes: BTreeMap<String, Quote>,
    pub feed: FeedState,
    pub next_refresh: f64,
    /// The K-line modal, open over either list page. `None` when it is closed.
    pub chart: Option<ChartState>,

    pub query: TextEdit,
    pub search_phase: SearchPhase,
    pub hits: Vec<SearchHit>,
    pub search_errors: Vec<(ExchangeId, FetchError)>,

    pub clear_confirm: bool,
    /// The watchlist's edit mode: the plain list, free drag reordering, or batch delete.
    pub mode: ListMode,
    /// The drag mode's reorder machine: the lifted row, the landing gap and the edge
    /// auto-scroll all live here, and the list commits on release.
    pub sortable: SortableState,
    /// Bumped when the order changes, so the virtual body re-reads its row ids.
    pub sortable_version: u64,
    /// The bundled coin logos, decoded off-thread on first sight.
    pub coin_icons: CoinIcons,

    /// The saved R2 credentials; `None` while the form is still to be filled in.
    pub r2: Option<R2Config>,
    pub sync_phase: SyncPhase,
    /// The last sync attempt's failure, shown under the form or in the card.
    pub sync_error: Option<R2Error>,
    /// What the connect form holds. Only a successful check copies it into `r2`.
    pub sync_form: R2Form,
    /// A local change the next upload carries.
    pub sync_dirty: bool,
    /// When the next check against R2 is due, on the app's clock.
    pub sync_next: f64,

    pub is_scene: bool,
    /// True when the app is the device (no desktop titlebar band). Drives the phone-only
    /// layout controls and the extra top inset.
    pub mobile: bool,

    registry: Arc<Registry>,
    search_job: Latest<SearchOutcome>,
    feed_job: Latest<FeedOutcome>,
    chart_job: Latest<ChartOutcome>,
    sync_job: Latest<SyncOutcome>,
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
        let r2 = sync::load();
        // A list that never reached R2 is uploaded before the first read of this run.
        let sync_dirty = r2.as_ref().is_some_and(|config| config.dirty);
        Self {
            screen: Screen::Watchlist,
            watched: prefs.watched.clone(),
            prefs,
            quotes,
            feed: FeedState::Idle,
            next_refresh: 0.0,
            chart: None,
            query: TextEdit::new(""),
            search_phase: SearchPhase::Idle,
            hits: Vec::new(),
            search_errors: Vec::new(),
            clear_confirm: false,
            mode: ListMode::None,
            sortable: SortableState::default(),
            sortable_version: 0,
            coin_icons: CoinIcons::default(),
            sync_phase: if r2.is_some() {
                SyncPhase::Idle
            } else {
                SyncPhase::Off
            },
            r2,
            sync_error: None,
            sync_form: R2Form::default(),
            sync_dirty,
            sync_next: 0.0,
            is_scene: false,
            mobile: cfg!(any(target_os = "android", target_os = "ios")),
            registry: exchanges::shared(),
            search_job: Latest::default().debounce(Duration::from_millis(250)),
            feed_job: Latest::default(),
            chart_job: Latest::default(),
            sync_job: Latest::default().debounce(Duration::from_millis(400)),
        }
    }
}

impl State {
    pub fn set_wakers(&mut self, waker: rune::Waker) {
        self.coin_icons.set_waker(waker.clone());
        self.search_job.set_waker(waker.clone());
        self.feed_job.set_waker(waker.clone());
        self.chart_job.set_waker(waker.clone());
        self.sync_job.set_waker(waker);
    }

    pub fn begin(&mut self, tx: &mut Tx) {
        if self.is_scene {
            return;
        }
        let registry = self.registry.clone();
        let _ = rune::task::spawn("market-metadata", move || registry.prefetch());
        self.next_refresh = 0.0;
        // A saved token is checked at once: the bucket and the object exist after this run.
        self.sync_next = 0.0;
        tx.request_poll();
    }

    pub fn close(&mut self) {
        self.search_job.cancel();
        self.feed_job.cancel();
        self.chart_job.cancel();
        self.sync_job.cancel();
        if !self.is_scene {
            self.persist_now();
            let _ = prefs::save_quotes(&self.quotes);
        }
    }

    pub fn tick(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;

        if let Some(outcome) = self.search_job.take() {
            self.apply_search(outcome);
            changed = true;
        }
        if let Some(outcome) = self.feed_job.take() {
            self.apply_feed(outcome, clock, tx);
            changed = true;
        }
        if let Some(outcome) = self.chart_job.take() {
            changed |= self.apply_chart(outcome);
        }
        if let Some(outcome) = self.sync_job.take() {
            changed |= self.apply_sync(outcome, clock, tx);
        }

        self.load_coin_icons(tx.scale());
        if self.is_scene {
            // A scene is a fixture: its art is part of the expected pixels.
            self.coin_icons.settle();
        }

        // Only the watchlist has a feed, and a chart over it hides the list, so the modal
        // stops the refresh loop the way an invisible tab does.
        let active = !self.is_scene
            && self.screen == Screen::Watchlist
            && self.chart.is_none()
            && !self.watched.is_empty();
        if active && !matches!(self.feed, FeedState::Loading) {
            if clock >= self.next_refresh {
                self.start_feed(clock, tx);
                changed = true;
            } else {
                tx.wake_at(self.next_refresh);
            }
        }

        self.schedule_sync(clock, tx);
        changed
    }

    /// Ask the image worker for the logos of the visible rows. Nothing is returned: the
    /// worker's wake redraws the rows once a decode lands, and until then they show a monogram.
    fn load_coin_icons(&mut self, scale: f32) {
        match self.screen {
            Screen::Watchlist => {
                self.coin_icons
                    .ensure(self.watched.iter().map(|row| row.badge()), scale);
            }
            Screen::Search => {
                self.coin_icons
                    .ensure(self.hits.iter().map(|hit| hit.badge()), scale);
            }
            Screen::Settings => {}
        }
    }

    fn start_feed(&mut self, clock: f64, tx: &mut Tx) {
        let rows = self.watched.clone();
        let registry = self.registry.clone();
        self.feed = FeedState::Loading;
        self.feed_job.request(rows, move |rows| registry.feed(&rows));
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
            // A failing source may be throttling us: back off at least 30 seconds so the
            // retry loop does not keep the door shut. The footer's Retry still acts at once.
            self.next_refresh = clock + (interval * 2.0).clamp(30.0, 60.0);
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
            // A press on the tab of the page already on screen is that page's own gesture:
            // the watchlist returns to its first row and asks for fresh quotes, and settings
            // returns to its first card.
            match screen {
                Screen::Watchlist => self.watchlist_top(tx),
                // Search has no slot of its own in the bar; settings returns to its first card.
                Screen::Search => {}
                Screen::Settings => Self::settings_top(tx),
            }
            return;
        }
        self.screen = screen;
        // The edit mode belongs to the watchlist page alone, and so does its reorder machine.
        if screen != Screen::Watchlist {
            self.mode = ListMode::None;
            self.sortable = SortableState::default();
        }
        // The search page exists to be typed into: entering it puts the caret in the field
        // (and raises the keyboard on a phone). The feed pages have nothing to focus.
        match screen {
            Screen::Search => tx.focus("search/input", false),
            Screen::Watchlist => {
                // Coming back to the watchlist asks for a fresh set of quotes right away.
                self.next_refresh = 0.0;
                tx.request_poll();
            }
            Screen::Settings => {}
        }
    }

    /// Flip one of the watchlist's edit modes: the same button pressed again returns to the
    /// plain list, the other button replaces the mode.
    pub fn set_list_mode(&mut self, mode: ListMode) {
        // A held drag ends with its mode.
        self.sortable = SortableState::default();
        self.mode = if self.mode == mode { ListMode::None } else { mode };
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

    pub fn feed_error(&self) -> Option<String> {
        feed_error(&self.feed, ExchangeId::ALL.len())
    }

    pub fn scene_state(&mut self) {
        self.is_scene = true;
        self.screen = Screen::Watchlist;
        self.prefs = Prefs::default();
        self.watched.clear();
        self.quotes.clear();
        self.feed = FeedState::Idle;
        self.chart = None;
        self.query = TextEdit::new("");
        self.hits.clear();
        self.search_errors.clear();
        self.clear_confirm = false;
        self.mode = ListMode::None;
        self.sortable = SortableState::default();
        self.sortable_version = 0;
        self.mobile = cfg!(any(target_os = "android", target_os = "ios"));
        self.next_refresh = 0.0;
        // A scene is a fixture: whatever this machine has saved is not part of its pixels.
        self.r2 = None;
        self.sync_phase = SyncPhase::Off;
        self.sync_error = None;
        self.sync_dirty = false;
        self.sync_form = R2Form::default();
        self.sync_next = 0.0;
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
            view: ChartView::Single,
            phase: ChartPhase::Ready,
            candles,
            benchmark: Vec::new(),
            hover: None,
            plot_w: 0.0,
        });
    }

    /// A scene's compare chart, already loaded: the pair's candles plus BTC's raw series,
    /// aligned by open time exactly as a landed compare request is.
    pub fn seed_compare_chart(
        &mut self,
        row: Watched,
        interval: Interval,
        candles: Vec<Candle>,
        benchmark: Vec<Candle>,
    ) {
        let aligned = align_benchmark(&candles, &benchmark);
        self.chart = Some(ChartState {
            row,
            interval,
            view: ChartView::Compare,
            phase: ChartPhase::Ready,
            candles,
            benchmark: aligned,
            hover: None,
            plot_w: 0.0,
        });
    }
}

/// The one-line footer error: every source that was asked failing makes it a network error;
/// one of them makes it that source's error.
fn feed_error(feed: &FeedState, asked: usize) -> Option<String> {
    let FeedState::Partial(errors) = feed else {
        return None;
    };
    if errors.len() >= asked.max(1) {
        return Some(crate::t!("feed.network_error").to_string());
    }
    errors.first().map(|(exchange, error)| {
        let name = exchange.name();
        let text = error.text();
        crate::tf!("feed.exchange_error", &[("exchange", &name), ("reason", &text)])
    })
}

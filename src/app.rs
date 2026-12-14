//! One state machine for the three tabs and the refresh loop.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rune::{Latest, TextEdit, Tx};
use rune_kit::sortable::SortableState;

use crate::coins::CoinIcons;
use crate::exchanges::{self, FeedOutcome, Registry, SearchOutcome};
use crate::i18n;
use crate::model::{Candle, ExchangeId, FetchError, Interval, Quote, SearchHit, Watched};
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

/// A finished candle request, tagged with what asked for it so a late answer for an older
/// pair or interval is dropped instead of shown.
#[derive(Clone, Debug)]
pub struct ChartOutcome {
    pub key: String,
    pub interval: Interval,
    pub result: Result<Vec<Candle>, FetchError>,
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

    /// Connect the form: check the three fields, then let R2 answer. The token is only kept when
    /// the round trip succeeds and the platform's store takes it, so a wrong key never replaces a
    /// working one and a token this device cannot keep is never shown as saved.
    pub fn connect_r2(&mut self) {
        if matches!(self.sync_phase, SyncPhase::Busy(_)) {
            return;
        }
        let config = R2Config {
            account: self.sync_form.account.text.clone(),
            access_key: self.sync_form.access_key.text.clone(),
            secret: self.sync_form.secret.text.clone(),
            rev: String::new(),
            dirty: false,
        }
        .tidy();
        if !config.is_complete() {
            self.sync_error = Some(R2Error::Fields);
            return;
        }
        self.sync_error = None;
        if self.is_scene {
            return;
        }
        self.start_sync(SyncOp::Connect, config);
    }

    /// Drop the credentials and show the form again. The object stays on R2: other devices
    /// still read it, and refilling the form adopts it back.
    pub fn forget_r2(&mut self) {
        self.sync_job.cancel();
        self.r2 = None;
        self.sync_phase = SyncPhase::Off;
        self.sync_error = None;
        self.sync_dirty = false;
        self.sync_form = R2Form::default();
        if self.is_scene {
            return;
        }
        // The delete takes the newest slot: a save still queued from a change cannot bring the
        // file back after this. The store is a blocking call, so it runs off the UI thread.
        let seq = sync::claim_save();
        let _ = rune::task::spawn("market-r2-forget", move || {
            let _ = sync::forget(seq);
        });
    }

    /// Queue one R2 job. A newer job supersedes the one running, and an upload that has been
    /// superseded does not write, so an old body never lands after a newer one.
    fn start_sync(&mut self, op: SyncOp, config: R2Config) {
        let rows = self.watched.clone();
        let seq = match op {
            SyncOp::Push => sync::claim_push(),
            SyncOp::Connect | SyncOp::Read => 0,
        };
        self.sync_phase = SyncPhase::Busy(op);
        self.sync_job.request(op, move |op| sync::run(op, config, rows, seq));
    }

    /// The periodic check, on the app's clock: a read normally, an upload while one failed.
    fn schedule_sync(&mut self, clock: f64, tx: &mut Tx) {
        if self.is_scene || self.r2.is_none() || matches!(self.sync_phase, SyncPhase::Busy(_)) {
            return;
        }
        if clock < self.sync_next {
            tx.wake_at(self.sync_next);
            return;
        }
        let Some(config) = self.r2.clone() else {
            return;
        };
        let op = if self.sync_dirty {
            SyncOp::Push
        } else {
            SyncOp::Read
        };
        self.start_sync(op, config);
    }

    /// Land an R2 answer: on a success the credentials are saved and the remote revision wins;
    /// on a failure the card keeps its place and the next tick tries again.
    fn apply_sync(&mut self, outcome: SyncOutcome, clock: f64, tx: &mut Tx) -> bool {
        let configured = self.r2.is_some();
        self.sync_phase = if configured {
            SyncPhase::Idle
        } else {
            SyncPhase::Off
        };
        self.sync_next = clock + sync::PERIOD;
        match outcome.result {
            // Superseded by a newer upload: nothing was written, so nothing changes here.
            Ok(None) => false,
            Ok(Some(remote)) => {
                let mut config = outcome.config;
                // An upload is this device's own list; a read — the periodic one, or the one a
                // connect starts — that found another revision is the other device's, and it
                // replaces the local one.
                if matches!(outcome.op, SyncOp::Read | SyncOp::Connect)
                    && self.r2.as_ref().map(|saved| saved.rev.as_str())
                        != Some(remote.rev.as_str())
                {
                    self.adopt_remote(remote.rows);
                }
                config.rev = remote.rev;
                config.dirty = false;
                self.sync_error = None;
                self.sync_dirty = false;
                self.r2 = Some(config);
                // A connect began with nothing saved, so it set the phase to Off; something is
                // saved now, and the card is idle until the next check.
                self.sync_phase = SyncPhase::Idle;
                // The token is in the platform's store now; the form must not keep a second copy
                // of the secret.
                self.sync_form = R2Form::default();
                self.save_r2();
                tx.instant();
                true
            }
            Err(error) => {
                self.sync_error = Some(error);
                true
            }
        }
    }

    /// Replace the local list with the one R2 holds. The revision already matched the object
    /// when this runs, so no upload follows: this device has nothing to say yet.
    pub fn adopt_remote(&mut self, mut rows: Vec<Watched>) {
        prefs::sanitize_watched(&mut rows);
        if rows == self.watched {
            return;
        }
        self.watched = rows;
        self.prefs.watched = self.watched.clone();
        self.quotes
            .retain(|key, _| self.watched.iter().any(|row| row.key() == *key));
        // An edit mode or a lifted row belongs to the list that is gone.
        self.mode = ListMode::None;
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.next_refresh = 0.0;
        self.persist();
    }

    /// A local list change is uploaded at once when a token is saved. Without one it only
    /// waits in the prefs file: there is nowhere to send it.
    fn watchlist_changed(&mut self) {
        let Some(mut config) = self.r2.clone() else {
            return;
        };
        // The flag goes to disk with the token: an upload that fails, or an app that closes
        // mid-change, is retried before the next run's first read.
        self.sync_dirty = true;
        config.dirty = true;
        self.r2 = Some(config.clone());
        self.save_r2();
        if self.is_scene {
            return;
        }
        self.start_sync(SyncOp::Push, config);
    }

    /// Write `r2.json` off the UI thread. A burst of changes queues several small writes;
    /// only the newest one may land.
    fn save_r2(&mut self) {
        if self.is_scene {
            return;
        }
        let Some(config) = self.r2.clone() else {
            return;
        };
        let seq = sync::claim_save();
        let _ = rune::task::spawn("market-r2", move || {
            let _ = sync::save(&config, seq);
        });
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

    /// Open the K-line modal on a row and ask for the daily series.
    pub fn open_chart(&mut self, row: Watched) {
        // An edit mode owns the row: a press is a drag or a delete, never the K-line modal.
        if self.mode != ListMode::None {
            return;
        }
        self.chart = Some(ChartState {
            row,
            interval: Interval::Day,
            phase: ChartPhase::Loading,
            candles: Vec::new(),
            hover: None,
            plot_w: 0.0,
        });
        self.start_chart();
    }

    /// Point the header's fields and the date at one candle while the pointer is over the
    /// plot, or back at the newest one when it leaves.
    pub fn hover_chart(&mut self, index: Option<usize>) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        let index = index.filter(|i| *i < chart.candles.len());
        if chart.hover == index {
            return;
        }
        chart.hover = index;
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
                chart.phase = ChartPhase::Ready;
            }
            Ok(_) => chart.phase = ChartPhase::Failed(FetchError::Parse),
            Err(error) => chart.phase = ChartPhase::Failed(error),
        }
        true
    }

    /// Seed a scene's query; the scene sets its own phase and hits, so no search starts.
    pub fn set_scene_query(&mut self, text: &str) {
        self.query = TextEdit::new(text);
    }

    pub fn query_changed(&mut self) {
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
        let registry = self.registry.clone();
        self.search_job
            .request(query, move |query| registry.search(&query));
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

    /// Add a row. The new row goes to the top of the watchlist.
    pub fn add(&mut self, row: Watched) {
        let key = row.key();
        if self.watched.iter().any(|watched| watched.key() == key) {
            return;
        }
        self.watched.insert(0, row);
        self.persist();
        self.watchlist_changed();
    }

    pub fn is_watched(&self, key: &str) -> bool {
        self.watched.iter().any(|row| row.key() == key)
    }

    pub fn is_added(&self, hit: &SearchHit) -> bool {
        self.is_watched(&hit.key())
    }

    /// Move the row at `from` into slot `to` (the destination index after the row has been
    /// taken out), saving the new order. This is the one path the pointer drag, the keyboard
    /// reorder and the Ctrl+arrow path all use.
    pub fn move_watched(&mut self, from: usize, to: usize) -> bool {
        let len = self.watched.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let row = self.watched.remove(from);
        self.watched.insert(to, row);
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.persist();
        self.watchlist_changed();
        true
    }

    /// Move one row one slot up or down. The keyboard and assistive-technology path for the
    /// plain list.
    pub fn move_row(&mut self, key: &str, delta: isize) -> bool {
        let Some(index) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        let len = self.watched.len();
        let target = (index as isize + delta).clamp(0, len as isize - 1) as usize;
        self.move_watched(index, target)
    }

    pub fn remove(&mut self, key: &str) {
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.watched.retain(|row| row.key() != key);
        self.quotes.remove(key);
        if self.watched.is_empty() {
            self.feed = FeedState::Idle;
            // Nothing left to edit: a mode with no rows would offer dead buttons.
            self.mode = ListMode::None;
        }
        self.next_refresh = 0.0;
        self.persist();
        self.watchlist_changed();
    }

    pub fn clear_watchlist(&mut self) {
        self.mode = ListMode::None;
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.watched.clear();
        self.quotes.clear();
        self.feed = FeedState::Idle;
        self.clear_confirm = false;
        self.next_refresh = 0.0;
        self.persist();
        self.watchlist_changed();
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

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.prefs.appearance.dark(system_dark)
    }

    pub fn feed_error(&self) -> Option<String> {
        feed_error(&self.feed, ExchangeId::ALL.len())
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
            phase: ChartPhase::Ready,
            candles,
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

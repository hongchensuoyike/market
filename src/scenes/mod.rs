//! Offline fixtures for headless screenshots. No network, no real preferences, fixed time.

use crate::app::{FeedState, SearchPhase, State};
use crate::i18n;
use crate::model::{ExchangeId, FetchError, SearchHit, Watched};

const NOW: i64 = 1_800_000_000_000;

pub type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    ("watchlist", watchlist),
    ("watchlist-empty", empty),
    ("watchlist-error", error),
    ("watchlist-swipe", watchlist_swipe),
    ("watchlist-zh", watchlist_zh),
    ("search", search),
    ("search-empty", search_empty),
    ("search-loading", search_loading),
    ("settings", settings),
    ("settings-phone", settings_phone),
    ("settings-zh", settings_zh),
    ("clear-dialog", clear_dialog),
];

fn watchlist(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
}

fn watchlist_swipe(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    let key = s.watched[0].key();
    let _ = s.swipe.step(rune_kit::SwipeEvent::Open {
        id: key,
        side: rune_kit::SwipeSide::Trailing,
        width: s.swipe.config().action_width,
    });
}

fn watchlist_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    fill(s);
}

fn fill(s: &mut State) {
    s.seed_quote(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"), "49856.41000000", 4.44, NOW);
    s.seed_quote(Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"), "1490.86000000", 3.59, NOW);
    s.seed_quote(Watched::new(ExchangeId::Okx, "SOL-USDT", "SOL", "USDT"), "128.43000000", -1.27, NOW);
    s.seed_quote(Watched::new(ExchangeId::Okx, "DOGE-USDT", "DOGE", "USDT"), "0.08742000", 0.84, NOW);
    s.feed = FeedState::Ready;
    s.last_refresh_at = Some(NOW);
}

fn empty(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
}

fn error(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.feed = FeedState::Partial(vec![
        (ExchangeId::Binance, FetchError::Timeout),
        (ExchangeId::Okx, FetchError::Network),
    ]);
}

fn search(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.open_search();
    s.set_scene_query("BTC");
    s.search_phase = SearchPhase::Ready;
    s.hits = vec![
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDT".into(), base: "BTC".into(), quote: "USDT".into() },
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDC".into(), base: "BTC".into(), quote: "USDC".into() },
        SearchHit { exchange: ExchangeId::Okx, symbol: "BTC-USDT".into(), base: "BTC".into(), quote: "USDT".into() },
    ];
}

fn search_empty(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.open_search();
    s.set_scene_query("ZZZZ");
    s.search_phase = SearchPhase::Ready;
}

fn search_loading(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.open_search();
    s.set_scene_query("BTC");
    s.search_phase = SearchPhase::Loading;
}

fn settings(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Settings;
}

fn settings_phone(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.mobile = true;
    s.screen = crate::app::Screen::Settings;
}

fn settings_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    s.screen = crate::app::Screen::Settings;
}

fn clear_dialog(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.screen = crate::app::Screen::Settings;
    s.clear_confirm = true;
}
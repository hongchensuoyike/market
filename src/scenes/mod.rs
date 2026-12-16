//! Offline fixtures for headless screenshots. No network, no real preferences, fixed time.

use crate::app::{ChartPhase, FeedState, ListMode, SearchPhase, State};
use crate::i18n;
use crate::model::{Candle, ExchangeId, FetchError, Interval, SearchHit, Watched};

const NOW: i64 = 1_800_000_000_000;
/// 2026-01-01T00:00:00Z: the day the offline candle series opens, so a date row is
/// deterministic and never reads the clock.
const CHART_START_MS: i64 = 1_767_225_600_000;

pub type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    ("watchlist", watchlist),
    ("watchlist-empty", empty),
    ("watchlist-error", error),
    ("watchlist-reorder", watchlist_reorder),
    ("watchlist-drag", watchlist_drag),
    ("watchlist-delete", watchlist_delete),
    ("watchlist-zh", watchlist_zh),
    ("watchlist-delete-zh", watchlist_delete_zh),
    ("watchlist-stocks", watchlist_stocks),
    ("watchlist-indices", watchlist_indices),
    ("chart", chart),
    ("chart-hover", chart_hover),
    ("chart-year", chart_year),
    ("chart-zh", chart_zh),
    ("chart-eth", chart_eth),
    ("chart-compare", chart_compare),
    ("chart-compare-zh", chart_compare_zh),
    ("chart-stocks", chart_stocks),
    ("chart-loading", chart_loading),
    ("chart-failed", chart_failed),
    ("search", search),
    ("search-idle", search_idle),
    ("search-empty", search_empty),
    ("search-stocks", search_stocks),
    ("search-loading", search_loading),
    ("settings", settings),
    ("settings-phone", settings_phone),
    ("settings-zh", settings_zh),
    ("settings-sync", settings_sync),
    ("clear-dialog", clear_dialog),
];

fn watchlist(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
}

fn watchlist_reorder(s: &mut State) {
    use rune_kit::sortable::{
        SortableEvent, SortableGroupLayout, SortableItemLayout, SortableLayout,
    };

    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    // A floating copy and its insertion line exist only in the drag mode.
    s.set_list_mode(ListMode::Reorder);

    // The scene has no input, so hand the reorder machine the rows as the 390 pt page lays
    // them out (32 pt band + 42 pt control bar) and lift the second row one slot down.
    let row_h = s.row_h() + 1.0;
    let top = 74.0;
    let items: Vec<SortableItemLayout> = s
        .watched
        .iter()
        .enumerate()
        .map(|(i, row)| SortableItemLayout {
            id: row.key(),
            label: row.title(),
            rect: [12.0, top + i as f32 * row_h, 366.0, row_h],
        })
        .collect();
    let layout = SortableLayout {
        groups: vec![SortableGroupLayout {
            id: None,
            label: String::new(),
            header_rect: None,
            body_rect: Some([12.0, top, 366.0, 4.0 * row_h]),
            collapsed: false,
            items,
        }],
        viewport_rect: Some([0.0, top, 390.0, 705.0]),
        scroll_offset: 0.0,
        max_scroll: 0.0,
    };
    let key = s.watched[1].key();
    let label = s.watched[1].title();
    let grab_y = row_h * 0.5;
    let _ = s.sortable.step(
        SortableEvent::PointerDown {
            item_id: key,
            item_label: label,
            group: None,
            index: 1,
            point: [195.0, top + row_h + grab_y],
            grab_offset: [183.0, grab_y],
        },
        &layout,
    );
    let _ = s.sortable.step(
        SortableEvent::PointerMove {
            // Past the next row's midpoint, so the landing slot has opened below it.
            point: [195.0, top + 2.0 * row_h + grab_y + 6.0],
            dt_secs: 0.0,
            repeat: false,
        },
        &layout,
    );
}

fn watchlist_drag(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.set_list_mode(ListMode::Reorder);
}

fn watchlist_delete(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.set_list_mode(ListMode::Delete);
}

fn watchlist_delete_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    fill(s);
    s.set_list_mode(ListMode::Delete);
}

fn watchlist_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    fill(s);
}

/// The two share sources, in one list with the pairs: a US ticker, a Chinese code, and the
/// same rows' own names under them.
fn fill_stocks(s: &mut State) {
    s.seed_quote(
        Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
        "352.270",
        0.84,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行"),
        "10.27",
        -0.48,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::UsStock, "usNVDA.OQ", "NVDA", "英伟达"),
        "132.820",
        2.31,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::CnStock, "sz300750", "300750", "宁德时代"),
        "202.12",
        1.17,
        NOW,
    );
}

fn watchlist_stocks(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    fill_stocks(s);
}

/// The third listed source on its own: an index row leads with its name and keeps its code
/// underneath, which is the opposite of a share's row.
fn fill_indices(s: &mut State) {
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "1.000001", "000001", "上证指数"),
        "3652.71",
        0.49,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "sz399001", "399001", "深证成指"),
        "11542.63",
        0.71,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "usNDX", "NDX", "纳斯达克"),
        "20842.15",
        0.36,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "usDJI", "DJI", "道琼斯"),
        "44632.44",
        -0.12,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行"),
        "10.27",
        -0.48,
        NOW,
    );
}

fn watchlist_indices(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill_indices(s);
}

fn fill(s: &mut State) {
    s.seed_quote(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"), "49856.41000000", 4.44, NOW);
    s.seed_quote(Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"), "1490.86000000", 3.59, NOW);
    s.seed_quote(Watched::new(ExchangeId::Okx, "SOL-USDT", "SOL", "USDT"), "128.43000000", -1.27, NOW);
    s.seed_quote(Watched::new(ExchangeId::Okx, "DOGE-USDT", "DOGE", "USDT"), "0.08742000", 0.84, NOW);
    s.feed = FeedState::Ready;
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

/// Sixty deterministic candles around `base`, oldest first: an offline series that still
/// exercises both colours and a full price range.
fn chart_candles(base: f32) -> Vec<Candle> {
    chart_candles_at(base, 0.0)
}

/// The same deterministic series with its daily direction phase shifted, so a compare scene
/// has bars where one side rises while the other falls.
fn chart_candles_at(base: f32, phase: f32) -> Vec<Candle> {
    (0..60)
        .map(|i| {
            let t = i as f32;
            let open = base * (1.0 + (t * 0.23).sin() * 0.035) + t * 0.9;
            let close = open * (1.0 + (t * 0.41 + 1.1 + phase).sin() * 0.012);
            let high = open.max(close) * 1.006;
            let low = open.min(close) * 0.994;
            let volume = 1_500.0 + (t * 0.37).sin().abs() * 900.0;
            Candle {
                time_ms: CHART_START_MS + i as i64 * 86_400_000,
                open: format!("{open:.2}"),
                high: format!("{high:.2}"),
                low: format!("{low:.2}"),
                close: format!("{close:.2}"),
                volume: format!("{volume:.4}"),
                quote_volume: format!("{:.4}", volume * 60_000.0),
            }
        })
        .collect()
}

/// Ten yearly candles, 2017–2026: the year tab's short series, still deterministic.
fn chart_years(base: f32) -> Vec<Candle> {
    const STARTS: [i64; 10] = [
        1_483_228_800_000, // 2017-01-01
        1_514_764_800_000, // 2018
        1_546_300_800_000, // 2019
        1_577_836_800_000, // 2020
        1_609_459_200_000, // 2021
        1_640_995_200_000, // 2022
        1_672_531_200_000, // 2023
        1_704_067_200_000, // 2024
        1_735_689_600_000, // 2025
        1_767_225_600_000, // 2026
    ];
    STARTS
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let t = i as f32;
            let open = base * (1.0 + (t * 0.31).sin() * 0.22);
            let close = open * (1.0 + (t * 0.53 + 0.7).sin() * 0.16);
            let high = open.max(close) * 1.09;
            let low = open.min(close) * 0.9;
            let volume = 380_000.0 + (t * 0.7).sin().abs() * 240_000.0;
            Candle {
                time_ms: start,
                open: format!("{open:.2}"),
                high: format!("{high:.2}"),
                low: format!("{low:.2}"),
                close: format!("{close:.2}"),
                volume: format!("{volume:.4}"),
                quote_volume: format!("{:.4}", volume * 60_000.0),
            }
        })
        .collect()
}

fn btc() -> Watched {
    Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT")
}

fn chart(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Day, chart_candles(49_856.41));
}

fn chart_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Week, chart_candles(49_856.41));
}

/// A non-BTC pair alone, so the header shows the compare switch beside the title.
fn chart_eth(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(
        Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"),
        Interval::Day,
        chart_candles(1490.86),
    );
}

/// ETH against BTC on the same exchange, both on the same day timeline, with one candle
/// pointed so both locator lines and the shared date show.
fn chart_compare(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    let eth = Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT");
    s.seed_compare_chart(
        eth,
        Interval::Day,
        chart_candles(1490.86),
        chart_candles_at(49_856.41, 2.0),
    );
    if let Some(chart) = &mut s.chart {
        chart.hover = Some(38);
    }
}

fn chart_compare_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    fill(s);
    let eth = Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT");
    s.seed_compare_chart(
        eth,
        Interval::Week,
        chart_candles(1490.86),
        chart_candles_at(49_856.41, 2.0),
    );
}

fn chart_stocks(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    fill_stocks(s);
    s.seed_chart(
        Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
        Interval::Day,
        chart_candles(352.27),
    );
}

fn chart_hover(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Day, chart_candles(49_856.41));
    if let Some(chart) = &mut s.chart {
        chart.hover = Some(38);
    }
}

fn chart_year(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Year, chart_years(49_856.41));
    if let Some(chart) = &mut s.chart {
        chart.hover = Some(7);
    }
}

fn chart_loading(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Day, Vec::new());
    if let Some(chart) = &mut s.chart {
        chart.phase = ChartPhase::Loading;
    }
}

fn chart_failed(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.seed_chart(btc(), Interval::Day, Vec::new());
    if let Some(chart) = &mut s.chart {
        chart.phase = ChartPhase::Failed(FetchError::Timeout);
    }
}

fn search(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Search;
    s.set_scene_query("BTC");
    s.search_phase = SearchPhase::Ready;
    s.add(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"));
    s.hits = vec![
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDT".into(), base: "BTC".into(), quote: "USDT".into(), name: String::new() },
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDC".into(), base: "BTC".into(), quote: "USDC".into(), name: String::new() },
        SearchHit { exchange: ExchangeId::Okx, symbol: "BTC-USDT".into(), base: "BTC".into(), quote: "USDT".into(), name: String::new() },
    ];
}

/// The page as the tab first shows it: the field empty, nothing asked yet.
fn search_idle(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Search;
}

fn search_empty(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Search;
    s.set_scene_query("ZZZZ");
    s.search_phase = SearchPhase::Ready;
}

/// One query across every source, so the grouping and each group's own row shape show.
fn search_stocks(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Search;
    s.set_scene_query("b");
    s.search_phase = SearchPhase::Ready;
    s.hits = vec![
        SearchHit {
            exchange: ExchangeId::Binance,
            symbol: "BTCUSDT".into(),
            base: "BTC".into(),
            quote: "USDT".into(),
            name: String::new(),
        },
        SearchHit {
            exchange: ExchangeId::UsStock,
            symbol: "usBABA.N".into(),
            base: "BABA".into(),
            quote: "USD".into(),
            name: "阿里巴巴".into(),
        },
        SearchHit {
            exchange: ExchangeId::CnStock,
            symbol: "sh600004".into(),
            base: "600004".into(),
            quote: "CNY".into(),
            name: "白云机场".into(),
        },
        SearchHit {
            exchange: ExchangeId::Index,
            symbol: "sz399006".into(),
            base: "399006".into(),
            quote: "PTS".into(),
            name: "创业板指".into(),
        },
    ];
}

fn search_loading(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Search;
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

/// The card a proven token leaves: the form is gone, and the page offers the way to forget it.
fn settings_sync(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Settings;
    s.r2 = Some(crate::sync::R2Config {
        account: "0123456789abcdef0123456789abcdef".into(),
        access_key: "AKIAIOSFODNN7EXAMPLE".into(),
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        rev: "9f2c4b1e77a8c0d3".into(),
        dirty: false,
    });
    s.sync_phase = crate::app::SyncPhase::Idle;
}

fn clear_dialog(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    s.screen = crate::app::Screen::Settings;
    s.clear_confirm = true;
}

//! Offline fixtures for headless screenshots. No network, no real preferences, fixed time.

use crate::app::{ChartPhase, FeedState, SearchPhase, State};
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
    ("watchlist-swipe", watchlist_swipe),
    ("watchlist-reorder", watchlist_reorder),
    ("watchlist-zh", watchlist_zh),
    ("watchlist-stocks", watchlist_stocks),
    ("watchlist-indices", watchlist_indices),
    ("markets", markets),
    ("markets-loading", markets_loading),
    ("markets-error", markets_error),
    ("markets-zh", markets_zh),
    ("chart", chart),
    ("chart-hover", chart_hover),
    ("chart-year", chart_year),
    ("chart-markets", chart_markets),
    ("chart-zh", chart_zh),
    ("chart-stocks", chart_stocks),
    ("chart-loading", chart_loading),
    ("chart-failed", chart_failed),
    ("search", search),
    ("search-empty", search_empty),
    ("search-stocks", search_stocks),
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

fn watchlist_reorder(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    let key = s.watched[1].key();
    s.begin_reorder(&key);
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
        Watched::listed(ExchangeId::UsStock, "105.AAPL", "AAPL", "苹果"),
        "352.270",
        0.84,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行"),
        "10.27",
        -0.48,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::UsStock, "105.NVDA", "NVDA", "英伟达"),
        "132.820",
        2.31,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::CnStock, "0.300750", "300750", "宁德时代"),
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
        Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行"),
        "10.27",
        -0.48,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "1.000300", "000300", "沪深300"),
        "4016.95",
        0.53,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "100.NDX100", "NDX100", "纳斯达克100"),
        "26852.44",
        0.60,
        NOW,
    );
    s.seed_quote(
        Watched::listed(ExchangeId::Index, "100.SPX", "SPX", "标普500"),
        "7258.07",
        0.01,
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

const MARKET_ROWS: &[(&str, &str, &str, f64)] = &[
    ("BTCUSDT", "BTC", "50100.82000000", 5.62),
    ("ETHUSDT", "ETH", "1490.86000000", 3.59),
    ("BNBUSDT", "BNB", "455.31000000", 1.91),
    ("XRPUSDT", "XRP", "0.81420000", 3.11),
    ("SOLUSDT", "SOL", "62.02000000", 3.74),
    ("TRXUSDT", "TRX", "0.27190000", 1.06),
    ("DOGEUSDT", "DOGE", "0.08742000", 0.62),
    ("USDCUSDT", "USDC", "0.99990000", 0.02),
    ("ADAUSDT", "ADA", "0.13027000", 1.03),
    ("LINKUSDT", "LINK", "7.44000000", 1.63),
    ("BCHUSDT", "BCH", "187.18000000", -0.07),
    ("AVAXUSDT", "AVAX", "5.76000000", 1.19),
    ("SUIUSDT", "SUI", "0.59500000", 0.41),
    ("LTCUSDT", "LTC", "35.67000000", 1.08),
    ("DOTUSDT", "DOT", "0.53280000", 0.46),
    ("UNIUSDT", "UNI", "3.90000000", 0.34),
    ("PEPEUSDT", "PEPE", "0.00000366", -2.95),
    ("SHIBUSDT", "SHIB", "0.00000331", 0.28),
];

fn fill_markets(s: &mut State) {
    for (symbol, base, last, change) in MARKET_ROWS {
        s.seed_market(
            Watched::new(ExchangeId::Binance, *symbol, *base, "USDT"),
            last,
            *change,
            NOW,
        );
    }
    s.markets.phase = crate::app::MarketsPhase::Ready;
    s.markets.feed = FeedState::Ready;
}

fn markets(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    fill_markets(s);
}

fn markets_zh(s: &mut State) {
    i18n::set_locale(1);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    fill_markets(s);
}

fn markets_loading(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    s.markets.phase = crate::app::MarketsPhase::Loading;
}

fn markets_error(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    s.markets.phase = crate::app::MarketsPhase::Failed(FetchError::Timeout);
}

/// Sixty deterministic candles around `base`, oldest first: an offline series that still
/// exercises both colours and a full price range.
fn chart_candles(base: f32) -> Vec<Candle> {
    (0..60)
        .map(|i| {
            let t = i as f32;
            let open = base * (1.0 + (t * 0.23).sin() * 0.035) + t * 0.9;
            let close = open * (1.0 + (t * 0.41 + 1.1).sin() * 0.012);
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

fn chart_stocks(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    fill(s);
    fill_stocks(s);
    s.seed_chart(
        Watched::listed(ExchangeId::UsStock, "105.AAPL", "AAPL", "苹果"),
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

fn chart_markets(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    fill_markets(s);
    s.seed_chart(btc(), Interval::Month, chart_candles(49_856.41));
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
    // Search opens from the markets tab and the bar says so while it is open.
    s.screen = crate::app::Screen::Markets;
    s.open_search();
    s.set_scene_query("BTC");
    s.search_phase = SearchPhase::Ready;
    s.add(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"));
    s.hits = vec![
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDT".into(), base: "BTC".into(), quote: "USDT".into(), name: String::new() },
        SearchHit { exchange: ExchangeId::Binance, symbol: "BTCUSDC".into(), base: "BTC".into(), quote: "USDC".into(), name: String::new() },
        SearchHit { exchange: ExchangeId::Okx, symbol: "BTC-USDT".into(), base: "BTC".into(), quote: "USDT".into(), name: String::new() },
    ];
}

fn search_empty(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
    s.open_search();
    s.set_scene_query("ZZZZ");
    s.search_phase = SearchPhase::Ready;
}

/// One query across every source, so the grouping and each group's own row shape show.
fn search_stocks(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.open_search();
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
            symbol: "106.BABA".into(),
            base: "BABA".into(),
            quote: "USD".into(),
            name: "阿里巴巴".into(),
        },
        SearchHit {
            exchange: ExchangeId::CnStock,
            symbol: "1.600004".into(),
            base: "600004".into(),
            quote: "CNY".into(),
            name: "白云机场".into(),
        },
        SearchHit {
            exchange: ExchangeId::Index,
            symbol: "0.399006".into(),
            base: "399006".into(),
            quote: "PTS".into(),
            name: "创业板指".into(),
        },
    ];
}

fn search_loading(s: &mut State) {
    i18n::set_locale(0);
    s.scene_state();
    s.screen = crate::app::Screen::Markets;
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
//! Compare view: toggle, aligned series, shared pointer slot and objective figures.

use crate::tests::support::*;
use super::{btc_like, eth};
use crate::app::{ChartPhase, ChartView};
use crate::model::{Candle, ExchangeId, Interval, Watched};

#[test]
fn the_compare_toggle_is_offered_only_for_non_btc_crypto_pairs() {
    crate::i18n::set_locale(0);
    let cases = [
        (eth(), true),
        (
            Watched::new(ExchangeId::Okx, "SOL-USDT", "SOL", "USDT"),
            true,
        ),
        (
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            false,
        ),
        (
            Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
            false,
        ),
        (
            Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
            false,
        ),
        (
            Watched::listed(ExchangeId::Index, "usNDX", "NDX", "纳斯达克"),
            false,
        ),
    ];
    for (row, expected) in cases {
        let mut state = crate::app::State::default();
        state.scene_state();
        crate::i18n::set_locale(0);
        state.seed_chart(row.clone(), Interval::Day, chart_fixture(24));
        let mut rt = rune::Runtime::new(
            state,
            crate::view::view,
            (390.0, 876.0),
            rune::Env {
                system_dark: true,
                scale: 2.0,
            },
        );
        rt.frame(0.0);
        rt.settle_all();
        assert_eq!(
            rt.presented("chart/compare/toggle").is_some(),
            expected,
            "{} compare availability",
            row.key()
        );
        if expected {
            assert_eq!(
                element_label(&rt, "chart/compare/toggle").as_deref(),
                Some("vs BTC")
            );
            assert_eq!(
                element_role(&rt, "chart/compare/toggle").as_deref(),
                Some("button")
            );
            assert!(
                element_text(&rt, "chart/compare/toggle").is_none(),
                "the compare button is icon-only"
            );
        }
    }
}

#[test]
fn the_compare_toggle_switches_view_and_back() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    crate::i18n::set_locale(0);
    state.seed_chart(eth(), Interval::Day, chart_fixture(24));
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();
    assert_eq!(
        rt.state.chart.as_ref().unwrap().view,
        ChartView::Single
    );
    assert!(rt.presented("chart/stats").is_some());

    press(&mut rt, "chart/compare/toggle");
    {
        let chart = rt.state.chart.as_ref().unwrap();
        assert_eq!(chart.view, ChartView::Compare);
        assert_eq!(chart.phase, ChartPhase::Loading);
        assert!(chart.candles.is_empty(), "the old pair series is cleared");
        assert!(chart.benchmark.is_empty(), "and no old benchmark remains");
    }
    assert!(rt.find("chart/stats").is_none(), "compare drops the stats");
    assert!(rt.presented("chart/data").is_some());
    assert!(rt.presented("chart/compare/toggle").is_some());

    press(&mut rt, "chart/compare/toggle");
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.view, ChartView::Single);
    assert_eq!(chart.phase, ChartPhase::Loading);
    assert!(chart.benchmark.is_empty());
    assert!(rt.find("chart/stats").is_none(), "loading single has no old stats");
}

#[test]
fn switching_interval_in_compare_keeps_the_view_and_clears_both_series() {
    crate::i18n::set_locale(0);
    let coin = chart_fixture(24);
    let btc = btc_like(&coin);
    let mut state = crate::app::State::default();
    state.scene_state();
    crate::i18n::set_locale(0);
    state.seed_compare_chart(eth(), Interval::Day, coin, btc);
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();

    press(&mut rt, "chart/interval/week");
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.view, ChartView::Compare);
    assert_eq!(chart.interval, Interval::Week);
    assert_eq!(chart.phase, ChartPhase::Loading);
    assert!(chart.candles.is_empty());
    assert!(chart.benchmark.is_empty());
}

#[test]
fn the_compare_view_shows_only_names_and_aligned_charts_and_fits_the_window_floor() {
    crate::i18n::set_locale(0);
    let coin = chart_fixture(60);
    let btc = btc_like(&coin);
    let mut state = crate::app::State::default();
    state.scene_state();
    crate::i18n::set_locale(0);
    state.seed_compare_chart(eth(), Interval::Day, coin, btc);
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 480.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();

    // The modal fits the shortest desktop window.
    let [_, py, _, ph] = rt.presented("chart/panel").unwrap().0;
    assert!(py >= 0.0 && py + ph <= 480.0, "panel inside 480 pt: {py}+{ph}");

    // The two names, the aligned charts and the objective summary: no single-chart stats or
    // turnover figures.
    assert_eq!(
        element_text(&rt, "chart/head/names").as_deref(),
        Some("BTC · ETH")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/btc/name").as_deref(),
        Some("BTC / USDT")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/coin/name").as_deref(),
        Some("ETH / USDT")
    );
    for gone in [
        "chart/stats",
        "chart/volume",
        "chart/volume/base",
        "chart/volume/turnover",
        "chart/icon",
        "chart/plot",
    ] {
        assert!(rt.presented(gone).is_none(), "{gone} is absent in compare");
    }
    assert!(rt.presented("chart/interval/day").is_some());
    assert!(rt.presented("chart/compare/toggle").is_some());
    assert!(rt.presented("chart/close").is_some());
    assert!(rt.presented("chart/date/value").is_some());
    assert_eq!(
        element_text(&rt, "chart/compare/stats/up").as_deref(),
        Some("0/60"),
        "identical directions have no counter-trend bars"
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/down").as_deref(),
        Some("0/60")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/volume_up").as_deref(),
        Some("—"),
        "no counter-trend bars means no turnover multiple"
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/volume_down").as_deref(),
        Some("—")
    );
    assert!(element_text(&rt, "chart/compare/stats/relative").is_some());

    // Two stacked panels, BTC first, each candles above its own volume, one date and the
    // summary under both.
    let [bx, by, bw, bh] = rt.presented("chart/compare/btc/candles").unwrap().0;
    let [_, bvy, _, bvh] = rt.presented("chart/compare/btc/volume/plot").unwrap().0;
    let [cx, cy, cw, ch] = rt.presented("chart/compare/coin/candles").unwrap().0;
    let [_, cvy, _, cvh] = rt.presented("chart/compare/coin/volume/plot").unwrap().0;
    let [_, dy, _, dh] = rt.presented("chart/date").unwrap().0;
    let [_, sy, _, sh] = rt.presented("chart/compare/stats").unwrap().0;
    assert!((bx - cx).abs() < 0.5 && (bw - cw).abs() < 0.5, "aligned widths");
    assert!(bh > 0.0 && ch > 0.0);
    assert!(by < bvy, "BTC volume sits under BTC candles");
    assert!(bvy + bvh <= cy + 0.5, "the pair panel follows the BTC panel");
    assert!(cy < cvy, "pair volume sits under pair candles");
    assert!(cvy + cvh <= dy + 0.5, "the shared date sits under both panels");
    assert!(dy + dh <= sy + 0.5, "the summary sits under the date");
    assert!(sy + sh <= py + ph, "the summary stays inside the panel");
}

#[test]
fn the_compare_summary_shows_counter_trend_figures_under_the_charts() {
    crate::i18n::set_locale(0);
    let candle = |i: i64, open: &str, close: &str, quote_volume: &str| Candle {
        time_ms: 1_767_225_600_000 + i * 86_400_000,
        open: open.into(),
        high: open.into(),
        low: close.into(),
        close: close.into(),
        volume: "1".into(),
        quote_volume: quote_volume.into(),
    };
    let coin = vec![
        candle(0, "10", "12", "300"),
        candle(1, "12", "11", "100"),
        candle(2, "11", "13", "200"),
        candle(3, "13", "16", "500"),
    ];
    let btc = vec![
        candle(0, "100", "90", "0"),
        candle(1, "90", "95", "0"),
        candle(2, "95", "96", "0"),
        candle(3, "96", "95", "0"),
    ];
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_compare_chart(eth(), Interval::Day, coin, btc);
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 480.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [_, py, _, ph] = rt.presented("chart/panel").unwrap().0;
    assert!(py >= 0.0 && py + ph <= 480.0, "panel inside 480 pt: {py}+{ph}");
    let [_dx, dy, _, dh] = rt.presented("chart/date").unwrap().0;
    let [_sx, sy, _, sh] = rt.presented("chart/compare/stats").unwrap().0;
    assert!(dy + dh <= sy + 0.5, "the summary sits under the date");
    assert!(sy + sh <= py + ph, "the summary stays inside the panel");
    assert_eq!(
        element_text(&rt, "chart/compare/stats/up").as_deref(),
        Some("2/4")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/down").as_deref(),
        Some("1/4")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/relative").as_deref(),
        Some("+65.00%")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/volume_up").as_deref(),
        Some("1.60×")
    );
    assert_eq!(
        element_text(&rt, "chart/compare/stats/volume_down").as_deref(),
        Some("0.40×")
    );
}

#[test]
fn the_compare_charts_align_by_time_and_share_one_pointer_slot() {
    crate::i18n::set_locale(0);
    let coin = chart_fixture(60);
    let mut btc = btc_like(&coin);
    btc.remove(5);
    let mut state = crate::app::State::default();
    state.scene_state();
    crate::i18n::set_locale(0);
    state.seed_compare_chart(eth(), Interval::Day, coin.clone(), btc.clone());
    let chart = state.chart.as_ref().unwrap();
    assert_eq!(chart.benchmark.len(), 60, "one benchmark slot per candle");
    assert!(chart.benchmark[5].is_none(), "a missing BTC bar is a gap");
    assert_eq!(
        chart.benchmark[6].as_ref().unwrap().time_ms,
        coin[6].time_ms
    );
    assert_eq!(
        chart.benchmark[6].as_ref().unwrap().close,
        btc[5].close,
        "the slot after the gap carries the matching bar, not the next one"
    );

    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();

    // Pointing at the middle of the BTC card selects the same slot in both charts.
    let [ix, iy, iw, ih] = rt.presented("chart/compare/btc/candles/ink").unwrap().0;
    hover_plot(&mut rt, ix + iw * 0.5, iy + ih * 0.5);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(30));
    let date30 = crate::model::format_date(coin[30].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(date30.as_str())
    );

    // The pair's volume card drives the same shared slot.
    let [vx, vy, vw, vh] = rt.presented("chart/compare/coin/volume/bars").unwrap().0;
    hover_plot(&mut rt, vx + vw * 0.25, vy + vh * 0.5);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(15));
    let date15 = crate::model::format_date(coin[15].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(date15.as_str())
    );

    // Leaving puts both back on the newest candle.
    hover_plot(&mut rt, 5.0, 5.0);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, None);
    let newest = crate::model::format_date(coin[59].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(newest.as_str())
    );
}

#[test]
fn reopening_a_chart_starts_on_the_single_view() {
    crate::i18n::set_locale(0);
    let coin = chart_fixture(24);
    let btc = btc_like(&coin);
    let mut state = crate::app::State::default();
    state.scene_state();
    crate::i18n::set_locale(0);
    state.seed_quote(eth(), "1490.86000000", 3.59, 1_800_000_000_000);
    state.seed_compare_chart(eth(), Interval::Day, coin, btc);
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.settle_all();
    press(&mut rt, "chart/close");
    assert!(rt.state.chart.is_none());

    press(&mut rt, "row/binance/ETHUSDT");
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.view, ChartView::Single);
    assert!(chart.benchmark.is_empty());
}


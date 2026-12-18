//! The K-line modal: opening, intervals, hovering, volume and the yearly fold.

mod compare;

use super::support::*;
use crate::model::{Candle, ExchangeId, Watched};

#[test]
fn tapping_a_watchlist_row_opens_the_chart_modal() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "49856.41000000",
        4.44,
        1_800_000_000_000,
    );
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    // Start closed: the tap has to open it.
    state.chart = None;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    assert!(rt.presented("chart/panel").is_none());

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().expect("the row opens the chart");
    assert_eq!(chart.row.key(), "binance/BTCUSDT");
    assert_eq!(chart.interval, crate::model::Interval::Day);
    assert!(
        rt.presented("chart/panel").is_some(),
        "the panel is drawn over the list"
    );
}

#[test]
fn the_chart_panel_is_ninety_percent_wide_and_centred() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [x, y, w, h] = rt.presented("chart/panel").unwrap().0;
    assert!((w - 351.0).abs() < 0.5, "90% of the 390 pt phone: {w}");
    assert!((x - (390.0 - w) / 2.0).abs() < 0.5, "centred horizontally: {x}");
    // The scrim spans the window, band included, so the panel centres on 876 / 2.
    assert!(
        (y + h / 2.0 - 438.0).abs() < 0.5,
        "centred vertically: {y}+{h}/2"
    );
    assert!(rt.presented("chart/plot").is_some());
    assert!(rt.presented("chart/interval/day").is_some());
}

#[test]
fn the_chart_scrim_dims_the_titlebar_band_too() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [band_x, band_y, band_w, band_h] = rt.presented("window/titlebar").unwrap().0;
    let [x, y, w, h] = rt.presented("chart/scrim").unwrap().0;
    assert_eq!((x, y, w, h), (0.0, 0.0, 390.0, 876.0), "the scrim is the window");
    assert!(
        x <= band_x && y <= band_y && x + w >= band_x + band_w && y + h >= band_y + band_h,
        "the scrim covers the band: {x},{y},{w},{h} vs band {band_x},{band_y},{band_w},{band_h}"
    );
    // Dimming the band means the panel is painted after it, not between band and page.
    let [_, panel_y, _, panel_h] = rt.presented("chart/panel").unwrap().0;
    assert!(panel_y > band_y + band_h, "the panel sits below the band");
    assert!(panel_y + panel_h < y + h, "the panel is inside the window");

    // The band is under the scrim, so a press on it dismisses the sheet like the page's
    // empty space does — it never reaches the band's own controls.
    rt.pointer_down(band_x + band_w * 0.5, band_y + band_h * 0.5);
    rt.pointer_up(band_x + band_w * 0.5, band_y + band_h * 0.5);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none(), "a press on the band dismisses the sheet");
}

#[test]
fn picking_an_interval_switches_the_series() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("chart/interval/week").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.interval, crate::model::Interval::Week);
    assert_eq!(chart.phase, crate::app::ChartPhase::Loading);
    assert!(chart.candles.is_empty(), "the old series is not shown under the new tab");
    assert!(rt.presented("chart/data").is_some());
    assert_eq!(
        rt.state.prefs.chart_interval,
        crate::model::Interval::Week,
        "the choice is recorded in preferences"
    );
}

#[test]
fn a_chosen_interval_is_kept_for_the_next_chart() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "49856.41000000",
        4.44,
        1_800_000_000_000,
    );
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"),
        "1490.86000000",
        3.59,
        1_800_000_000_000,
    );
    // Start from the saved interval: the fixture seeds a chart only to open it.
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("chart/interval/month").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(
        rt.state.chart.as_ref().unwrap().interval,
        crate::model::Interval::Month
    );

    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none());

    let (x, y) = rt.find("row/binance/ETHUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    let chart = rt.state.chart.as_ref().expect("the other row opens the chart");
    assert_eq!(chart.row.key(), "binance/ETHUSDT");
    assert_eq!(
        chart.interval,
        crate::model::Interval::Month,
        "the next chart opens on the last chosen interval"
    );
}

#[test]
fn escape_and_the_close_button_close_the_chart() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Month,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none());

    rt.update(|s: &mut crate::app::State, _| {
        s.seed_chart(
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            crate::model::Interval::Month,
            chart_fixture(24),
        )
    });
    rt.frame(0.0);
    rt.settle_all();
    let (x, y) = rt.find("chart/close").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none());
}

#[test]
fn moving_over_the_plot_reads_one_candle_at_a_time() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [px, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let [ix, _, iw, _] = rt.presented("chart/candles/ink").unwrap().0;
    let mid = py + ph / 2.0;
    // The marks sit inside a horizontal padding on both sides of the card.
    let left_pad = ix - px;
    let right_pad = px + pw - (ix + iw);
    assert!(
        (left_pad - 12.0).abs() < 0.5 && (right_pad - left_pad).abs() < 0.5,
        "the plot keeps equal horizontal padding: {left_pad} / {right_pad}"
    );

    // The middle of the plot is the middle candle, and the header and date read that candle.
    hover_plot(&mut rt, ix + iw * 0.5, mid);
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.hover, Some(30));
    assert_eq!(
        chart.plot_w, iw,
        "the plot reports its padded inner width"
    );
    assert_header_reads(&rt, 30);
    let date = crate::model::format_date(chart.candles[30].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(date.as_str())
    );
    assert!(
        rt.presented("chart/readout").is_none(),
        "the plot carries no price box"
    );
    // The date is centred on the pointed candle's vertical line.
    let centre = (30.0 + 0.5) / 60.0 * iw;
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        (dx + dw * 0.5 - (ix + centre)).abs() < 0.6,
        "the date is centred on the candle's line: {} vs {}",
        dx + dw * 0.5,
        ix + centre
    );

    // The last slot is the newest candle, and the header follows the pointer there.
    hover_plot(&mut rt, ix + iw - 1.0, mid);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));
    assert_header_reads(&rt, 59);
    // At the far right the date leans into the card's padding, never past the card.
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        dx >= px - 0.5 && dx + dw <= px + pw + 0.5,
        "the date stays inside the plot card: {dx}+{dw} vs {px}+{pw}"
    );

    // Leaving the plot puts the newest candle back on show.
    hover_plot(&mut rt, 5.0, 5.0);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, None);
    assert_header_reads(&rt, 59);
    let newest = crate::model::format_date(rt.state.chart.as_ref().unwrap().candles[59].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(newest.as_str())
    );
}

#[test]
fn the_volume_histogram_sits_under_the_candles_and_reads_the_same_column() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [_px, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let [_, _, cw, _] = rt.presented("chart/candles/ink").unwrap().0;
    let [vx, vy, vw, vh] = rt.presented("chart/volume/plot").unwrap().0;
    let [bx, _, bw, _] = rt.presented("chart/volume/bars").unwrap().0;
    assert!((vw - pw).abs() < 0.5, "the histogram shares the candle width");
    assert!(vy >= py + ph, "the histogram sits under the candles");
    assert!((vh - 44.0).abs() < 0.5, "and keeps its own height: {vh}");
    assert!(
        (bx - vx - 12.0).abs() < 0.5
            && (bw - cw).abs() < 0.5
            && (vx + vw - (bx + bw) - 12.0).abs() < 0.5,
        "the bars share the candle's horizontal padding: {bx} vs {vx}, {bw} vs {cw}"
    );

    // Pointing at the histogram reads the same column, but names no price row, so no box.
    hover_plot(&mut rt, bx + bw * 0.5, vy + vh * 0.5);
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.hover, Some(30));
    assert!(rt.presented("chart/readout").is_none(), "there is no price box");
    let volume = crate::model::format_volume(&chart.candles[30].volume);
    let turnover = crate::model::format_volume(&chart.candles[30].quote_volume);
    assert_eq!(
        element_text(&rt, "chart/volume/base").as_deref(),
        Some(volume.as_str()),
        "the row reads the pointed candle's volume"
    );
    assert_eq!(
        element_text(&rt, "chart/volume/turnover").as_deref(),
        Some(turnover.as_str()),
        "the row reads the pointed candle's turnover"
    );
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!((dx + dw * 0.5 - (bx + (30.0 + 0.5) / 60.0 * bw)).abs() < 0.6);
}

#[test]
fn yearly_candles_fold_utc_months_and_sum_both_volumes() {
    let day = 86_400_000;
    let jan_2025 = 1_735_689_600_000;
    let feb_2025 = jan_2025 + 31 * day;
    let mar_2025 = feb_2025 + 28 * day;
    let jan_2026 = 1_767_225_600_000;
    let month = |time_ms: i64,
                 open: &str,
                 high: &str,
                 low: &str,
                 close: &str,
                 volume: &str,
                 quote_volume: &str| Candle {
        time_ms,
        open: open.into(),
        high: high.into(),
        low: low.into(),
        close: close.into(),
        volume: volume.into(),
        quote_volume: quote_volume.into(),
    };
    // The monthly decimals are deliberately awkward: 9.9 < 10.0, 1.199 < 1.20.
    let years = crate::model::year_candles(vec![
        month(jan_2025, "100", "9.9", "1.20", "5", "10", "100"),
        month(feb_2025, "5", "10.0", "1.199", "7", "20", "300"),
        month(mar_2025, "7", "9.95", "1.30", "4", "5", "50"),
        month(jan_2026, "4", "8", "2", "6", "1", "10"),
    ]);
    assert_eq!(years.len(), 2);
    let first = &years[0];
    assert_eq!(first.time_ms, jan_2025);
    assert_eq!(first.open, "100", "the year opens with January's open");
    assert_eq!(first.high, "10.0", "the highest monthly high keeps its own string");
    assert_eq!(first.low, "1.199", "the lowest monthly low keeps its own string");
    assert_eq!(first.close, "4", "the year closes with the last month's close");
    assert_eq!(first.volume, "35.00000000", "base volumes add up");
    assert_eq!(first.quote_volume, "450.00000000", "turnovers add up");
    let last = &years[1];
    assert_eq!(last.time_ms, jan_2026);
    assert_eq!(last.open, "4");
    assert_eq!(last.high, "8");
    assert_eq!(last.low, "2");
    assert_eq!(last.close, "6");
    assert_eq!(last.volume, "1");
    assert_eq!(last.quote_volume, "10");
    assert_eq!(crate::model::format_year(first.time_ms), "2025");
    assert_eq!(crate::model::format_year(last.time_ms), "2026");
}

#[test]
fn the_year_tab_reads_a_monthly_series_as_utc_years() {
    crate::i18n::set_locale(0);
    assert_eq!(crate::model::Interval::Year.index(), 3);
    assert_eq!(
        crate::model::Interval::from_index(3),
        crate::model::Interval::Year
    );
    // The year series is built from UTC months on both exchanges.
    assert_eq!(crate::model::Interval::Year.binance(), "1M");
    assert_eq!(crate::model::Interval::Year.okx(), "1Mutc");

    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("chart/interval/year").expect("a year tab");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.interval, crate::model::Interval::Year);
    assert_eq!(chart.phase, crate::app::ChartPhase::Loading);
    assert!(chart.candles.is_empty(), "the old series goes with the tab");
}

#[test]
fn the_volume_row_splits_turnover_and_volume_into_two_columns() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [tx, ty, tw, _] = rt.presented("chart/volume/turnover").unwrap().0;
    let [vx, vy, _, _] = rt.presented("chart/volume/base").unwrap().0;
    assert!(tx < vx, "turnover is the left column");
    assert!(tx + tw <= vx + 0.5, "the columns do not overlap: {tx}+{tw} vs {vx}");
    assert!((ty - vy).abs() < 0.6, "both figures share a line");
}

#[test]
fn dragging_across_the_plot_scrubs_the_candles() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [px, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let mid = py + ph / 2.0;

    rt.pointer_down(px + 2.0, mid);
    rt.pointer_move(px + 20.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.pointer_move(px + pw - 2.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));

    rt.pointer_up(px + pw - 2.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));
}

/// A BTC series with the same timestamps as the pair's fixture but its own price range.
fn btc_like(candles: &[Candle]) -> Vec<Candle> {
    candles
        .iter()
        .map(|candle| Candle {
            time_ms: candle.time_ms,
            open: format!("{:.2}", candle.open.parse::<f32>().unwrap() + 40_000.0),
            high: format!("{:.2}", candle.high.parse::<f32>().unwrap() + 40_000.0),
            low: format!("{:.2}", candle.low.parse::<f32>().unwrap() + 40_000.0),
            close: format!("{:.2}", candle.close.parse::<f32>().unwrap() + 40_000.0),
            volume: candle.volume.clone(),
            quote_volume: candle.quote_volume.clone(),
        })
        .collect()
}

fn eth() -> Watched {
    Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT")
}


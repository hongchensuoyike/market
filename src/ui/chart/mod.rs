//! The K-line modal: one pair at one interval, showing the candle's fields and two volumes,
//! or in Compare two stacked candle-and-volume panels aligned against BTC.

mod header;
mod ink;
mod plot;
mod summary;

use std::rc::Rc;

use rune::{Align, Color, El, TextStyle, col, el, text};

use crate::app::{ChartPhase, ChartState, ChartView, State};
use crate::model::{Candle, FetchError, Interval, compare_stats, format_date, format_year};
use crate::theme::{AppTheme, change_colors};
use crate::ui;

use header::{btc_name, head, intervals};
use plot::{PlotSlots, compare_panel, plots, scrub};
use summary::{compare_summary, stats, volume};

/// The candle plot's height in points. The loading and failure states keep the whole body, so
/// the panel does not jump when the series lands.
const PLOT_H: f32 = 168.0;
/// The volume histogram under the candles: its height and the gap between the two cards.
const VOL_H: f32 = 44.0;
const VOL_GAP: f32 = 8.0;
/// The card's inner left/right padding, so the first and last candle (and volume bar) keep
/// clear of the card's edges.
const PLOT_PAD_X: f32 = 12.0;
/// The ready body's height: stats, volume row, the two plots, the date row and their gaps.
/// Loading and failure use it so switching phases cannot resize the panel.
const BODY_H: f32 = 320.0;
/// Compare mode stacks two panels and their summary row. The cards are shorter than the
/// single chart so the whole modal still fits the desktop window's 480 pt height floor.
const COMPARE_CANDLE_H: f32 = 76.0;
const COMPARE_VOL_H: f32 = 18.0;
const COMPARE_VOL_GAP: f32 = 4.0;
const COMPARE_PANEL_GAP: f32 = 6.0;
const COMPARE_BODY_GAP: f32 = 4.0;
const VALUE: TextStyle = TextStyle::new(12.0, 600.0).mono();

/// The date under the plot: a fixed box kept centred on the pointed candle's vertical line, so
/// the text can be placed without measuring it.
const DATE_W: f32 = 82.0;
const DATE_H: f32 = 18.0;
/// How far the date may lean past the inner plot into the card's horizontal padding, so the
/// newest and oldest candles can still keep it centred on their line.
const DATE_OVERFLOW: f32 = 12.0;

pub fn sheet(s: &State, t: &AppTheme) -> El {
    let Some(chart) = &s.chart else {
        return el().key("chart/absent");
    };
    let (up, down) = change_colors(t, s.up_color());
    let content = if chart.view == ChartView::Compare {
        compare_body(t, chart, up, down)
    } else {
        body(t, chart, up, down)
    };
    let panel = col()
        .key("chart/panel")
        .w_frac(0.9)
        .gap(14.0)
        .padding(18.0)
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .shadow(12.0, 34.0, t.shadow)
        // A whole-window modal: the scrim hangs off the window root on desktop, so the band
        // it dims is inert like the page under it.
        .modal(true, |s: &mut State| s.close_chart())
        .on_escape(|s: &mut State, _| s.close_chart())
        .child(head(s, t, chart))
        .child(intervals(s, t))
        .child(content);
    el()
        .key("chart/scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.42))
        .center()
        .child(panel)
}

fn body(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
    // The fields and both volumes under the header are the candle being read: the pointed one
    // while the pointer is over the plot, the newest when it leaves.
    match (&chart.phase, read(chart)) {
        (ChartPhase::Ready, Some((index, candle))) => col()
            .key("chart/data")
            .w_full()
            .gap(12.0)
            .child(stats(t, candle))
            .child(volume(t, candle))
            .child(plots(t, chart, up, down))
            .child(date(t, chart, index, candle)),
        (ChartPhase::Failed(error), _) => failed(t, error),
        _ => loading(t),
    }
}

/// The compare body: BTC above the viewed pair, both aligned on the same timeline, with the
/// shared date row beneath. No stats, figures or price boxes.
fn compare_body(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
    match (&chart.phase, read(chart)) {
        (ChartPhase::Ready, Some((index, candle))) => {
            let n = chart.candles.len();
            let hover = chart.hover.filter(|i| *i < n);
            let coin = PlotSlots::Full(Rc::new(chart.candles.clone()));
            let btc = PlotSlots::Sparse(Rc::new(chart.benchmark.clone()));
            let btc_label = btc_name(chart);
            let plot = col()
                .key("chart/compare")
                .role("img")
                .label(crate::tf!(
                    "chart.compare_candles",
                    &[("btc", &btc_label), ("pair", &chart.row.title())]
                ))
                .focusable(true)
                .w_full()
                .gap(COMPARE_PANEL_GAP);
            let plot = scrub(plot, n)
                .child(compare_panel(
                    t,
                    "chart/compare/btc",
                    &btc_label,
                    btc,
                    hover,
                    up,
                    down,
                    false,
                ))
                .child(compare_panel(
                    t,
                    "chart/compare/coin",
                    &chart.row.title(),
                    coin,
                    hover,
                    up,
                    down,
                    true,
                ));
            let stats = compare_stats(&chart.candles, &chart.benchmark);
            col()
                .key("chart/data")
                .w_full()
                .gap(COMPARE_BODY_GAP)
                .child(plot)
                .child(date(t, chart, index, candle))
                .child(compare_summary(t, &stats))
        }
        (ChartPhase::Failed(error), _) => failed(t, error),
        _ => loading(t),
    }
}

fn failed(t: &AppTheme, error: &FetchError) -> El {
    col()
        .key("chart/data")
        .w_full()
        .h(BODY_H)
        .center()
        .gap(10.0)
        .child(
            text(crate::t!("chart.failed"))
                .font(ui::HEADING)
                .color(t.text),
        )
        .child(text(error.text()).font(ui::CAPTION).color(t.muted))
        .child(
            ui::secondary(t, crate::t!("feed.retry"), "chart/retry", |s: &mut State, _| {
                s.reload_chart()
            })
            .w(160.0),
        )
}

fn loading(t: &AppTheme) -> El {
    col()
        .key("chart/data")
        .w_full()
        .h(BODY_H)
        .center()
        .child(
            text(crate::t!("chart.loading"))
                .font(ui::BODY)
                .color(t.muted),
        )
}

fn read(chart: &ChartState) -> Option<(usize, &Candle)> {
    let index = chart
        .hover
        .filter(|i| *i < chart.candles.len())
        .or_else(|| chart.candles.len().checked_sub(1))?;
    chart.candles.get(index).map(|candle| (index, candle))
}

/// The candle's own date, under the plot, centred on the same vertical line that marks the
/// pointed candle. Near either edge the box stops at the plot instead of spilling past it.
fn date(t: &AppTheme, chart: &ChartState, index: usize, candle: &Candle) -> El {
    let width = chart.plot_w;
    let n = chart.candles.len();
    let left = if width > 0.0 && n > 0 {
        let centre = (index as f32 + 0.5) / n as f32 * width;
        PLOT_PAD_X
            + (centre - DATE_W * 0.5).clamp(-DATE_OVERFLOW, width - DATE_W + DATE_OVERFLOW)
    } else {
        0.0
    };
    let label = if chart.interval == Interval::Year {
        format_year(candle.time_ms)
    } else {
        format_date(candle.time_ms)
    };
    el()
        .key("chart/date")
        .w_full()
        .h(DATE_H)
        .child(
            text(label)
                .key("chart/date/value")
                .font(ui::CAPTION.mono())
                .color(t.text)
                .w(DATE_W)
                .align(Align::Center)
                .pin(Some(left), Some(0.0), None, None),
        )
}

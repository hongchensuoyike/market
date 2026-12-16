//! The K-line modal: five candle fields and the candles themselves, for one pair at one
//! interval. Opened by tapping a row on either list page.

use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Align, Color, Drag, El, Key, KeyEvent, Shape, TextStyle, canvas_with, col, el, row, text,
};

use crate::app::{ChartPhase, ChartState, ChartView, State};
use crate::model::{
    Candle, CompareStats, FetchError, Interval, compare_stats, format_date, format_pct,
    format_price, format_volume, format_year,
};
use crate::theme::{AppTheme, change_colors};
use crate::ui::{self, icons};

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

fn head(s: &State, t: &AppTheme, chart: &ChartState) -> El {
    if chart.view == ChartView::Compare {
        // The compare view carries the two base tickers and the controls only: no avatar, no
        // exchange line, no quote asset, no figures. The quote asset stays on the panel names.
        return row()
            .key("chart/head")
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("{} · {}", btc_base(chart), chart.row.base))
                    .key("chart/head/names")
                    .font(ui::HEADING)
                    .color(t.text)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(compare_toggle(t, true))
            .child(close_button(t));
    }
    let mut header = row()
        .key("chart/head")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(ui::coin_avatar(s, t, "chart/icon", chart.row.badge()))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(chart.row.title())
                        .font(ui::HEADING)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(chart.row.subtitle())
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        );
    if chart.row.can_compare() {
        header = header.child(compare_toggle(t, false));
    }
    header.child(close_button(t))
}

/// The benchmark's own display name, matching the pair's title (`BTC / USDT`).
fn btc_name(chart: &ChartState) -> String {
    chart
        .row
        .btc_benchmark()
        .map_or_else(|| "BTC".to_string(), |row| row.title())
}

/// The benchmark's base ticker for the compare header (`BTC`), without the quote asset.
fn btc_base(chart: &ChartState) -> String {
    chart
        .row
        .btc_benchmark()
        .map_or_else(|| "BTC".to_string(), |row| row.base)
}

fn close_button(t: &AppTheme) -> El {
    ui::soft_icon(
        t,
        "chart/close",
        crate::t!("common.close"),
        icons::close(13.0, t.muted),
        false,
        |s: &mut State| s.close_chart(),
    )
}

/// The compare switch in the header: an icon-only control (its label is for assistive
/// technology), shown only on rows with a BTC benchmark. Pressing it again returns to the
/// plain K-line modal.
fn compare_toggle(t: &AppTheme, active: bool) -> El {
    let color = if active { t.brand } else { t.muted };
    ui::soft_icon(
        t,
        "chart/compare/toggle",
        crate::t!("chart.compare"),
        icons::compare(15.0, color),
        active,
        |s: &mut State| s.toggle_chart_compare(),
    )
    .checked(active)
}

fn intervals(s: &State, t: &AppTheme) -> El {
    let current = s.chart.as_ref().map_or(0, |chart| chart.interval.index());
    let mut bar = row()
        .key("chart/interval")
        .role("tablist")
        .label(crate::t!("chart.range"))
        .w_full()
        .h(34.0)
        .padding(3.0)
        .gap(3.0)
        .radius(11.0)
        .fill(t.surface_2);
    for interval in Interval::ALL {
        bar = bar.child(interval_tab(t, interval, current));
    }
    bar
}

fn interval_tab(t: &AppTheme, interval: Interval, current: usize) -> El {
    let active = interval.index() == current;
    let label = interval_label(interval);
    let mut tab = row()
        .key(format!("chart/interval/{}", interval.id()))
        .role("tab")
        .label(label)
        .checked(active)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .center()
        .radius(8.0)
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.set_chart_interval(interval.index()));
    tab = if active {
        tab.fill(t.surface)
            .border(1.0, t.line)
            .shadow(1.0, 3.0, t.shadow)
    } else {
        tab.hover(t.line)
    };
    tab.child(
        text(label)
            .font(ui::LABEL)
            .color(if active { t.text } else { t.muted })
            .truncate(),
    )
}

fn interval_label(interval: Interval) -> &'static str {
    match interval {
        Interval::Day => crate::t!("chart.day"),
        Interval::Week => crate::t!("chart.week"),
        Interval::Month => crate::t!("chart.month"),
        Interval::Year => crate::t!("chart.year"),
    }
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

/// Objective compare figures under the two charts: how many shared bars rose and fell
/// against BTC, each direction's turnover multiple, and the pair's excess window return.
fn compare_summary(t: &AppTheme, stats: &CompareStats) -> El {
    let count = |value: usize| {
        if stats.shared == 0 {
            "—".to_string()
        } else {
            format!("{value}/{}", stats.shared)
        }
    };
    let ratio = |value: Option<f64>| {
        value.map_or_else(|| "—".to_string(), |ratio| format!("{ratio:.2}×"))
    };
    let relative = stats
        .relative_pct
        .map_or_else(|| "—".to_string(), format_pct);
    col()
        .key("chart/compare/stats")
        .w_full()
        .gap(4.0)
        .child(
            row()
                .key("chart/compare/stats/counts")
                .w_full()
                .gap(6.0)
                .items_start()
                .child(compare_stat(
                    t,
                    "up",
                    crate::t!("chart.compare_up"),
                    count(stats.counter_up),
                ))
                .child(compare_stat(
                    t,
                    "down",
                    crate::t!("chart.compare_down"),
                    count(stats.counter_down),
                ))
                .child(compare_stat(
                    t,
                    "relative",
                    crate::t!("chart.compare_relative"),
                    relative,
                )),
        )
        .child(
            row()
                .key("chart/compare/stats/volume")
                .w_full()
                .gap(6.0)
                .items_start()
                .child(compare_stat(
                    t,
                    "volume_up",
                    crate::t!("chart.compare_volume_up"),
                    ratio(stats.up_volume_ratio),
                ))
                .child(compare_stat(
                    t,
                    "volume_down",
                    crate::t!("chart.compare_volume_down"),
                    ratio(stats.down_volume_ratio),
                )),
        )
}

fn compare_stat(t: &AppTheme, field: &str, label: &'static str, value: String) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(value)
                .key(format!("chart/compare/stats/{field}"))
                .font(VALUE)
                .color(t.text)
                .truncate(),
        )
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

fn compare_panel(
    t: &AppTheme,
    key: &str,
    name: &str,
    slots: PlotSlots,
    hover: Option<usize>,
    up: Color,
    down: Color,
    measure: bool,
) -> El {
    let key: String = key.into();
    col()
        .key(key.clone())
        .w_full()
        .gap(COMPARE_VOL_GAP)
        .child(
            text(name.to_string())
                .key(format!("{key}/name"))
                .font(ui::CAPTION)
                .color(t.muted)
                .w_full()
                .truncate(),
        )
        .child(candle_card(
            t,
            &format!("{key}/candles"),
            slots.clone(),
            hover,
            up,
            down,
            COMPARE_CANDLE_H,
            measure,
        ))
        .child(volume_card(
            t,
            &format!("{key}/volume"),
            slots,
            hover,
            up,
            down,
            COMPARE_VOL_H,
        ))
}

/// The candle the header describes and its slot: the pointed one, or the newest one when the
/// pointer is off the plot.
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

/// The five fields of the candle being read, in the order every chart reads them.
fn stats(t: &AppTheme, candle: &Candle) -> El {
    row()
        .key("chart/stats")
        .w_full()
        .gap(6.0)
        .items_start()
        .child(stat(t, "open", crate::t!("chart.open"), &candle.open))
        .child(stat(t, "high", crate::t!("chart.high"), &candle.high))
        .child(stat(t, "low", crate::t!("chart.low"), &candle.low))
        .child(stat(t, "close", crate::t!("chart.close"), &candle.close))
}

fn stat(t: &AppTheme, field: &str, label: &'static str, value: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(format_price(value))
                .key(format!("chart/stat/{field}"))
                .font(VALUE)
                .color(t.text)
                .truncate(),
        )
}

/// The pointed candle's two volume figures: turnover (quote asset) on the left, traded volume
/// (base asset) on the right. Both are numbers; the histogram below charts the base volume.
fn volume(t: &AppTheme, candle: &Candle) -> El {
    row()
        .key("chart/volume")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(figure(
            t,
            "turnover",
            crate::t!("chart.turnover"),
            &candle.quote_volume,
        ))
        .child(figure(t, "base", crate::t!("chart.volume"), &candle.volume))
}

fn figure(t: &AppTheme, field: &str, label: &'static str, raw: &str) -> El {
    let shown = if raw.trim().is_empty() {
        "—".to_string()
    } else {
        format_volume(raw)
    };
    row()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .center_y()
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(shown)
                .key(format!("chart/volume/{field}"))
                .font(ui::CAPTION.mono())
                .color(t.text)
                .truncate(),
        )
}

fn plots(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
    let n = chart.candles.len();
    let hover = chart.hover.filter(|i| *i < n);
    let slots = PlotSlots::Full(Rc::new(chart.candles.clone()));
    let plot = col()
        .key("chart/plot")
        .role("img")
        .label(crate::tf!(
            "chart.candles",
            &[("pair", &chart.row.title())]
        ))
        .focusable(true)
        .w_full()
        .gap(VOL_GAP);
    scrub(plot, n)
        .child(candle_card(
            t,
            "chart/candles",
            slots.clone(),
            hover,
            up,
            down,
            PLOT_H,
            true,
        ))
        .child(volume_card(
            t,
            "chart/volume",
            slots,
            hover,
            up,
            down,
            VOL_H,
        ))
}

/// The pointer, drag and arrow-key scrubbing every plot shares: the same horizontal slot in
/// either card selects the candle, and leaving puts the newest one back on show.
fn scrub(plot: El, n: usize) -> El {
    plot.on_pointer_move_local(move |s: &mut State, p, _| {
        if let Some(at) = slot_at(p.x, p.w, n) {
            s.hover_chart(Some(at));
        }
    })
    // A finger or a held mouse drags across either card to read candle after candle; a
    // pointer that leaves puts the newest back on show.
    .on_drag(move |s: &mut State, d: &mut Drag, _| {
        if let Some(at) = slot_at(d.x, d.w, n) {
            s.hover_chart(Some(at));
        }
    })
    .touch_drag_axis(true)
    .claims_drag_axis(true)
    .on_hover_change(|s: &mut State, inside, _| {
        if !inside {
            s.hover_chart(None);
        }
    })
    .on_key(move |s: &mut State, ev: &KeyEvent, _| {
        if n == 0 {
            return false;
        }
        let current = s
            .chart
            .as_ref()
            .and_then(|chart| chart.hover)
            .unwrap_or(n - 1);
        match ev.key {
            Key::Left => {
                s.hover_chart(Some(current.saturating_sub(1)));
                true
            }
            Key::Right => {
                s.hover_chart(Some((current + 1).min(n - 1)));
                true
            }
            _ => false,
        }
    })
}

fn candle_card(
    t: &AppTheme,
    key: &str,
    slots: PlotSlots,
    hover: Option<usize>,
    up: Color,
    down: Color,
    height: f32,
    measure: bool,
) -> El {
    let key: String = key.into();
    let n = slots.len();
    let ink_slots = slots;
    let mut area = el().key(format!("{key}/area")).w_full().h_full();
    if measure {
        // The date label centres on the pointed candle's line.
        area = area.on_layout(|s: &mut State, [_, _, width, _]| s.measure_chart(width));
    }
    let area = area
        .child(
            canvas_with(move |size, _scale| marks(&ink_slots, size, up, down))
                .key(format!("{key}/ink"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .a11y_hidden()
                .role("presentation"),
        )
        .child(highlight_columns(
            t,
            format!("{key}/columns"),
            n,
            hover,
        ));
    el()
        .key(key)
        .w_full()
        .h(height)
        .px(PLOT_PAD_X)
        .fill(t.sunken)
        .child(area)
}

/// One equal slot per candle, tinting the column being read. The cards themselves take the
/// pointer, so these slots only paint; a slot's centre is the candle's centre.
fn highlight_columns(t: &AppTheme, key: String, n: usize, hover: Option<usize>) -> El {
    let mut columns = row()
        .key(key)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    if n == 0 {
        return columns;
    }
    for i in 0..n {
        let mut column = el().a11y_hidden().w_frac(1.0 / n as f32).h_full().center();
        if hover == Some(i) {
            column = column.child(el().w(1.0).h_full().fill(t.text.alpha(0.22)));
        }
        columns = columns.child(column);
    }
    columns
}

fn volume_card(
    t: &AppTheme,
    key: &str,
    slots: PlotSlots,
    hover: Option<usize>,
    up: Color,
    down: Color,
    height: f32,
) -> El {
    let key: String = key.into();
    let line = t.text.alpha(0.22);
    el()
        .key(format!("{key}/plot"))
        .w_full()
        .h(height)
        .px(PLOT_PAD_X)
        .fill(t.sunken)
        .child(
            el()
                .key(format!("{key}/area"))
                .w_full()
                .h_full()
                .child(
                    canvas_with(move |size, _scale| {
                        volume_marks(&slots, hover, size, up, down, line)
                    })
                    .key(format!("{key}/bars"))
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .a11y_hidden()
                    .role("presentation"),
                ),
        )
}

/// One series' candles in plot slots. The single chart and the compare view's pair use the
/// full series; the benchmark uses aligned slots with `None` where BTC has no bar.
#[derive(Clone)]
enum PlotSlots {
    Full(Rc<Vec<Candle>>),
    Sparse(Rc<Vec<Option<Candle>>>),
}

impl PlotSlots {
    fn len(&self) -> usize {
        match self {
            PlotSlots::Full(candles) => candles.len(),
            PlotSlots::Sparse(slots) => slots.len(),
        }
    }

    fn at(&self, index: usize) -> Option<&Candle> {
        match self {
            PlotSlots::Full(candles) => candles.get(index),
            PlotSlots::Sparse(slots) => slots.get(index).and_then(|slot| slot.as_ref()),
        }
    }
}

/// Which equal candle slot a local x falls in, once the card's horizontal padding is removed;
/// a pointer over the padding still resolves to the nearest end candle.
fn slot_at(x: f32, w: f32, n: usize) -> Option<usize> {
    let plot_w = w - 2.0 * PLOT_PAD_X;
    if n == 0 || !(plot_w > 0.0) {
        return None;
    }
    let at = ((x - PLOT_PAD_X) / plot_w * n as f32)
        .floor()
        .clamp(0.0, n as f32 - 1.0);
    Some(at as usize)
}

/// One wick and one body per candle. Coordinates are points, so a wick is one point wide
/// whatever the plot's size.
fn marks(slots: &PlotSlots, size: [f32; 2], up: Color, down: Color) -> Shape {
    let [w, h] = size;
    let mut shape = Shape::new();
    let n = slots.len();
    if !(w > 0.0 && h > 0.0) || n == 0 {
        return shape;
    }
    let Some((lo, hi)) = range(slots) else {
        return shape;
    };
    let span = (hi - lo).max(1e-9);
    let band = w / n as f32;
    // A year series is short, so its slots are wide; the cap only keeps one candle sane.
    let body_w = (band * 0.62).clamp(1.5, 24.0);
    let y_of = |v: f32| h - (v - lo) / span * h;
    for i in 0..n {
        let Some(candle) = slots.at(i) else {
            continue;
        };
        let (open, high, low, close) = (
            value(&candle.open),
            value(&candle.high),
            value(&candle.low),
            value(&candle.close),
        );
        if !(open.is_finite() && high.is_finite() && low.is_finite() && close.is_finite()) {
            continue;
        }
        let color = if close >= open { up } else { down };
        let cx = band * (i as f32 + 0.5);
        let top = y_of(high);
        shape = shape.rect(
            [cx - 0.5, top, 1.0, (y_of(low) - top).max(1.0)],
            color,
        );
        let body_top = y_of(open.max(close));
        shape = shape.rect(
            [
                cx - body_w * 0.5,
                body_top,
                body_w,
                (y_of(open.min(close)) - body_top).max(1.0),
            ],
            color,
        );
    }
    shape
}

/// One bar per candle for its volume, scaled to the series' largest bar, plus the locator line
/// on the pointed candle. Bars are solid: the locator marks the pointed one, nothing masks
/// the rest.
fn volume_marks(
    slots: &PlotSlots,
    hover: Option<usize>,
    size: [f32; 2],
    up: Color,
    down: Color,
    line: Color,
) -> Shape {
    let [w, h] = size;
    let mut shape = Shape::new();
    let n = slots.len();
    if !(w > 0.0 && h > 0.0) || n == 0 {
        return shape;
    }
    let volumes: Vec<Option<f32>> = (0..n)
        .map(|i| {
            slots.at(i).map(|candle| {
                let v = value(&candle.volume);
                if v.is_finite() { v.max(0.0) } else { 0.0 }
            })
        })
        .collect();
    let max = volumes
        .iter()
        .flatten()
        .copied()
        .fold(0.0f32, f32::max);
    if max <= 0.0 {
        return shape;
    }
    // A few points of headroom keep the tallest bar off the card's edge.
    let top_pad = 3.0;
    let slot = w / n as f32;
    let bar_w = (slot * 0.62).clamp(1.5, 24.0);
    for (i, volume) in volumes.iter().enumerate() {
        let (Some(candle), Some(volume)) = (slots.at(i), *volume) else {
            continue;
        };
        let open = value(&candle.open);
        let close = value(&candle.close);
        let color = if close >= open { up } else { down };
        let bar_h = (volume / max * (h - top_pad)).max(0.0);
        let centre = slot * (i as f32 + 0.5);
        shape = shape.rect(
            [centre - bar_w * 0.5, h - bar_h, bar_w, bar_h.max(1.0)],
            color,
        );
    }
    // The same locator the candle card draws, continued through the histogram.
    if let Some(i) = hover.filter(|i| *i < n) {
        let x = (slot * (i as f32 + 0.5)).floor();
        shape = shape.rect([x, 0.0, 1.0, h], line);
    }
    shape
}

/// The plotted range with its headroom, so a wick stays off the card's edge.
fn range(slots: &PlotSlots) -> Option<(f32, f32)> {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for i in 0..slots.len() {
        let Some(candle) = slots.at(i) else {
            continue;
        };
        for raw in [&candle.high, &candle.low] {
            let v = value(raw);
            if v.is_finite() {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    // A little headroom top and bottom keeps a wick off the card's edge.
    let pad = ((hi - lo).abs().max(hi.abs() * 1e-4) * 0.08).max(1e-9);
    Some((lo - pad, hi + pad))
}

fn value(raw: &str) -> f32 {
    raw.trim().parse().unwrap_or(f32::NAN)
}

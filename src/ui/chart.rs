//! The K-line modal: five candle fields and the candles themselves, for one pair at one
//! interval. Opened by tapping a row on either list page.

use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Align, Color, Drag, El, Key, KeyEvent, LineCap, Shape, StrokeStyle, TextStyle, canvas_with,
    col, el, row, text,
};

use crate::app::{ChartPhase, ChartState, State};
use crate::model::{
    Candle, Interval, format_date, format_price, format_volume, format_year,
};
use crate::theme::{AppTheme, change_colors};
use crate::ui::{self, icons};

/// The candle plot's height in points. The loading and failure states keep the whole body, so
/// the panel does not jump when the series lands.
const PLOT_H: f32 = 168.0;
/// The volume histogram under the candles: its height and the gap between the two cards.
const VOL_H: f32 = 44.0;
const VOL_GAP: f32 = 8.0;
/// The ready body's height: stats, volume row, the two plots, the date row and their gaps.
/// Loading and failure use it so switching phases cannot resize the panel.
const BODY_H: f32 = 336.0;
const VALUE: TextStyle = TextStyle::new(12.0, 600.0).mono();

/// The price box the pointed level puts on the plot's edge: its height, the width it needs
/// before a candle is too close to that edge to keep the box on that side, and the edge margin.
const READOUT_H: f32 = 20.0;
const READOUT_W: f32 = 92.0;
const READOUT_INSET: f32 = 6.0;

/// The date under the plot: a fixed box kept centred on the pointed candle's vertical line, so
/// the text can be placed without measuring it.
const DATE_W: f32 = 82.0;
const DATE_H: f32 = 18.0;
/// How far the date may lean past the plot towards the panel's padding, so the newest and
/// oldest candles can still keep it centred on their line.
const DATE_OVERFLOW: f32 = 12.0;

pub fn sheet(s: &State, t: &AppTheme) -> El {
    let Some(chart) = &s.chart else {
        return el().key("chart/absent");
    };
    let (up, down) = change_colors(t, s.up_color());
    let panel = col()
        .key("chart/panel")
        .w_frac(0.9)
        .gap(14.0)
        .padding(18.0)
        .radius(20.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .shadow(12.0, 34.0, t.shadow)
        .modal(true, |s: &mut State| s.close_chart())
        .modal_scope("phone")
        .on_escape(|s: &mut State, _| s.close_chart())
        .child(head(s, t, chart))
        .child(intervals(s, t))
        .child(body(t, chart, up, down));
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
    row()
        .key("chart/head")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(ui::coin_avatar(s, t, "chart/icon", &chart.row.base))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(chart.row.pair().display())
                        .font(ui::HEADING)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(chart.row.exchange.name())
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        )
        .child(ui::soft_icon(
            t,
            "chart/close",
            crate::t!("common.close"),
            icons::close(13.0, t.muted),
            false,
            |s: &mut State| s.close_chart(),
        ))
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
    // The five figures under the header are the candle being read: the pointed one while the
    // pointer is over the plot, the newest when it leaves. The plot's readout repeats only the
    // one price level the pointer is at, at that price's height.
    match (&chart.phase, read(chart)) {
        (ChartPhase::Ready, Some((index, candle))) => col()
            .key("chart/data")
            .w_full()
            .gap(12.0)
            .child(stats(t, candle))
            .child(volume(t, candle))
            .child(plots(t, chart, index, up, down))
            .child(date(t, chart, index, candle)),
        (ChartPhase::Failed(error), _) => col()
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
            ),
        _ => col()
            .key("chart/data")
            .w_full()
            .h(BODY_H)
            .center()
            .child(
                text(crate::t!("chart.loading"))
                    .font(ui::BODY)
                    .color(t.muted),
            ),
    }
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
        (centre - DATE_W * 0.5).clamp(-DATE_OVERFLOW, width - DATE_W + DATE_OVERFLOW)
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
        .items_start()
        .child(figure(
            t,
            "turnover",
            crate::t!("chart.turnover"),
            &candle.quote_volume,
        ))
        .child(figure(t, "base", crate::t!("chart.volume"), &candle.volume))
}

fn figure(t: &AppTheme, field: &str, label: &'static str, raw: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(format_volume(raw))
                .key(format!("chart/volume/{field}"))
                .font(ui::CAPTION.mono())
                .color(t.text)
                .truncate(),
        )
}

fn plots(t: &AppTheme, chart: &ChartState, index: usize, up: Color, down: Color) -> El {
    let candles = Rc::new(chart.candles.clone());
    let n = candles.len();
    let hover = chart.hover.filter(|i| *i < n);

    // One equal slot per candle, tinting the column being read. The cards themselves take the
    // pointer, so these slots only paint; a slot's centre is the candle's centre.
    let mut columns = row()
        .key("chart/columns")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    for i in 0..n {
        let mut column = el().a11y_hidden().w_frac(1.0 / n as f32).h_full().center();
        if hover == Some(i) {
            column = column
                .fill(t.text.alpha(0.07))
                .child(el().w(1.0).h_full().fill(t.text.alpha(0.22)));
        }
        columns = columns.child(column);
    }

    let mut candle_card = el()
        .key("chart/candles")
        .w_full()
        .h(PLOT_H)
        .radius(12.0)
        .fill(t.sunken)
        .clip_soft(12.0)
        .child(
            canvas_with({
                let candles = candles.clone();
                move |size, _scale| marks(&candles, size, up, down)
            })
            .key("chart/candles/ink")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .a11y_hidden()
                .role("presentation"),
        )
        .child(columns);
    // The readout needs the plot's measured width: it sits at the plot's edge.
    if chart.plot_w > 0.0 {
        if let Some(level) = chart.level {
            if let Some(candle) = chart.candles.get(index) {
                candle_card = candle_card.child(readout(t, chart, index, candle, level));
            }
        }
    }

    let line = t.text.alpha(0.22);
    let pointer_candles = candles.clone();
    let drag_candles = candles.clone();
    let volume_card = el()
        .key("chart/volume/plot")
        .w_full()
        .h(VOL_H)
        .radius(12.0)
        .fill(t.sunken)
        .clip_soft(12.0)
        .child(
            canvas_with({
                let candles = candles.clone();
                move |size, _scale| volume_marks(&candles, hover, size, up, down, line)
            })
            .key("chart/volume/bars")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .a11y_hidden()
            .role("presentation"),
        );

    col()
        .key("chart/plot")
        .role("img")
        .label(crate::tf!(
            "chart.candles",
            &[("pair", &chart.row.pair().display())]
        ))
        .focusable(true)
        .w_full()
        .gap(VOL_GAP)
        // The plot's width decides which side of the hovered candle the readout box fits on.
        .on_layout(|s: &mut State, [_, _, width, _]| s.measure_chart(width))
        // The pointer's column picks the candle in either card; only over the candle card does
        // its height name one of that candle's price levels, so the volume names no price.
        .on_pointer_move_local(move |s: &mut State, p, _| {
            if n == 0 || !(p.w > 0.0 && p.h > 0.0) {
                return;
            }
            let at = ((p.x / p.w * n as f32).floor().clamp(0.0, n as f32 - 1.0)) as usize;
            // The level is the candle's own price ladder; over the volume no level is named.
            let level = (p.y < PLOT_H).then(|| price_level(&pointer_candles, at, p.y));
            s.read_chart(at, level);
        })
        // A finger or a held mouse drags across either card to read candle after candle; a
        // pointer that leaves puts the newest back on show.
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if n == 0 || !(d.w > 0.0 && d.h > 0.0) {
                return;
            }
            let at = ((d.x / d.w * n as f32).floor().clamp(0.0, n as f32 - 1.0)) as usize;
            let level = (d.y < PLOT_H).then(|| price_level(&drag_candles, at, d.y));
            s.read_chart(at, level);
        })
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .on_hover_change(|s: &mut State, inside, _| {
            if !inside {
                s.hover_chart(None);
            }
        })
        .on_key(|s: &mut State, ev: &KeyEvent, _| {
            let len = s.chart.as_ref().map_or(0, |chart| chart.candles.len());
            if len == 0 {
                return false;
            }
            let current = s
                .chart
                .as_ref()
                .and_then(|chart| chart.hover)
                .unwrap_or(len - 1);
            match ev.key {
                Key::Left => {
                    s.hover_chart(Some(current.saturating_sub(1)));
                    true
                }
                Key::Right => {
                    s.hover_chart(Some((current + 1).min(len - 1)));
                    true
                }
                Key::Up => {
                    s.shift_chart_level(-1);
                    true
                }
                Key::Down => {
                    s.shift_chart_level(1);
                    true
                }
                _ => false,
            }
        })
        .child(candle_card)
        .child(volume_card)
}

/// The pointed candle's level at height `y` in the candle card, highest first. The split is
/// the candle's own price ladder, not equal bands: above its high is the high, then the higher
/// of open and close, then the lower, and the low from there down.
fn price_level(candles: &[Candle], index: usize, y: f32) -> u8 {
    let Some(candle) = candles.get(index) else {
        return 0;
    };
    let Some((lo, hi)) = range(candles) else {
        return 0;
    };
    let span = (hi - lo).max(1e-9);
    let level_y = |raw: &str| {
        let v = value(raw);
        if v.is_finite() {
            (hi - v) / span * PLOT_H
        } else {
            PLOT_H
        }
    };
    let high = level_y(&candle.high);
    let open = level_y(&candle.open);
    let close = level_y(&candle.close);
    let (second, third) = (open.min(close), open.max(close));
    if y <= high {
        0
    } else if y <= second {
        1
    } else if y <= third {
        2
    } else {
        3
    }
}

/// The pointed candle's four prices, highest first. The middle two follow the candle's
/// direction: a rising candle's second is its close, a falling one's is its open.
fn level_raw(candle: &Candle, level: u8) -> &str {
    let up = value(&candle.close) >= value(&candle.open);
    match level {
        0 => &candle.high,
        1 if up => &candle.close,
        1 => &candle.open,
        2 if up => &candle.open,
        2 => &candle.close,
        _ => &candle.low,
    }
}

/// Test hook: the four levels' heights in the candle card, highest first.
#[cfg(test)]
pub(crate) fn level_heights(candles: &[Candle], index: usize) -> [f32; 4] {
    let Some(candle) = candles.get(index) else {
        return [0.0; 4];
    };
    let mut out = [0.0; 4];
    for (rank, slot) in out.iter_mut().enumerate() {
        *slot = row_y(candles, level_raw(candle, rank as u8)).unwrap_or(0.0) * PLOT_H;
    }
    out
}

/// The price readout over the candles: the pointed level's price in a box on the plot's edge,
/// clear of the candles in the middle, joined to the pointed candle by a dashed leader. Which
/// field the price is reads from the leader's height, so the box carries no name. A candle too
/// close to the right edge puts the box on the left instead.
fn readout(t: &AppTheme, chart: &ChartState, index: usize, candle: &Candle, level: u8) -> El {
    let raw = level_raw(candle, level);
    let y = row_y(&chart.candles, raw)
        .map_or(PLOT_H * 0.5, |fraction| fraction * PLOT_H)
        .clamp(READOUT_H * 0.5, PLOT_H - READOUT_H * 0.5);
    let top = y - READOUT_H * 0.5;
    let n = chart.candles.len();
    let width = chart.plot_w;
    let centre = if n == 0 {
        0.0
    } else {
        (index as f32 + 0.5) / n as f32 * width
    };
    // The box sits on the plot's edge, away from the candles in the middle: right unless the
    // pointed candle is too close to that edge for the box to fit.
    let right = centre + READOUT_INSET + READOUT_W <= width;
    let line_color = t.muted.alpha(0.7);

    // The leader runs from the pointed candle out to the edge the box occupies.
    let line = canvas_with(move |size, _scale| {
        let w = size[0];
        let cx = if n == 0 {
            0.0
        } else {
            (index as f32 + 0.5) / n as f32 * w
        };
        let from_x = if right { cx } else { 0.0 };
        let to_x = if right { w } else { cx };
        Shape::new().stroke_styled(
            [[from_x, y], [to_x, y]],
            false,
            1.0,
            StrokeStyle::new()
                .with_cap(LineCap::Butt)
                .with_dash_array([3.0, 3.0]),
            line_color,
        )
    })
    .key("chart/readout/line")
    .absolute(0.0, 0.0)
    .w_full()
    .h_full()
    .a11y_hidden()
    .role("presentation");

    let mut tag = row()
        .key("chart/readout")
        .h(READOUT_H)
        .max_w((width - READOUT_INSET * 2.0).max(48.0))
        .px(6.0)
        .radius(6.0)
        .fill(t.surface)
        .border(1.0, t.line_strong)
        .shadow(2.0, 6.0, t.shadow)
        .center_y();
    tag = if right {
        tag.pin(None, Some(top), Some(READOUT_INSET), None)
    } else {
        tag.pin(Some(READOUT_INSET), Some(top), None, None)
    };
    let value = text(format_price(raw))
        .key("chart/readout/value")
        .font(VALUE)
        .color(t.text)
        .min_w(0.0)
        .truncate();

    el()
        .key("chart/readout-layer")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .child(line)
        .child(tag.child(value))
}

/// One wick and one body per candle. Coordinates are points, so a wick is one point wide
/// whatever the plot's size.
fn marks(candles: &[Candle], size: [f32; 2], up: Color, down: Color) -> Shape {
    let [w, h] = size;
    let mut shape = Shape::new();
    if !(w > 0.0 && h > 0.0) || candles.is_empty() {
        return shape;
    }
    let Some((lo, hi)) = range(candles) else {
        return shape;
    };
    let span = (hi - lo).max(1e-9);
    let band = w / candles.len() as f32;
    // A year series is short, so its slots are wide; the cap only keeps one candle sane.
    let body_w = (band * 0.62).clamp(1.5, 24.0);
    let y_of = |v: f32| h - (v - lo) / span * h;
    for (i, candle) in candles.iter().enumerate() {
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
/// on the pointed candle. Bars keep the candle's colour and dim while another candle is read.
fn volume_marks(
    candles: &[Candle],
    hover: Option<usize>,
    size: [f32; 2],
    up: Color,
    down: Color,
    line: Color,
) -> Shape {
    let [w, h] = size;
    let mut shape = Shape::new();
    if !(w > 0.0 && h > 0.0) || candles.is_empty() {
        return shape;
    }
    let volumes: Vec<f32> = candles
        .iter()
        .map(|candle| {
            let v = value(&candle.volume);
            if v.is_finite() { v.max(0.0) } else { 0.0 }
        })
        .collect();
    let max = volumes.iter().copied().fold(0.0f32, f32::max);
    if max <= 0.0 {
        return shape;
    }
    // A few points of headroom keep the tallest bar off the card's edge.
    let top_pad = 3.0;
    let slot = w / candles.len() as f32;
    let bar_w = (slot * 0.62).clamp(1.5, 24.0);
    for (i, candle) in candles.iter().enumerate() {
        let open = value(&candle.open);
        let close = value(&candle.close);
        let color = if close >= open { up } else { down };
        let color = if hover.is_some() && hover != Some(i) {
            color.alpha(0.6)
        } else {
            color
        };
        let bar_h = (volumes[i] / max * (h - top_pad)).max(0.0);
        let centre = slot * (i as f32 + 0.5);
        shape = shape.rect(
            [centre - bar_w * 0.5, h - bar_h, bar_w, bar_h.max(1.0)],
            color,
        );
    }
    // The same locator the candle card draws, continued through the histogram.
    if let Some(i) = hover.filter(|i| *i < candles.len()) {
        let x = (slot * (i as f32 + 0.5)).floor();
        shape = shape.rect([x, 0.0, 1.0, h], line);
    }
    shape
}

/// The plotted range with its headroom, shared by the candle canvas and the readout line so a
/// price sits at the same height in both.
fn range(candles: &[Candle]) -> Option<(f32, f32)> {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for candle in candles {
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
    // A little headroom top and bottom keeps a wick off the rounded edge.
    let pad = ((hi - lo).abs().max(hi.abs() * 1e-4) * 0.08).max(1e-9);
    Some((lo - pad, hi + pad))
}

/// One price's height in the plot as a fraction from the top, with the same range the candles
/// are drawn in.
fn row_y(candles: &[Candle], raw: &str) -> Option<f32> {
    let (lo, hi) = range(candles)?;
    let v = value(raw);
    if !v.is_finite() {
        return None;
    }
    Some(((hi - v) / (hi - lo)).clamp(0.0, 1.0))
}

fn value(raw: &str) -> f32 {
    raw.trim().parse().unwrap_or(f32::NAN)
}

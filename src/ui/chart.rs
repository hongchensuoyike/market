//! The K-line modal: five candle fields and the candles themselves, for one pair at one
//! interval. Opened by tapping a row on either list page.

use std::cell::Cell;
use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Align, Color, Drag, El, Key, KeyEvent, Live, Shape, TextStyle, canvas_with, col, el, row, text,
};

use crate::app::{ChartPhase, ChartState, State};
use crate::model::{Candle, Interval, format_price, format_volume};
use crate::theme::{AppTheme, change_colors};
use crate::ui::{self, icons};

/// The plot's height in points. The loading and failure states keep it, so the panel does not
/// jump when the series lands.
const PLOT_H: f32 = 168.0;
/// The ready body's height: stats, volume row, their gaps and the plot. Loading and failure
/// use it so switching phases cannot resize the panel.
const BODY_H: f32 = 236.0;
const VALUE: TextStyle = TextStyle::new(12.0, 600.0).mono();
/// The floating readout over the plot: its width, and the margins that keep it inside the
/// plot's rounded corners.
const READOUT_W: f32 = 158.0;
const READOUT_INSET: f32 = 6.0;
const READOUT_TOP: f32 = 8.0;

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
    }
}

fn body(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
    // The row under the header is the market's newest candle and never follows the pointer;
    // the pointer reads a candle in the floating readout over the plot instead.
    match (&chart.phase, chart.candles.last()) {
        (ChartPhase::Ready, Some(last)) => col()
            .key("chart/data")
            .w_full()
            .gap(12.0)
            .child(stats(t, last))
            .child(volume(t, last))
            .child(plot(t, chart, up, down)),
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

/// The five fields of the newest candle, in the order every chart reads them.
fn stats(t: &AppTheme, candle: &Candle) -> El {
    row()
        .key("chart/stats")
        .w_full()
        .gap(6.0)
        .items_start()
        .child(stat(t, crate::t!("chart.open"), &candle.open))
        .child(stat(t, crate::t!("chart.high"), &candle.high))
        .child(stat(t, crate::t!("chart.low"), &candle.low))
        .child(stat(t, crate::t!("chart.close"), &candle.close))
}

fn stat(t: &AppTheme, label: &'static str, value: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(format_price(value))
                .font(VALUE)
                .color(t.text)
                .truncate(),
        )
}

fn volume(t: &AppTheme, candle: &Candle) -> El {
    row()
        .key("chart/volume")
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(crate::t!("chart.volume")).font(ui::MICRO).color(t.faint))
        .child(
            text(format_volume(&candle.volume))
                .font(ui::CAPTION.mono())
                .color(t.text)
                .grow(1.0)
                .align(Align::End)
                .truncate(),
        )
}

fn plot(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
    let candles = chart.candles.clone();
    let n = candles.len();
    let hover = chart.hover.filter(|i| *i < n);
    let grid = t.line;

    // One equal slot per candle: its hover target, its press target on a tap, and the tint
    // that marks the candle being read. The slots tile the plot, so a slot's centre is the
    // candle's centre.
    let mut bands = row()
        .key("chart/bands")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    for i in 0..n {
        let mut band = el().a11y_hidden().w_frac(1.0 / n as f32).h_full().center();
        if hover == Some(i) {
            band = band
                .fill(t.text.alpha(0.07))
                .child(el().w(1.0).h_full().fill(t.text.alpha(0.22)));
        }
        band = band
            .on_hover(move |s: &mut State| s.hover_chart(Some(i)))
            .on_press(move |s: &mut State| s.hover_chart(Some(i)));
        bands = bands.child(band);
    }

    // The readout floats above the candle being read. Its x is laid out here from the last
    // measured plot width and refreshed from the live offset once layout reports a new one,
    // so a resize moves it without a rebuild. It is paint-only on purpose: following the
    // pointer must not re-lay-out the chart.
    let slot = readout_slot();
    let width = slot.borrow().width.get();
    let x = slot.borrow().x.clone();
    if let Some(i) = hover {
        slot.borrow().x.set([readout_left(width, i, n), READOUT_TOP]);
    }
    let layout_slot = Rc::clone(&slot);
    let readout = hover.map(|i| readout(t, &candles[i], &x));
    let mut plot = el()
        .key("chart/plot")
        .role("img")
        .label(crate::tf!(
            "chart.candles",
            &[("pair", &chart.row.pair().display())]
        ))
        .focusable(true)
        .w_full()
        .h(PLOT_H)
        .radius(12.0)
        .fill(t.sunken)
        .clip_soft(12.0)
        .on_layout_any(move |rect, tx| {
            let mut slot = layout_slot.borrow_mut();
            slot.width.set(rect[2]);
            if let Some(i) = hover {
                slot.x.set([readout_left(rect[2], i, n), READOUT_TOP]);
                tx.live_only();
            }
        })
        // A finger or a held mouse drags across the plot to read candle after candle; a
        // pointer that leaves puts the newest back on show.
        .on_drag(move |s: &mut State, d: &mut Drag, _| {
            if n == 0 || !(d.w > 0.0) {
                return;
            }
            let at = (d.x / d.w * n as f32).floor().clamp(0.0, n as f32 - 1.0);
            s.hover_chart(Some(at as usize));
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
                _ => false,
            }
        })
        .child(
            canvas_with(move |size, _scale| marks(&candles, size, grid, up, down))
                .key("chart/candles")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .a11y_hidden()
                .role("presentation"),
        )
        .child(bands);
    if let Some(readout) = readout {
        plot = plot.child(readout);
    }
    plot
}

/// One live x for the readout, plus the plot width its position is derived from.
struct ReadoutSlot {
    width: Cell<f32>,
    x: Live<[f32; 2]>,
}

impl ReadoutSlot {
    fn new() -> Self {
        Self {
            width: Cell::new(0.0),
            x: Live::new([READOUT_INSET, READOUT_TOP]),
        }
    }
}

fn readout_slot() -> Rc<std::cell::RefCell<ReadoutSlot>> {
    rune::runtime_slot(ReadoutSlot::new, None)
}

/// The readout's left edge in plot points: centred on candle `i`, kept inside the rounded
/// plot. A zero width (before the first layout) pins it to the inset.
fn readout_left(width: f32, i: usize, n: usize) -> f32 {
    let center = (i as f32 + 0.5) / n.max(1) as f32 * width;
    let last = (width - READOUT_W - READOUT_INSET).max(READOUT_INSET);
    (center - READOUT_W * 0.5).clamp(READOUT_INSET, last)
}

/// The four prices of the candle under the pointer, in a card that sits over the plot. The
/// label goes above its value so a long English label cannot squeeze the number out.
fn readout(t: &AppTheme, candle: &Candle, x: &Live<[f32; 2]>) -> El {
    col()
        .key("chart/readout")
        .absolute(0.0, 0.0)
        .w(READOUT_W)
        .gap(4.0)
        .padding(8.0)
        .radius(9.0)
        // Deliberately see-through: the candles behind the card stay visible, and the card
        // reads as an overlay rather than a panel punched out of the chart.
        .fill(t.surface.alpha(0.5))
        .border(1.0, t.line_strong)
        .live_offset(x)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(field(t, crate::t!("chart.open"), &candle.open))
                .child(field(t, crate::t!("chart.high"), &candle.high)),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(field(t, crate::t!("chart.low"), &candle.low))
                .child(field(t, crate::t!("chart.close"), &candle.close)),
        )
}

fn field(t: &AppTheme, label: &'static str, value: &str) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(text(label).font(ui::MICRO).color(t.faint).truncate())
        .child(
            text(format_price(value))
                .font(TextStyle::new(10.5, 600.0).mono())
                .color(t.muted)
                .truncate(),
        )
}

/// One wick and one body per candle, plus three faint gridlines. Coordinates are points, so a
/// wick is one point wide whatever the plot's size.
fn marks(candles: &[Candle], size: [f32; 2], grid: Color, up: Color, down: Color) -> Shape {
    let [w, h] = size;
    let mut shape = Shape::new();
    if !(w > 0.0 && h > 0.0) || candles.is_empty() {
        return shape;
    }
    for step in 1..4 {
        let y = (h * step as f32 / 4.0).floor();
        shape = shape.rect([0.0, y, w, 1.0], grid);
    }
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
        return shape;
    }
    // A little headroom top and bottom keeps a wick off the rounded edge.
    let pad = ((hi - lo).abs().max(hi.abs() * 1e-4) * 0.08).max(1e-9);
    let (lo, hi) = (lo - pad, hi + pad);
    let span = (hi - lo).max(1e-9);
    let band = w / candles.len() as f32;
    let body_w = (band * 0.62).clamp(1.5, 16.0);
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

fn value(raw: &str) -> f32 {
    raw.trim().parse().unwrap_or(f32::NAN)
}

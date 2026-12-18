//! The candle and volume cards, their shared pointer scrubbing and the slot geometry.

use std::rc::Rc;

use rune::{Color, Drag, El, Key, KeyEvent, canvas_with, col, el, row, text};

use crate::app::{ChartState, State};
use crate::model::Candle;
use crate::theme::AppTheme;
use crate::ui;

use super::ink::{marks, volume_marks};
use super::{
    COMPARE_CANDLE_H, COMPARE_VOL_GAP, COMPARE_VOL_H, PLOT_H, PLOT_PAD_X,
    VOL_GAP, VOL_H,
};

pub(super) fn compare_panel(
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

pub(super) fn plots(t: &AppTheme, chart: &ChartState, up: Color, down: Color) -> El {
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
pub(super) fn scrub(plot: El, n: usize) -> El {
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
pub(super) enum PlotSlots {
    Full(Rc<Vec<Candle>>),
    Sparse(Rc<Vec<Option<Candle>>>),
}

impl PlotSlots {
    pub(super) fn len(&self) -> usize {
        match self {
            PlotSlots::Full(candles) => candles.len(),
            PlotSlots::Sparse(slots) => slots.len(),
        }
    }

    pub(super) fn at(&self, index: usize) -> Option<&Candle> {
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

//! The canvas ink: one wick and body per candle, one bar per volume.

use rune::{Color, Shape};

use super::plot::PlotSlots;

/// One wick and one body per candle. Coordinates are points, so a wick is one point wide
/// whatever the plot's size.
pub(super) fn marks(slots: &PlotSlots, size: [f32; 2], up: Color, down: Color) -> Shape {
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
pub(super) fn volume_marks(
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

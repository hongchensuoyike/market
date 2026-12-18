//! The pointed candle's fields, volumes and the compare view's objective figures.

use rune::{El, col, row, text};

use crate::model::{Candle, CompareStats, format_pct, format_price, format_volume};
use crate::theme::AppTheme;
use crate::ui;

use super::VALUE;

/// Objective compare figures under the two charts: how many shared bars rose and fell
/// against BTC, each direction's turnover multiple, and the pair's excess window return.
pub(super) fn compare_summary(t: &AppTheme, stats: &CompareStats) -> El {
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

/// The five fields of the candle being read, in the order every chart reads them.
pub(super) fn stats(t: &AppTheme, candle: &Candle) -> El {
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
pub(super) fn volume(t: &AppTheme, candle: &Candle) -> El {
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

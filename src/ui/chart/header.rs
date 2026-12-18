//! The modal header, compare switch and interval tabs.

use rune::tok::motion;
use rune::{El, col, row, text};

use crate::app::{ChartState, ChartView, State};
use crate::model::Interval;
use crate::theme::AppTheme;
use crate::ui::{self, icons};

pub(super) fn head(s: &State, t: &AppTheme, chart: &ChartState) -> El {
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
pub(super) fn btc_name(chart: &ChartState) -> String {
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

pub(super) fn intervals(s: &State, t: &AppTheme) -> El {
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

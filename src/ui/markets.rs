//! The markets tab: Binance's top coins by market cap, in rank order.
//!
//! The order comes from a cached CoinGecko page; every price comes from Binance's batch ticker
//! for exactly these pairs. The tab has no page header: its search lives in the bottom bar's
//! markets slot, which becomes "back to top" once the list is scrolled off its own top.

use rune::tok::motion;
use rune::{El, GrowthSpec, col, row, text};

use crate::app::{MarketsPhase, State};
use crate::model::{FetchError, Watched};
use crate::theme::AppTheme;
use crate::ui;

pub fn markets(s: &State, t: &AppTheme) -> El {
    let body = if s.markets.rows.is_empty() {
        match &s.markets.phase {
            MarketsPhase::Failed(error) => failed(t, error),
            _ => centered(t, crate::t!("feed.loading")),
        }
    } else {
        ui::body(s, vec![list(s, t)])
    };

    let foot = ui::feed_footer(t, "markets", s.markets_feed_error());
    ui::screen(s, t, None, body, foot)
}

fn centered(t: &AppTheme, label: &'static str) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .child(text(label).font(ui::BODY).color(t.muted))
}

fn failed(t: &AppTheme, error: &FetchError) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(10.0)
        .child(
            text(crate::t!("markets.failed"))
                .font(ui::HEADING)
                .color(t.text),
        )
        .child(text(error.text()).font(ui::CAPTION).color(t.muted))
        .child(
            ui::secondary(
                t,
                crate::t!("feed.retry"),
                "markets/reload",
                |s: &mut State, tx: &mut rune::Tx| s.reload_markets(tx),
            )
            .w(160.0),
        )
}

fn list(s: &State, t: &AppTheme) -> El {
    let theme = *t;
    col()
        .key("markets/list")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.markets.rows.len(),
            s.row_h() + 1.0,
            |s: &State, i| format!("markets/row/{}", s.markets.rows[i].key()).into(),
            move |s: &State, i| {
                let row = &s.markets.rows[i];
                row_widget(s, &theme, &row, i + 1 == s.markets.rows.len())
            },
        )
        // Off the first row the bottom bar's markets slot offers "back to top" instead of
        // search. Only a changed answer redraws the bar; a scroll otherwise stays live-only.
        .on_visible_rows(|s: &mut State, rows: std::ops::Range<usize>| {
            let scrolled = rows.start > 0;
            if s.markets.scrolled == scrolled {
                return false;
            }
            s.markets.scrolled = scrolled;
            true
        })
}

fn row_widget(s: &State, t: &AppTheme, watched: &Watched, last: bool) -> El {
    let key = watched.key();
    let added = s.is_watched(&key);
    let press = watched.clone();
    let chart_press = watched.clone();
    let content = row()
        .key(format!("markets/content/{key}"))
        .role("button")
        .label(crate::tf!("chart.view", &[("pair", &watched.pair().display())]))
        .focusable(true)
        .w_full()
        .h(s.row_h())
        .gap(10.0)
        .center_y()
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.open_chart(chart_press.clone()))
        .child(ui::coin_avatar(
            s,
            t,
            format!("markets/icon/{key}"),
            &watched.base,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(watched.pair().display())
                        .font(ui::HEADING)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(watched.exchange.name())
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        )
        .child(ui::quote_cell(
            t,
            s.markets.quotes.get(&key),
            s.up_color(),
        ))
        .child(ui::add_button(
            t,
            format!("markets/add/{key}"),
            added,
            move |s: &mut State| s.add(press.clone()),
        ));

    let mut block = col().key(format!("markets/block/{key}")).w_full().child(content);
    if !last {
        block = block.child(ui::divider(t));
    }
    block
}

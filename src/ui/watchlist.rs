//! The watchlist tab: one row per exchange/pair, a footer timestamp and the refresh error.

use rune::{El, GrowthSpec, col, el, row, text};
use rune_kit::{SwipeAction, SwipeActions, SwipeRow};

use crate::app::{FeedState, State};
use crate::model::{format_pct, format_price, Quote, Watched};
use crate::theme::{AppTheme, change_colors, metrics};
use crate::ui::{self, icons};

const BINANCE: &str = "#F0B90B";
const OKX: &str = "#8C9BFF";

pub fn watchlist(s: &State, t: &AppTheme) -> El {
    let top = ui::page_header(
        s,
        t,
        "watchlist/header",
        crate::t!("watchlist.title"),
        Some(ui::soft_icon(
            t,
            "watchlist/search",
            crate::t!("watchlist.search"),
            icons::search(17.0, t.text),
            false,
            |s: &mut State| s.open_search(),
        )),
    );

    let body = if s.watched.is_empty() {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .child(ui::empty(
                t,
                icons::watch(26.0, t.faint),
                crate::t!("watchlist.empty"),
                Some(
                    ui::primary(t, crate::t!("watchlist.search"), "watchlist/empty-search", |s: &mut State| {
                        s.open_search()
                    })
                    .w(220.0),
                ),
            ))
    } else {
        ui::body(vec![list(s, t)])
    };

    let foot = (!s.watched.is_empty()).then(|| footer(s, t));
    ui::screen(s, t, top, body, foot)
}

fn list(s: &State, t: &AppTheme) -> El {
    let theme = *t;
    col()
        .key("watchlist/list")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.watched.len(),
            s.row_h() + 1.0,
            |s: &State, i| format!("watchlist/row/{}", s.watched[i].key()).into(),
            move |s: &State, i| {
                let watched = &s.watched[i];
                row_widget(s, &theme, watched, i + 1 == s.watched.len())
            },
        )
}

fn row_widget(s: &State, t: &AppTheme, watched: &Watched, last: bool) -> El {
    let key = watched.key();
    let enabled = match watched.exchange {
        crate::model::ExchangeId::Binance => s.prefs.binance,
        crate::model::ExchangeId::Okx => s.prefs.okx,
    };
    let content = row()
        .key(format!("row/{key}"))
        .w_full()
        .h(s.row_h())
        .gap(12.0)
        .center_y()
        .opacity(if enabled { 1.0 } else { 0.45 })
        .child(
            el().size(8.0, 8.0).radius(4.0).fill(match watched.exchange {
                crate::model::ExchangeId::Binance => {
                    rune::color::hex(BINANCE).expect("binance dot")
                }
                crate::model::ExchangeId::Okx => rune::color::hex(OKX).expect("okx dot"),
            }),
        )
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
        .child(match s.quotes.get(&key) {
            Some(quote) => quote_right(t, quote, s.up_color()),
            None => col()
                .items_end()
                .gap(3.0)
                .child(text("—").font(ui::PRICE).color(t.faint))
                .child(text("—").font(ui::CAPTION).color(t.faint)),
        });

    let actions = actions(key.clone());
    let swipe = SwipeRow::new(
        format!("watchlist/swipe/{key}"),
        key.clone(),
        &s.swipe,
        content,
    )
    .role("listitem")
    .label(watched.pair().display())
    .surface_fill(t.bg)
    .actions(actions)
    .bind(|s: &mut State| &mut s.swipe)
    .build(&crate::theme::kit(t.dark));

    let mut block = col()
        .key(format!("watchlist/block/{key}"))
        .w_full()
        .child(swipe);
    if !last {
        block = block.child(ui::divider(t));
    }
    block
}

fn quote_right(t: &AppTheme, quote: &Quote, red_up: bool) -> El {
    let (up_color, down_color) = change_colors(t, red_up);
    let (color, label) = match quote.change_pct {
        Some(change) if change > 0.0 => (up_color, format_pct(change)),
        Some(change) if change < 0.0 => (down_color, format_pct(change)),
        Some(change) => (t.muted, format_pct(change)),
        None => (t.faint, "—".to_string()),
    };
    col()
        .items_end()
        .gap(3.0)
        .child(
            text(format_price(&quote.last))
                .font(ui::PRICE)
                .color(t.text),
        )
        .child(text(label).font(ui::CAPTION).color(color))
}

pub fn actions(key: String) -> SwipeActions {
    SwipeActions::new().trailing(
        SwipeAction::new("delete", crate::t!("common.delete"))
            .danger()
            .icon(&icons::TRASH_ICON)
            .on_trigger(move |s: &mut State| s.remove(&key)),
    )
}

fn footer(s: &State, t: &AppTheme) -> El {
    let left = if let Some(updated) = s.updated_text() {
        row()
            .key("watchlist/updated")
            .role("button")
            .label(updated.clone())
            .focusable(true)
            .h(26.0)
            .px(4.0)
            .center()
            .radius(6.0)
            .hover(t.surface_2)
            .motion(rune::tok::motion::SNAPPY)
            .on_press(|s: &mut State, tx: &mut rune::Tx| s.refresh_now(tx))
            .child(text(updated).font(ui::CAPTION).color(t.faint))
    } else if matches!(s.feed, FeedState::Loading) {
        text(crate::t!("watchlist.loading"))
            .font(ui::CAPTION)
            .color(t.faint)
    } else {
        el()
    };

    let mut bar = row()
        .key("watchlist/footer")
        .w_full()
        .h(32.0)
        .px(metrics::PAD)
        .pb(4.0)
        .center_y()
        .gap(8.0)
        .child(left);
    if let Some(error) = s.feed_error() {
        bar = bar
            .child(el().grow(1.0))
            .child(text(error).font(ui::CAPTION).color(t.danger).truncate())
            .child(
                row()
                    .key("watchlist/retry")
                    .role("button")
                    .label(crate::t!("watchlist.retry"))
                    .focusable(true)
                    .h(26.0)
                    .px(8.0)
                    .center()
                    .radius(8.0)
                    .fill(t.danger_soft)
                    .hover(t.danger.alpha(0.22))
                    .motion(rune::tok::motion::SNAPPY)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.refresh_now(tx))
                    .child(
                        text(crate::t!("watchlist.retry"))
                            .font(ui::CAPTION)
                            .color(t.danger),
                    ),
            );
    }
    bar
}


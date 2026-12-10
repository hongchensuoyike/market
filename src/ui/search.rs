//! The search page: debounced query, grouped results, tap to add. It replaces the list page
//! while it is open and keeps the bottom bar, so search is a place you can navigate away from.

use rune::{El, col, el, row, text};
use rune_kit::TextInput;

use crate::app::{SearchPhase, State};
use crate::model::ExchangeId;
use crate::theme::AppTheme;
use crate::ui::{self, icons};

pub fn page(s: &State, t: &AppTheme) -> El {
    let k = crate::theme::kit(t.dark);
    let mut field = TextInput::new(&s.query)
        .placeholder(crate::t!("search.placeholder"))
        .label(crate::t!("search.title"))
        .height(42.0)
        .width(None)
        .leading_icon(&icons::SEARCH)
        .leading_icon_size(15.0)
        .autofocus()
        .on_edit(|s: &mut State| &mut s.query)
        .on_submit(|s: &mut State, _| s.query_changed());
    if !s.query.text.is_empty() {
        field = field.trailing(clear_button(t));
    }

    let top = row()
        .key("search/top")
        .w_full()
        .h(56.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(t.bg)
        .child(
            field
                .build(&k)
                .key("search/input")
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            row()
                .key("search/cancel")
                .role("button")
                .label(crate::t!("search.cancel"))
                .focusable(true)
                .h(34.0)
                .px(8.0)
                .center()
                .radius(8.0)
                .hover(t.surface_2)
                .motion(rune::tok::motion::SNAPPY)
                .on_press(|s: &mut State| s.close_search())
                .child(
                    text(crate::t!("search.cancel"))
                        .font(ui::LABEL)
                        .color(t.brand),
                ),
        );

    let body = if s.query.text.trim().is_empty() {
        el().w_full().grow(1.0)
    } else {
        match &s.search_phase {
            SearchPhase::Idle | SearchPhase::Loading if s.hits.is_empty() => {
                centered(t, crate::t!("search.searching"))
            }
            SearchPhase::Failed => col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .gap(10.0)
                .child(text(crate::t!("search.failed")).font(ui::HEADING).color(t.text))
                .child(
                    text(
                        s.search_errors
                            .first()
                            .map_or(String::new(), |(_, error)| error.text()),
                    )
                    .font(ui::CAPTION)
                    .color(t.muted),
                )
                .child(
                    ui::secondary(t, crate::t!("common.retry"), "search/retry", |s: &mut State, _| {
                        s.query_changed()
                    })
                    .w(160.0),
                ),
            _ if s.hits.is_empty() => centered(t, crate::t!("search.empty")),
            _ => results(s, t),
        }
    };

    let page = col()
        .key("search/page")
        .w_full()
        .h_full()
        .fill(t.bg)
        .on_escape(|s: &mut State, _| s.close_search())
        .child(top)
        .child(body)
        .child(ui::bottom_nav(s, t));
    // The search field is a fixed header, so this page holds the status band itself (the
    // absolute phone-top setting) instead of letting results scroll under it.
    if s.mobile {
        page.pt(s.phone_top_inset())
    } else {
        page
    }
}

fn centered(t: &AppTheme, label: &'static str) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .child(text(label).font(ui::BODY).color(t.muted))
}

fn results(s: &State, t: &AppTheme) -> El {
    let mut items: Vec<El> = Vec::new();
    for exchange in ExchangeId::ALL {
        let group: Vec<&crate::model::SearchHit> = s
            .hits
            .iter()
            .filter(|hit| hit.exchange == exchange)
            .collect();
        if group.is_empty() {
            continue;
        }
        items.push(ui::section(t, exchange.name()));
        for hit in group {
            items.push(hit_row(s, t, hit));
        }
    }
    for (exchange, error) in &s.search_errors {
        items.push(
            text(crate::tf!(
                "feed.exchange_error",
                &[("exchange", &exchange.name()), ("reason", &error.text())]
            ))
            .font(ui::CAPTION)
            .color(t.danger)
            .w_full()
            .wrap(),
        );
    }
    col()
        .key("search/body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(Default::default())
        .child(
            col()
                .key("search/body/content")
                .w_full()
                .gap(14.0)
                .padding(crate::theme::metrics::PAD)
                .pb(crate::theme::metrics::PAD + 8.0)
                .children(items),
        )
}

/// A result is a row plus a trailing add button: tapping the row never adds by itself, so a
/// mis-tap can't change the watchlist.
fn hit_row(s: &State, t: &AppTheme, hit: &crate::model::SearchHit) -> El {
    let added = s.is_added(hit);
    let press = hit.clone();
    let key = format!("search/hit/{}", hit.key());
    let watched = hit.watched();
    let title = watched.title();
    row()
        .key(key.clone())
        .role("listitem")
        .label(title.clone())
        .w_full()
        .h(54.0)
        .px(14.0)
        .gap(10.0)
        .center_y()
        .radius(12.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .child(ui::coin_avatar(
            s,
            t,
            format!("search/icon/{}", hit.key()),
            watched.badge(),
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .font(ui::HEADING)
                        .color(if added { t.muted } else { t.text })
                        .truncate(),
                )
                .child(
                    text(watched.subtitle())
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        )
        .child(ui::add_button(
            t,
            format!("search/add/{}", hit.key()),
            added,
            move |s: &mut State| s.add_hit(press.clone()),
        ))
}

fn clear_button(t: &AppTheme) -> El {
    row()
        .key("search/clear")
        .role("button")
        .label(crate::t!("common.clear"))
        .focusable(true)
        .size(26.0, 26.0)
        .center()
        .radius(13.0)
        .hover(t.surface_2)
        .motion(rune::tok::motion::SNAPPY)
        .on_press(|s: &mut State| {
            s.query = rune::TextEdit::new("");
            s.query_changed();
        })
        .child(icons::close(12.0, t.muted))
}
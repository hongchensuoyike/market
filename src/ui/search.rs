//! The search tab: debounced query, grouped results, tap to add. A page of its own with the
//! bottom bar, so search is a place you can navigate away from.

use rune::{El, col, el, row, text};
use rune_kit::{Kit, ListRow, TextInput};

use crate::app::{Screen, SearchPhase, State};
use crate::model::ExchangeId;
use crate::theme::{AppTheme, metrics};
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
        .on_edit(|s: &mut State| &mut s.query)
        .on_submit(|s: &mut State, _| s.query_changed());
    if !s.query.text.is_empty() {
        field = field.trailing(clear_button(t));
    }

    // The field is the page's whole header, with the close button that leaves the page beside
    // it: a tab press or Esc does the same. The field keeps the page inset on its own top and
    // bottom, so the header is exactly one spacing unit tall around it.
    let top = row()
        .key("search/top")
        .w_full()
        .px(metrics::PAD)
        .pt(metrics::PAD)
        .pb(metrics::PAD)
        .gap(metrics::PAD)
        .center_y()
        .fill(t.bg)
        .child(
            field
                .build(&k)
                .key("search/input")
                .grow(1.0)
                .min_w(0.0),
        )
        .child(ui::soft_icon(
            t,
            "search/close",
            crate::t!("common.close"),
            icons::close(13.0, t.muted),
            false,
            |s: &mut State, tx: &mut rune::Tx| s.set_screen(Screen::Watchlist, tx),
        ));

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
                .gap(metrics::PAD)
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
            _ => results(s, t, &k),
        }
    };

    let page = col()
        .key("search/page")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg)
        .on_escape(|s: &mut State, tx: &mut rune::Tx| s.set_screen(Screen::Watchlist, tx))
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

fn results(s: &State, t: &AppTheme, k: &Kit) -> El {
    let mut items: Vec<El> = Vec::new();
    for exchange in ExchangeId::SEARCH_GROUPS {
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
            items.push(hit_row(s, t, k, hit));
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
                // No top padding: the header's own bottom inset already places the first
                // result one unit under the field.
                .key("search/body/content")
                .w_full()
                .gap(metrics::PAD)
                .px(metrics::PAD)
                .pb(metrics::PAD + 8.0)
                .children(items),
        )
}

/// A result is a row plus a trailing add button: tapping the row never adds by itself, so a
fn hit_row(s: &State, t: &AppTheme, k: &Kit, hit: &crate::model::SearchHit) -> El {
    let added = s.is_added(hit);
    let press = hit.clone();
    let watched = hit.watched();
    let title = watched.title();
    let subtitle = watched.subtitle();
    let ink = if added { t.muted } else { t.text };
    // The kit's row draws the leading, text and trailing slots; the two text lines keep this
    // page's own type styles, and the row keeps the phone's 54 pt height and one spacing unit.
    let lines = col()
        .w_full()
        .min_w(0.0)
        .gap(2.0)
        .child(text(title.clone()).font(ui::HEADING).color(ink).truncate())
        .child(
            text(subtitle.clone())
                .font(ui::CAPTION)
                .color(t.faint)
                .truncate(),
        );
    ListRow::new(title)
        .key(format!("search/hit/{}", hit.key()))
        .title_with(move |_, _| lines)
        .leading(ui::coin_avatar(
            s,
            t,
            format!("search/icon/{}", hit.key()),
            watched.badge(),
        ))
        .trailing(ui::add_button(
            t,
            format!("search/add/{}", hit.key()),
            added,
            move |s: &mut State| s.add_hit(press.clone()),
        ))
        .build(k)
        // The accessible description is the subtitle the row already shows.
        .description(subtitle)
        .h(54.0)
        .px(metrics::PAD)
        .gap(metrics::PAD)
        .radius(12.0)
        .fill(t.surface)
        .border(1.0, t.line)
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
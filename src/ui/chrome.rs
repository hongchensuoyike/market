//! The desktop titlebar, the bottom tabs and the page frame.

use rune::tok::motion;
use rune::{El, col, el, row, text};

use crate::app::{Screen, State};
use crate::theme::{AppTheme, metrics};
use crate::ui::icons;
use crate::ui::{CAPTION, MICRO, TITLE};

pub fn titlebar(t: &AppTheme) -> El {
    row()
        .key("window/titlebar")
        .w_full()
        .h(metrics::TITLEBAR_H)
        .pl(metrics::PAD)
        .pr(8.0)
        .gap(2.0)
        .center_y()
        .fill(t.surface)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.line)
        .window_drag()
        .child(
            text(crate::t!("app.name"))
                .font(CAPTION)
                .color(t.faint)
                .grow(1.0)
                .truncate(),
        )
        .child(window_button(
            t,
            "window/minimize",
            crate::t!("common.minimize"),
            icons::minimize(13.0, t.muted),
            |tx| tx.minimize(),
        ))
        .child(window_button(
            t,
            "window/close",
            crate::t!("common.close"),
            icons::close(13.0, t.muted),
            |tx| tx.close_window(),
        ))
}

fn window_button(
    t: &AppTheme,
    key: &'static str,
    label: impl Into<String>,
    icon: El,
    action: impl Fn(&mut rune::Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(26.0, 26.0)
        .radius(13.0)
        .center()
        .hover(t.surface_2)
        .press(t.line_strong)
        .motion(motion::SNAPPY)
        .on_press(move |_: &mut State, tx: &mut rune::Tx| action(tx))
        .child(icon)
}

/// The page header. The bar keeps the height the layout setting asks for; only its
/// content is shifted, so a vertical tweak cannot push the scrollable body out of place.
pub fn page_header(
    s: &State,
    t: &AppTheme,
    key: &'static str,
    title: impl Into<String>,
    trailing: Option<El>,
) -> El {
    let mut content = row()
        .key(format!("{key}/content"))
        .w_full()
        .h_full()
        .px(metrics::PAD)
        .gap(8.0)
        .center_y()
        .offset(0.0, s.top_content_y())
        .child(
            text(title.into())
                .font(TITLE)
                .color(t.text)
                .grow(1.0)
                .truncate(),
        );
    if let Some(trailing) = trailing {
        content = content.child(trailing);
    }
    row().key(key).w_full().h(s.top_bar_h()).child(content)
}

pub fn bottom_nav(s: &State, t: &AppTheme) -> El {
    let bar_h = s.bottom_bar_h();
    // The markets tab carries no page header, so its slot in the bar is the page's action:
    // search while the list stands at its top, the way back once it is scrolled down.
    let markets = if s.screen == Screen::Markets {
        markets_action(s, t)
    } else {
        nav_button(
            s,
            t,
            "menu/markets",
            Screen::Markets,
            icons::trend(metrics::MENU_ICON, t.faint),
            crate::t!("nav.markets"),
        )
    };
    let content = row()
        .key("menu/content")
        .w_full()
        .h_full()
        .px(metrics::PAD)
        .gap(8.0)
        .center_y()
        .offset(0.0, s.bottom_content_y())
        .child(nav_button(
            s,
            t,
            "menu/watchlist",
            Screen::Watchlist,
            icons::watch(
                metrics::MENU_ICON,
                if s.screen == Screen::Watchlist {
                    t.brand
                } else {
                    t.faint
                },
            ),
            crate::t!("nav.watchlist"),
        ))
        .child(markets)
        .child(nav_button(
            s,
            t,
            "menu/settings",
            Screen::Settings,
            icons::settings(
                metrics::MENU_ICON,
                if s.screen == Screen::Settings {
                    t.brand
                } else {
                    t.faint
                },
            ),
            crate::t!("nav.settings"),
        ));
    // Two tabs and a button on the markets tab, three tabs anywhere else.
    let role = if s.screen == Screen::Markets {
        "toolbar"
    } else {
        "tablist"
    };
    row()
        .key("menu")
        .role(role)
        .w_full()
        .h(bar_h)
        .fill(t.surface)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.line)
        .child(content)
}

/// One slot of the bottom bar: the geometry every child of it shares.
fn slot(s: &State, t: &AppTheme, key: &'static str) -> El {
    col()
        .key(key)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(s.bottom_bar_h() - 8.0)
        .center()
        .gap(2.0)
        .radius(12.0)
        .hover(t.surface_2)
        .motion(motion::SNAPPY)
}

fn nav_button(
    s: &State,
    t: &AppTheme,
    key: &'static str,
    screen: Screen,
    icon: El,
    label: &'static str,
) -> El {
    let active = s.screen == screen;
    slot(s, t, key)
        .role("tab")
        .label(label)
        .checked(active)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.set_screen(screen, tx))
        .child(icon)
        .child(
            text(label)
                .font(MICRO)
                .color(if active { t.brand } else { t.faint }),
        )
}

/// The markets tab's slot while that tab is on screen: search at the top of the list, the way
/// back to it once it is scrolled down. The key does not change with the action, so focus and
/// the slot's place in the bar survive the swap.
fn markets_action(s: &State, t: &AppTheme) -> El {
    let scrolled = s.markets_scrolled();
    let (label, icon) = if scrolled {
        (
            crate::t!("markets.to_top"),
            icons::arrow_up(metrics::MENU_ICON, t.muted),
        )
    } else {
        (
            crate::t!("search.title"),
            icons::search(metrics::MENU_ICON, t.muted),
        )
    };
    let button = slot(s, t, "menu/markets-action")
        .role("button")
        .label(label)
        .child(icon)
        .child(text(label).font(MICRO).color(t.muted));
    if scrolled {
        button.on_press(|s: &mut State, tx: &mut rune::Tx| s.scroll_markets_top(tx))
    } else {
        button.on_press(|s: &mut State, _: &mut rune::Tx| s.open_search())
    }
}

/// The footer both list pages share. It only exists when the feed has something to report:
/// the exchange error and its retry. A healthy page has no footer at all.
pub fn feed_footer(t: &AppTheme, prefix: &str, error: Option<String>) -> Option<El> {
    let error = error?;
    Some(
        row()
            .key(format!("{prefix}/footer"))
            .w_full()
            .h(32.0)
            .px(metrics::PAD)
            .pb(4.0)
            .center_y()
            .gap(8.0)
            .child(
                text(error)
                    .font(CAPTION)
                    .color(t.danger)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                row()
                    .key(format!("{prefix}/retry"))
                    .role("button")
                    .label(crate::t!("feed.retry"))
                    .focusable(true)
                    .h(26.0)
                    .px(8.0)
                    .center()
                    .radius(8.0)
                    .fill(t.danger_soft)
                    .hover(t.danger.alpha(0.22))
                    .motion(motion::SNAPPY)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.refresh_now(tx))
                    .child(
                        text(crate::t!("feed.retry"))
                            .font(CAPTION)
                            .color(t.danger),
                    ),
            ),
    )
}

pub fn screen(
    s: &State,
    t: &AppTheme,
    top: Option<El>,
    body: El,
    footer: Option<El>,
) -> El {
    let mut root = col().key("screen").w_full().h_full().fill(t.bg);
    if let Some(top) = top {
        root = root.child(top);
    }
    root = root.child(body);
    if let Some(footer) = footer {
        root = root.child(footer);
    }
    root.child(bottom_nav(s, t))
}
//! The desktop titlebar, the bottom tabs and the page frame.

use rune::tok::motion;
use rune::{El, col, el, row, text};

use crate::app::{Screen, State};
use crate::theme::{AppTheme, metrics};
use crate::ui::icons;
use crate::ui::CAPTION;
pub fn titlebar(insets: rune::ChromeInsets, t: &AppTheme, maximized: bool) -> El {
    let k = crate::theme::kit(t.dark);
    // The band owns the window drag, the double-click zoom, the right-click window menu and the
    // room a platform's own window controls need. Only the app name and its three controls are
    // ours, and they keep the phone's padding: one unit on the left, 8 pt on the right.
    rune_kit::WindowTitlebar::from_insets(insets)
        .key("window/titlebar")
        .height(metrics::TITLEBAR_H)
        .fill(t.surface)
        .leading_padding(metrics::PAD)
        .trailing_padding(8.0)
        .gap(2.0)
        .leading(
            text(crate::t!("app.name"))
                .font(CAPTION)
                .color(t.faint)
                .truncate(),
        )
        .trailing(window_button(
            t,
            "window/minimize",
            crate::t!("common.minimize"),
            icons::minimize(13.0, t.muted),
            |tx| tx.minimize(),
        ))
        .trailing(window_button(
            t,
            "window/maximize",
            if maximized {
                crate::t!("common.restore")
            } else {
                crate::t!("common.maximize")
            },
            if maximized {
                icons::restore(13.0, t.muted)
            } else {
                icons::maximize(13.0, t.muted)
            },
            |tx| tx.toggle_maximized(),
        ))
        .trailing(window_button(
            t,
            "window/close",
            crate::t!("common.close"),
            icons::close(13.0, t.muted),
            |tx| tx.close_window(),
        ))
        .build(&k)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.line)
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

pub fn bottom_nav(s: &State, t: &AppTheme) -> El {
    let bar_h = s.bottom_bar_h();
    // Two tabs: every page keeps the bar, and each slot stands for its own page. Search is
    // not a tab — the watchlist's own bar opens it.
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
        .child(nav_button(
            s,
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
    row()
        .key("menu")
        .role("tablist")
        .w_full()
        .h(bar_h)
        .fill(t.surface)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.line)
        .child(content)
}

/// One slot of the bottom bar: the geometry every child of it shares.
fn slot(s: &State, key: &'static str) -> El {
    col()
        .key(key)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(s.bottom_bar_h() - 8.0)
        .center()
        .radius(12.0)
}

fn nav_button(
    s: &State,
    key: &'static str,
    screen: Screen,
    icon: El,
    label: &'static str,
) -> El {
    // Icon only: the label stays on the element for assistive technology.
    slot(s, key)
        .role("tab")
        .label(label)
        .checked(s.screen == screen)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.set_screen(screen, tx))
        .child(icon)
}

/// The watchlist footer. It only exists when the feed has something to report: the exchange
/// error and its retry. A healthy page has no footer at all.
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
    // The page fills what the titlebar band leaves, not the window: a taller window is a
    // taller page (the body scrolls in the extra room), and a phone still fills all of it.
    let mut root = col()
        .key("screen")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.bg);
    if let Some(top) = top {
        root = root.child(top);
    }
    root = root.child(body);
    if let Some(footer) = footer {
        root = root.child(footer);
    }
    root.child(bottom_nav(s, t))
}
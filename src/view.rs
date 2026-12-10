//! The root view: the fixed phone column, its desktop titlebar, and the floating layers.
//! Layers live inside the phone, so an open sheet never covers the desktop titlebar band.

use rune::{Color, Cx, El, col, el, row, text};

use crate::app::{Screen, State};
use crate::theme::{self, AppTheme, metrics};
use crate::ui;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme::theme(s.is_dark(cx.system_dark()));
    // A phone is the device itself: no desktop titlebar band, and the app owns the
    // gap below the system status bar.
    let titlebar = !s.mobile && has_titlebar(cx);
    // Search is a page of its own: it keeps the bottom bar, so it owns the whole phone while
    // it is open instead of layering over the list (a layer would hide or block the bar).
    let screen = if s.search_open {
        ui::search::page(s, &t)
    } else {
        match s.screen {
            Screen::Watchlist => ui::watchlist::watchlist(s, &t),
            Screen::Markets => ui::markets::markets(s, &t),
            Screen::Settings => ui::settings::settings(s, &t, !titlebar),
        }
    };

    let mut layers: Vec<El> = Vec::new();
    if s.chart.is_some() {
        layers.push(ui::chart::sheet(s, &t));
    }
    if s.clear_confirm {
        layers.push(clear_dialog(&t));
    }
    let k = theme::kit(t.dark);
    rune_kit::swipe_context_menu(
        "watchlist-context",
        &s.swipe,
        |s: &mut State| &mut s.swipe,
        |id| ui::watchlist::actions(id.clone()),
        &k,
        &mut layers,
    );

    let phone = el()
        .key("phone")
        .w(metrics::PHONE_W)
        .h(metrics::PHONE_H)
        .fill(t.bg)
        .child(screen)
        .children(layers);

    if titlebar {
        col()
            .key("window")
            .w(metrics::PHONE_W)
            .h(metrics::PHONE_H + metrics::TITLEBAR_H)
            .items_center()
            .fill(t.bg)
            .child(ui::titlebar(&t))
            .child(phone)
    } else {
        // A phone runs edge to edge: the window includes the status bar, and the page fills it.
        // Each page carries the phone-top setting inside its own scroll (see `ui::body`), so a
        // list slides under the clock instead of being clipped by a dead safe-area strip. The
        // bottom still clears the gesture bar, and the soft keyboard.
        let [_, right, bottom, left] = cx.safe_area();
        let bottom = bottom.max(cx.keyboard_inset());
        col()
            .key("frame")
            .w_full()
            .h_full()
            .fill(t.bg)
            .pr(right)
            .pb(bottom)
            .pl(left)
            .child(phone.w_full().grow(1.0).min_h(0.0))
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn has_titlebar(cx: &Cx<State>) -> bool {
    cx.chrome_insets().height > 0.0
        || (cx.window_size().1 - (metrics::PHONE_H + metrics::TITLEBAR_H)).abs() <= 0.5
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn has_titlebar(_cx: &Cx<State>) -> bool {
    false
}

fn clear_dialog(t: &AppTheme) -> El {
    let panel = col()
        .key("settings/clear-dialog")
        .w(300.0)
        .gap(14.0)
        .padding(18.0)
        .radius(18.0)
        .fill(t.surface)
        .border(1.0, t.line)
        .shadow(10.0, 30.0, t.shadow)
        .modal(true, |s: &mut State| s.clear_confirm = false)
        .modal_scope("phone")
        .on_escape(|s: &mut State, _| s.clear_confirm = false)
        .child(
            text(crate::t!("settings.clear_title"))
                .font(ui::HEADING)
                .color(t.text)
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .key("settings/clear-cancel")
                        .role("button")
                        .label(crate::t!("common.cancel"))
                        .focusable(true)
                        .grow(1.0)
                        .h(42.0)
                        .center()
                        .radius(12.0)
                        .fill(t.surface_2)
                        .border(1.0, t.line)
                        .motion(rune::tok::motion::SNAPPY)
                        .on_press(|s: &mut State| s.clear_confirm = false)
                        .child(
                            text(crate::t!("common.cancel"))
                                .font(ui::LABEL)
                                .color(t.text),
                        ),
                )
                .child(
                    row()
                        .key("settings/clear-confirm")
                        .role("button")
                        .label(crate::t!("common.clear"))
                        .focusable(true)
                        .grow(1.0)
                        .h(42.0)
                        .center()
                        .radius(12.0)
                        .fill(t.danger)
                        .motion(rune::tok::motion::SNAPPY)
                        .on_press(|s: &mut State| s.clear_watchlist())
                        .child(
                            text(crate::t!("common.clear"))
                                .font(ui::LABEL)
                                .color(rune::Color::WHITE),
                        ),
                ),
        );

    el()
        .key("settings/scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(Color::BLACK.alpha(0.42))
        .center()
        .child(panel)
}
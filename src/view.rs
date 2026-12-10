//! The root view: the fixed phone column, its desktop titlebar, and the floating layers.
//! A layer covers the surface it is attached to, so on desktop it hangs off the window root
//! and dims the band too.

use rune::{Cx, El, col, row, text};

use crate::app::{Screen, State};
use crate::theme::{self, AppTheme, metrics};
use crate::ui;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = theme::theme(s.is_dark(cx.system_dark()));
    let maximized = cx.is_maximized();
    // A phone is the device itself: no desktop titlebar band, and the app owns the
    // gap below the system status bar.
    let titlebar = !s.mobile && has_titlebar(cx);
    // A tablet is not a phone stretched across the glass: like the desktop window it keeps
    // the phone's 390 pt column and only its height follows the screen.
    let phone_column = titlebar || (s.mobile && cx.window_size().0 > metrics::TABLET_MIN_W);
    // Each tab is a page with the bottom bar; only the chart and the clear dialog layer
    // over it.
    let screen = match s.screen {
        Screen::Watchlist => ui::watchlist::watchlist(s, &t),
        Screen::Search => ui::search::page(s, &t),
        Screen::Settings => ui::settings::settings(s, &t, !titlebar),
    };

    let mut layers: Vec<El> = Vec::new();
    if s.chart.is_some() {
        layers.push(ui::chart::sheet(s, &t));
    }
    if s.clear_confirm {
        // The kit dialog mounts its own scrim and panel: the surface gets both.
        layers.extend(clear_dialog(&t));
    }
    // The page alone: the branch that owns the surface attaches the layers, because a layer's
    // `.absolute(0.0, 0.0).w_full().h_full()` covers exactly its parent.
    let phone = col().key("phone").fill(t.bg).child(screen);

    if titlebar {
        // The desktop window: the phone's 390 pt width, the height the user gives it. The root
        // spans the window, so a window-manager snap/tile that bypasses the min/max hints still
        // lays the page out at the phone's width; the page then fills what the band leaves, so a
        // taller window is more list, never a scaled-up list.
        col()
            .key("window")
            .w(metrics::PHONE_W)
            .h_full()
            .items_center()
            .fill(t.bg)
            .on_layout_tx(|_: &mut State, rect: [f32; 4], tx: &mut rune::Tx| {
                if let Some(size) = snapped_to_phone_width(rect) {
                    tx.resize_window_instant(size);
                }
            })
            .child(ui::titlebar(cx.chrome_insets(), &t, maximized))
            .child(phone.w_full().grow(1.0).min_h(0.0))
            // The layers hang off the root, which spans the band and the page: a layer
            // parented to the phone would leave the band undimmed and clickable while the
            // sheet above the page is modal.
            .children(layers)
    } else if phone_column {
        // A tablet portrait or landscape: the same column as the desktop window, centred, with
        // only the height following the screen.
        col()
            .key("frame")
            .w_full()
            .h_full()
            .items_center()
            .fill(t.bg)
            .child(phone.w(metrics::PHONE_W).h_full().children(layers))
    } else {
        // A phone runs edge to edge: the window includes the status and navigation bars, and the
        // page fills all of it. The platform safe area is never applied — the phone-top setting
        // and the bottom-bar height/content offset are the only placement controls, so what the
        // layout sliders say is exactly what the screen does. Pages carry the top inset inside
        // their own scroll (see `ui::body`), so a list slides under the clock.
        col()
            .key("frame")
            .w_full()
            .h_full()
            .fill(t.bg)
            .child(phone.w_full().h_full().children(layers))
    }
}

/// The size the window has to be pulled back to after a window manager assigned a width the
/// min/max hints could not stop (Win+Left, Snap Layouts, a tiling compositor), or `None` when
/// it already has the phone's width. The height is always the one the user got.
pub(crate) fn snapped_to_phone_width([_, _, w, h]: [f32; 4]) -> Option<(f32, f32)> {
    (h > 0.0 && (w - metrics::PHONE_W).abs() > 0.5).then_some((metrics::PHONE_W, h))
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

/// The clear-watchlist confirmation. The kit's dialog owns the scrim, the modal focus trap,
/// Escape, the outside press and the focus restore; the question and the two actions are the
/// page's own.
fn clear_dialog(t: &AppTheme) -> Vec<El> {
    let k = theme::kit(t.dark);
    let mut layer = Vec::new();
    let actions = row()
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
        );
    // The dialog is named "settings/clear", so its panel keeps the key this page always had:
    // "settings/clear-dialog".
    rune_kit::Dialog::new("settings/clear", crate::t!("settings.clear_title"))
        .open(true)
        .width(300.0)
        .fit()
        .header(false)
        .close_button(false)
        .body_padded(true)
        .layer_margin(metrics::PAD)
        .child(
            text(crate::t!("settings.clear_title"))
                .font(ui::HEADING)
                .color(t.text)
                .w_full()
                .wrap(),
        )
        .footer(actions)
        .on_close(|s: &mut State| s.clear_confirm = false)
        .build(&k, &mut layer);
    layer
}

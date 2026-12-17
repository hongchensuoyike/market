//! The settings page itself.

use super::support::*;
use crate::model::{ExchangeId, Watched};

#[test]
fn the_desktop_window_frame_is_remembered_in_prefs() {
    let placement = rune::WindowPlacement {
        position: (240, 180),
        content_size: (780, 1760),
        scale: 2.0,
        maximized: false,
        full_screen: false,
        restore: Some(((200, 160), (780, 1700))),
        ..rune::WindowPlacement::default()
    };
    let mut state = crate::app::State::default();
    state.scene_state();
    state.remember_placement(placement);
    let frame = state.prefs.window_placement.expect("the frame is saved");
    assert_eq!(frame.position, (240, 180));
    assert_eq!(frame.size, (780, 1760));
    assert_eq!(frame.scale, 2.0);
    assert_eq!(frame.restore, Some(((200, 160), (780, 1700))));
    let restored = frame.placement();
    assert_eq!(restored.position, placement.position);
    assert_eq!(restored.content_size, placement.content_size);
    assert_eq!(restored.scale, placement.scale);
    assert_eq!(restored.restore, placement.restore);

    let json = serde_json::to_string(&state.prefs).unwrap();
    let decoded: crate::prefs::Prefs = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.window_placement, Some(frame));
}

#[test]
fn a_vertical_touch_swipe_on_a_settings_slider_scrolls_without_changing_it() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    state.screen = crate::app::Screen::Settings;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 844.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // Bring the layout sliders on screen, then swipe up starting right on a slider's track.
    rt.wheel(195.0, 400.0, -260.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let before_row_h = rt.state.prefs.row_h;
    let (_, offset_before) = rt.scroll_offset_f64("body").unwrap();
    let (x, y) = rt.find("settings/layout/row-h/slider").unwrap();
    rt.touch(1, rune::TouchPhase::Started, x, y, 1.0);
    for i in 1..=6 {
        let t = 1.0 + i as f64 * 0.01;
        rt.touch(1, rune::TouchPhase::Moved, x + 1.0, y - 15.0 * i as f32, t);
    }
    rt.touch(1, rune::TouchPhase::Ended, x + 1.0, y - 90.0, 1.07);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let (_, offset_after) = rt.scroll_offset_f64("body").unwrap();
    assert!(
        offset_after > offset_before + 40.0,
        "a vertical touch swipe on a slider must scroll the settings page, got {offset_before} -> {offset_after}"
    );
    assert_eq!(
        rt.state.prefs.row_h, before_row_h,
        "a vertical scroll starting on a slider must not change its value"
    );
}

#[test]
fn the_clear_confirmation_is_a_modal_dialog_with_a_focus_trap() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Settings;
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "50100.82000000",
        5.62,
        1_800_000_000_000,
    );
    // Tall enough that the danger button at the foot of the settings page is on screen.
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 1700.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    press(&mut rt, "settings/clear");
    assert!(rt.state.clear_confirm, "the settings button opens the dialog");
    assert_eq!(
        element_role(&rt, "settings/clear-dialog").as_deref(),
        Some("dialog"),
        "the panel is the dialog"
    );
    let [_, panel_y, panel_w, panel_h] = rt.presented("settings/clear-dialog").unwrap().0;
    assert_eq!(panel_w, 300.0, "the panel keeps its width");
    assert!(panel_y > 0.0 && panel_h > 0.0, "the panel is laid out");
    assert!(
        rt.presented("settings/clear-cancel").is_some()
            && rt.presented("settings/clear-confirm").is_some(),
        "both actions are inside the dialog"
    );

    // Tab never leaves the dialog.
    for _ in 0..5 {
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        let focus = rt.presented_focus_key().unwrap_or_default().to_string();
        assert!(
            matches!(
                focus.as_str(),
                "settings/clear-dialog" | "settings/clear-cancel" | "settings/clear-confirm"
            ),
            "the trap keeps focus in the dialog, got {focus}"
        );
    }

    // Escape closes it and the focus goes back to the button that opened it.
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.clear_confirm, "Escape closes the dialog");
    assert!(
        rt.find("settings/clear-dialog").is_none(),
        "the panel is gone"
    );
    assert_eq!(
        rt.presented_focus_key(),
        Some("settings/clear"),
        "focus returns to the trigger"
    );

    // A press on the scrim outside the panel closes it too.
    press(&mut rt, "settings/clear");
    let [scrim_x, scrim_y, _, _] = rt.presented("settings/clear-scrim").unwrap().0;
    rt.pointer_down(scrim_x + 8.0, scrim_y + 8.0);
    rt.pointer_up(scrim_x + 8.0, scrim_y + 8.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.clear_confirm, "the scrim dismisses the dialog");

    // Cancel leaves the watchlist alone.
    press(&mut rt, "settings/clear");
    press(&mut rt, "settings/clear-cancel");
    assert!(!rt.state.clear_confirm, "cancel closes the dialog");
    assert_eq!(rt.state.watched.len(), 1, "cancel keeps every row");

    // Confirm empties it, as the custom panel did.
    press(&mut rt, "settings/clear");
    press(&mut rt, "settings/clear-confirm");
    assert!(!rt.state.clear_confirm, "confirm closes the dialog");
    assert!(rt.state.watched.is_empty(), "confirm clears the watchlist");
}

#[test]
fn the_settings_tab_returns_to_the_first_card() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Settings;
    // A shorter window than the phone: the page has to scroll for the gesture to show.
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 600.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    let top_y = rt.presented("settings/language-card").unwrap().0[1];

    // The settings page is long: scroll it down and its first card leaves the viewport.
    rt.wheel(10.0, 300.0, -600.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let scrolled_y = rt.presented("settings/language-card").unwrap().0[1];
    assert!(
        scrolled_y < top_y - 100.0,
        "the wheel scrolled the page: {scrolled_y} vs {top_y}"
    );

    // The tab already on screen takes the page back to its first card, with no refresh to
    // schedule: settings has no feed.
    let before = rt.state.next_refresh;
    let (x, y) = rt.find("menu/settings").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    let back_y = rt.presented("settings/language-card").unwrap().0[1];
    assert!(
        (back_y - top_y).abs() < 1.0,
        "the first card is back where it started: {back_y} vs {top_y}"
    );
    assert_eq!(
        rt.state.next_refresh, before,
        "the settings gesture never arms a refresh"
    );
}

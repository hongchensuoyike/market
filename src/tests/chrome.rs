//! The titlebar, bottom bar, responsive layout, phone safe area and tablet column.

use super::support::*;
use crate::model::{ExchangeId, Watched};

#[test]
fn the_bottom_bar_has_two_tabs_and_the_watchlist_bar_opens_search() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "50100.82000000",
        5.62,
        1_800_000_000_000,
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // Search is a page, but not a tab of its own.
    assert!(rt.find("menu/search").is_none(), "search has no bottom slot");
    let (watch_x, _) = rt.find("menu/watchlist").unwrap();
    let (settings_x, _) = rt.find("menu/settings").unwrap();
    assert!(watch_x < settings_x, "two tabs, left to right");

    // The watchlist's own bar is the way in, and a tab is the way out.
    let (x, y) = rt.find("watchlist/search").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Search);
    assert!(rt.presented("search/page").is_some());

    let (x, y) = rt.find("menu/watchlist").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);

    let (x, y) = rt.find("menu/settings").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Settings);
}

#[test]
fn layout_settings_resize_the_chrome_and_the_rows() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    state.screen = crate::app::Screen::Settings;
    // The layout block sits below the fold at the real window height; a tall viewport
    // keeps every control inside the window so the pointer can reach it.
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 2000.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let before = rt.state.prefs.bottom_bar_h;
    let (x, y) = rt.find("settings/layout/bottom-h/plus").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.prefs.bottom_bar_h, before + 1);

    rt.update(|s: &mut crate::app::State, _| {
        s.screen = crate::app::Screen::Watchlist;
        s.seed_quote(
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
        s.set_row_h(84);
    });
    rt.frame(0.0);
    rt.settle_all();

    let [_, _, _, menu_h] = rt.presented("menu").unwrap().0;
    assert_eq!(menu_h, (before + 1) as f32, "bottom bar height");
    assert!(
        rt.presented("watchlist/header").is_none(),
        "the watchlist has no title band"
    );
    let [_, _, _, row_h] = rt.presented("row/binance/BTCUSDT").unwrap().0;
    assert_eq!(row_h, 84.0, "row height");

    // No tab carries a title band: settings and search both start with their content.
    rt.update(|s: &mut crate::app::State, _| s.screen = crate::app::Screen::Search);
    rt.frame(0.0);
    rt.settle_all();
    assert!(
        rt.presented("search/header").is_none(),
        "the search tab has no title band either"
    );
    rt.update(|s: &mut crate::app::State, _| s.screen = crate::app::Screen::Settings);
    rt.frame(0.0);
    rt.settle_all();
    assert!(
        rt.presented("body").is_some(),
        "the settings tab renders its body"
    );
    assert!(
        rt.presented("settings/header").is_none(),
        "the settings tab has no title band either"
    );
}

#[test]
fn mobile_ignores_the_platform_safe_area_on_every_edge() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 844.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.set_safe_area([30.0, 0.0, 34.0, 0.0]);
    rt.frame(0.0);
    rt.settle_all();
    assert_eq!(
        rt.presented("frame").unwrap().0[1],
        0.0,
        "the page starts at the window top, not below the status bar"
    );
    let [_, menu_y, _, menu_h] = rt.presented("menu").unwrap().0;
    assert_eq!(
        menu_y + menu_h,
        844.0,
        "the bottom bar sits flush with the window's bottom edge"
    );
}

#[test]
fn mobile_content_starts_at_the_phone_top_setting_and_scrolls_under_the_status_band() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    for i in 0..40 {
        state.seed_quote(
            Watched::new(
                ExchangeId::Binance,
                format!("C{i}USDT"),
                format!("C{i}"),
                "USDT",
            ),
            "1.23",
            1.5,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 844.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.set_safe_area([30.0, 0.0, 0.0, 0.0]);
    rt.frame(0.0);
    rt.settle_all();

    // The control bar is the fixed header: it holds the phone-top band, and the list starts
    // right under it instead of under the clock.
    let bar_y = rt.presented("watchlist/top").unwrap().0[1];
    assert_eq!(
        bar_y,
        crate::prefs::DEFAULT_PHONE_TOP_PAD as f32,
        "the bar starts at the phone-top setting"
    );
    let [_, body_y, _, _] = rt.presented("body").unwrap().0;
    let top_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert!(
        (top_y - body_y).abs() < 1.0,
        "the list starts under the bar: {top_y} vs {body_y}"
    );
    assert!(body_y > bar_y + 34.0, "the bar has its own height: {body_y}");

    rt.wheel(195.0, 500.0, -200.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let scrolled_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert!(
        scrolled_y < top_y - 100.0,
        "the rows scroll: {scrolled_y} vs {top_y}"
    );
    assert_eq!(
        rt.presented("watchlist/top").unwrap().0[1],
        bar_y,
        "the bar stays put while the list scrolls"
    );
}

#[test]
fn layout_controls_are_mobile_only() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Settings;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    assert!(
        rt.find("settings/layout").is_none(),
        "desktop hides the layout block"
    );
    assert!(rt.find("settings/layout/row-h/slider").is_none());
    assert!(rt.find("settings/layout/phone-top/slider").is_none());

    rt.update(|s: &mut crate::app::State, _| {
        s.mobile = true;
        s.set_phone_top_pad(40);
    });
    rt.frame(0.0);
    rt.settle_all();
    assert!(rt.find("settings/layout").is_some());
    assert!(rt.find("settings/layout/row-h/slider").is_some());
    assert!(rt.find("settings/layout/phone-top/slider").is_some());
    // The status band belongs to the scroll: the viewport reaches the window top, and the
    // setting moves the content inside it rather than padding the whole column.
    assert_eq!(
        rt.presented("body").unwrap().0[1],
        0.0,
        "the list viewport starts at the window top"
    );
    let first_card = rt.presented("settings/language-card").unwrap().0[1];
    assert!(
        first_card > 40.0,
        "the phone-top setting insets the content, got {first_card}"
    );

    rt.update(|s: &mut crate::app::State, _| s.set_phone_top_pad(140));
    rt.frame(0.0);
    rt.settle_all();
    let moved = rt.presented("settings/language-card").unwrap().0[1];
    assert_eq!(moved - first_card, 100.0, "the setting is an absolute inset");

    // The platform safe area no longer owns the top: a 30 pt status bar does not push the
    // viewport (and clipping its content) down.
    rt.set_safe_area([30.0, 0.0, 0.0, 0.0]);
    rt.frame(0.0);
    rt.settle_all();
    assert_eq!(
        rt.presented("body").unwrap().0[1],
        0.0,
        "the status bar inset stays inside the scroll"
    );
}

#[test]
fn a_taller_window_keeps_the_phone_column_and_grows_the_page() {
    let mut rt = desktop_window((390.0, 1200.0));
    rt.frame(0.0);
    rt.settle_all();

    let [x, y, w, h] = rt.presented("window/titlebar").unwrap().0;
    assert_eq!(
        (x, y, w, h),
        (0.0, 0.0, 390.0, 32.0),
        "the band keeps the phone's width"
    );
    let [_, page_y, page_w, page_h] = rt.presented("screen").unwrap().0;
    assert_eq!(
        (page_y, page_w, page_h),
        (32.0, 390.0, 1168.0),
        "the page fills what the band leaves"
    );
    let [_, nav_y, nav_w, nav_h] = rt.presented("menu").unwrap().0;
    assert_eq!(nav_w, 390.0, "the tabs keep the phone's width");
    assert_eq!(nav_y + nav_h, 1200.0, "the tabs sit on the window's edge");
    let [_, body_y, _, body_h] = rt.presented("body").unwrap().0;
    assert!(
        body_y + body_h <= nav_y + 0.5 && body_h > 900.0,
        "the extra height is rows, not a scaled page: {body_y}+{body_h} vs {nav_y}"
    );

    // The same page in the opening 876: the shorter window is the same layout with a shorter
    // list, so the phone's column is what the window's height changes.
    let mut short = desktop_window((390.0, 876.0));
    short.frame(0.0);
    short.settle_all();
    let short_body = short.presented("body").unwrap().0[3];
    assert!(
        body_h > short_body + 300.0,
        "taller window, taller list: {body_h} vs {short_body}"
    );
}

#[test]
fn a_window_manager_snap_asks_for_the_phone_width_back() {
    // Win+Left, Snap Layouts and a tiling compositor assign a rect the min/max hints cannot
    // stop: the root asks for the phone's width again and keeps the height the user got.
    assert_eq!(
        crate::view::snapped_to_phone_width([0.0, 0.0, 620.0, 1000.0]),
        Some((390.0, 1000.0))
    );
    assert_eq!(
        crate::view::snapped_to_phone_width([0.0, 0.0, 390.0, 1200.0]),
        None,
        "a window already at the phone's width is left alone"
    );
    assert_eq!(
        crate::view::snapped_to_phone_width([0.0, 0.0, 390.0, 0.0]),
        None,
        "nothing to pull back before the window has a height"
    );
}

#[test]
fn a_tablet_keeps_the_phone_column_centred_and_lets_only_the_height_grow() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (800.0, 1200.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [x, y, w, h] = rt.presented("phone").unwrap().0;
    assert_eq!((x, w), (205.0, 390.0), "the column keeps the phone's width");
    assert_eq!((y, h), (0.0, 1200.0), "the height follows the screen");
    assert!(
        rt.presented("window/titlebar").is_none(),
        "a tablet draws no desktop band"
    );
}

#[test]
fn a_tablet_chart_dims_the_phone_column_and_not_the_screen() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (800.0, 1200.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // No band to cover: the scrim is the 390 pt column, not the 800 pt slab around it.
    let phone = rt.presented("phone").unwrap().0;
    assert_eq!(rt.presented("chart/scrim").unwrap().0, phone);
    let [panel_x, _, panel_w, _] = rt.presented("chart/panel").unwrap().0;
    assert!(
        panel_x > phone[0] && panel_x + panel_w < phone[0] + phone[2],
        "the panel stays on the column: {panel_x}+{panel_w} vs {phone:?}"
    );
}

#[test]
fn the_titlebar_offers_maximize_until_the_window_is_maximized() {
    let mut rt = desktop_window((390.0, 876.0));
    crate::i18n::set_locale(0);
    rt.frame(0.0);
    rt.settle_all();

    assert_eq!(
        element_label(&rt, "window/maximize").as_deref(),
        Some("Maximize")
    );
    let [min_x, _, _, _] = rt.presented("window/minimize").unwrap().0;
    let [max_x, _, max_w, _] = rt.presented("window/maximize").unwrap().0;
    let [close_x, _, _, _] = rt.presented("window/close").unwrap().0;
    assert!(
        min_x < max_x && max_x + max_w <= close_x,
        "the controls read minimize, maximize, close: {min_x} {max_x} {close_x}"
    );

    // The window system confirms the state; the same control then offers restore.
    rt.set_maximized(true);
    crate::i18n::set_locale(0);
    rt.frame(0.0);
    rt.settle_all();
    assert_eq!(
        element_label(&rt, "window/maximize").as_deref(),
        Some("Restore"),
        "a maximized window offers restore"
    );
}

#[test]
fn layout_values_clamp_to_their_range() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.set_bottom_bar_h(0);
    assert_eq!(state.prefs.bottom_bar_h, crate::prefs::BOTTOM_BAR_H_MIN);
    state.set_row_h(-5);
    assert_eq!(state.prefs.row_h, crate::prefs::ROW_H_MIN);
    state.set_phone_top_pad(9999);
    assert_eq!(state.prefs.phone_top_pad, crate::prefs::PHONE_TOP_PAD_MAX);
}

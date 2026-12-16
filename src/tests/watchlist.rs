//! Watchlist rows: navigation, edit modes, drag reorder, batch delete and icons.

use super::support::*;
use crate::model::{ExchangeId, Watched};

#[test]
fn new_rows_append_to_the_end() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.add(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"));
    state.add(Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"));
    state.add(Watched::new(ExchangeId::Binance, "SOLUSDT", "SOL", "USDT"));
    let keys: Vec<String> = state.watched.iter().map(|row| row.key()).collect();
    assert_eq!(keys, ["binance/BTCUSDT", "binance/ETHUSDT", "binance/SOLUSDT"]);
    let saved: Vec<String> = state.prefs.watched.iter().map(|row| row.key()).collect();
    assert_eq!(saved, keys);
}

#[test]
fn ctrl_arrow_keys_move_the_focused_row() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for (symbol, base) in [("BTCUSDT", "BTC"), ("ETHUSDT", "ETH")] {
        state.seed_quote(
            Watched::new(ExchangeId::Binance, symbol, base, "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // Tab to the first row; the titlebar buttons and the tab bar come first.
    for _ in 0..16 {
        rt.key(rune::KeyEvent { key: rune::Key::Tab, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        if rt.presented_focus_key() == Some("row/binance/BTCUSDT") {
            break;
        }
    }
    assert_eq!(
        rt.presented_focus_key(),
        Some("row/binance/BTCUSDT"),
        "the row is reachable with Tab"
    );

    let ctrl = rune::Mods { ctrl: true, ..rune::Mods::default() };
    rt.key(rune::KeyEvent { key: rune::Key::Down, mods: ctrl });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");
    assert_eq!(rt.state.watched[1].key(), "binance/BTCUSDT");
    assert_eq!(rt.state.prefs.watched[0].key(), "binance/ETHUSDT");

    rt.key(rune::KeyEvent { key: rune::Key::Up, mods: ctrl });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched[0].key(), "binance/BTCUSDT");
}

#[test]
fn the_plain_list_has_no_sideways_or_hold_gesture() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for (symbol, base) in [("BTCUSDT", "BTC"), ("ETHUSDT", "ETH")] {
        state.seed_quote(
            Watched::new(ExchangeId::Binance, symbol, base, "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // A sideways drag reveals nothing: delete is a mode of its own.
    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 40.0, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x - 120.0, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x - 120.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched.len(), 2, "the sideways drag deleted nothing");
    assert!(rt.state.chart.is_none(), "a drag is not a tap");
    assert!(
        rt.presented("watchlist/swipe/binance/BTCUSDT-action-delete")
            .is_none(),
        "the plain list has no delete tray"
    );

    // The quick press is still the row's own tap.
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(
        rt.state.chart.as_ref().map(|chart| chart.row.key()),
        Some("binance/BTCUSDT".to_string())
    );
    rt.state.chart = None;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    // A hold lifts nothing either (and ends as the same tap on release): reordering is only
    // the drag mode's.
    rt.pointer_down(x, y);
    rt.frame(0.8);
    assert!(!rt.state.sortable.is_active(), "a hold is not a reorder");
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.sortable.is_active());
    assert_eq!(rt.state.watched[0].key(), "binance/BTCUSDT", "the order is untouched");
}

#[test]
fn the_drag_mode_scrolls_the_list_while_a_row_is_held_at_the_edge() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for i in 0..100 {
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
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    rt.state.set_list_mode(crate::app::ListMode::Reorder);
    rt.invalidate();
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("row/binance/C0USDT").unwrap();
    let [_, by, _, bh] = rt.presented("body").unwrap().0;
    let edge_y = by + bh - 16.0;

    // Lift the first row, then hold it still inside the body's bottom edge band.
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 12.0);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x, edge_y);
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.sortable.dragging_id(),
        Some("binance/C0USDT"),
        "the row floats in the drag mode"
    );
    let (_, offset_before) = rt.scroll_offset_f64("body").unwrap();

    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let (_, offset_after) = rt.scroll_offset_f64("body").unwrap();
    assert!(
        offset_after > offset_before + 50.0,
        "the held row scrolls the list: {offset_before} -> {offset_after}"
    );
    assert_eq!(
        rt.state.watched[0].key(),
        "binance/C0USDT",
        "the list does not reorder under the floating copy"
    );

    rt.pointer_up(x, edge_y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.sortable.is_active());
    let saved = rt
        .state
        .prefs
        .watched
        .iter()
        .position(|row| row.key() == "binance/C0USDT")
        .unwrap();
    assert!(
        saved > 2,
        "the row landed where the scroll took it: {saved}"
    );
}

#[test]
fn a_vertical_touch_swipe_on_a_watchlist_row_scrolls_the_list() {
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
    rt.frame(0.0);
    rt.settle_all();

    // A finger swiping up across a row pans the scroll viewport under it instead of being
    // eaten by the row's drag handler, and never lands as the row's tap.
    let (x, y) = rt.find("row/binance/C0USDT").unwrap();
    rt.touch(1, rune::TouchPhase::Started, x, y, 0.0);
    for i in 1..=6 {
        let t = i as f64 * 0.01;
        rt.touch(1, rune::TouchPhase::Moved, x, y - 12.0 * i as f32, t);
    }
    rt.touch(1, rune::TouchPhase::Ended, x, y - 72.0, 0.07);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let (_, offset) = rt.scroll_offset_f64("body").unwrap();
    assert!(
        offset > 40.0,
        "a vertical touch swipe on a row must scroll the list, got {offset}"
    );
    assert!(rt.state.chart.is_none(), "a swipe is not a tap");
}

#[test]
fn every_list_row_leads_with_the_coin_avatar() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "49856.41000000",
        4.44,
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
    assert_avatar(&rt, "watchlist/icon/binance/BTCUSDT");

    rt.update(|s: &mut crate::app::State, _| {
        s.screen = crate::app::Screen::Search;
        s.query = rune::TextEdit::new("SOL");
        s.hits = vec![crate::model::SearchHit {
            exchange: ExchangeId::Binance,
            symbol: "SOLUSDT".into(),
            base: "SOL".into(),
            quote: "USDT".into(),
        name: String::new(),
}];
        s.search_phase = crate::app::SearchPhase::Ready;
    });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_avatar(&rt, "search/icon/binance/SOLUSDT");
}

#[test]
fn the_watchlist_bar_keeps_one_edit_mode_at_a_time() {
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

    let press = |rt: &mut rune::Runtime<crate::app::State>, key: &str| {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
    };

    press(&mut rt, "watchlist/drag-mode");
    assert_eq!(rt.state.mode, crate::app::ListMode::Reorder);

    press(&mut rt, "watchlist/delete-mode");
    assert_eq!(
        rt.state.mode,
        crate::app::ListMode::Delete,
        "the second button replaces the first mode"
    );

    press(&mut rt, "watchlist/delete-mode");
    assert_eq!(rt.state.mode, crate::app::ListMode::None, "pressed again it is off");

    // Leaving the page for search drops the mode with it.
    press(&mut rt, "watchlist/drag-mode");
    press(&mut rt, "watchlist/search");
    assert_eq!(rt.state.screen, crate::app::Screen::Search);
    assert_eq!(rt.state.mode, crate::app::ListMode::None);
}

#[test]
fn the_drag_mode_moves_a_row_without_a_hold() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for (symbol, base) in [
        ("BTCUSDT", "BTC"),
        ("ETHUSDT", "ETH"),
        ("SOLUSDT", "SOL"),
    ] {
        state.seed_quote(
            Watched::new(ExchangeId::Binance, symbol, base, "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    rt.state.set_list_mode(crate::app::ListMode::Reorder);
    rt.invalidate();
    rt.frame(0.0);
    rt.settle_all();

    // The quote slot becomes a grip badge, so the row reads as draggable before it moves.
    let [gx, _, gw, _] = rt
        .presented("watchlist/drag-slot/binance/BTCUSDT")
        .unwrap()
        .0;
    assert!(
        (gx + gw - (390.0 - crate::theme::metrics::PAD)).abs() < 1.0,
        "the grip takes the price's trailing slot: {}..{}",
        gx,
        gx + gw
    );

    // A drag from rest: the row floats at the pointer with an insertion line, while the list
    // itself is untouched until the release.
    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    let rest_y = rt.presented("row/binance/BTCUSDT").unwrap().0[1];
    let next_y = rt.presented("row/binance/ETHUSDT").unwrap().0[1];
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 20.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.sortable.dragging_id(),
        Some("binance/BTCUSDT"),
        "the row lifts on the first travel"
    );
    let lifted_y = rt.presented("row/binance/BTCUSDT").unwrap().0[1];
    assert!(
        (lifted_y - (rest_y + 20.0)).abs() < 4.0,
        "the row follows the pointer: {lifted_y} vs {}",
        rest_y + 20.0
    );
    assert_eq!(
        rt.state.watched[0].key(),
        "binance/BTCUSDT",
        "the list order waits for the release"
    );

    // Past half a slot, the row below springs out of the way.
    rt.pointer_move(x, y + 70.0);
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let shifted_y = rt.presented("row/binance/ETHUSDT").unwrap().0[1];
    assert!(
        shifted_y < next_y - 40.0,
        "the next row opens the landing slot: {shifted_y} vs {next_y}"
    );
    rt.pointer_up(x, y + 70.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.sortable.is_active());
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");
    assert_eq!(rt.state.watched[1].key(), "binance/BTCUSDT");
    assert_eq!(rt.state.prefs.watched[0].key(), "binance/ETHUSDT");

    // In the mode a row press is the drag gesture, never the K-line modal.
    let (x, y) = rt.find("row/binance/SOLUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none(), "no modal from an edit-mode press");
    assert_eq!(rt.state.mode, crate::app::ListMode::Reorder, "the mode stays on");
}

#[test]
fn the_drag_mode_buttons_move_a_row_to_the_top_or_bottom() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for (symbol, base) in [
        ("BTCUSDT", "BTC"),
        ("ETHUSDT", "ETH"),
        ("SOLUSDT", "SOL"),
    ] {
        state.seed_quote(
            Watched::new(ExchangeId::Binance, symbol, base, "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    rt.state.set_list_mode(crate::app::ListMode::Reorder);
    rt.invalidate();
    rt.frame(0.0);
    rt.settle_all();

    // Both buttons sit to the left of the row's grip.
    let [top_x, _, _, _] = rt.presented("watchlist/move-top/binance/SOLUSDT").unwrap().0;
    let [bot_x, _, _, _] = rt.presented("watchlist/move-bottom/binance/SOLUSDT").unwrap().0;
    let [grip_x, _, _, _] = rt.presented("watchlist/drag-slot/binance/SOLUSDT").unwrap().0;
    assert!(top_x < bot_x && bot_x < grip_x, "buttons precede the grip: {top_x}, {bot_x}, {grip_x}");

    press(&mut rt, "watchlist/move-top/binance/SOLUSDT");
    let keys: Vec<String> = rt.state.watched.iter().map(|row| row.key()).collect();
    assert_eq!(
        keys,
        ["binance/SOLUSDT", "binance/BTCUSDT", "binance/ETHUSDT"],
        "the row jumps to the top"
    );
    assert_eq!(rt.state.mode, crate::app::ListMode::Reorder, "the mode stays on");

    press(&mut rt, "watchlist/move-bottom/binance/SOLUSDT");
    let keys: Vec<String> = rt.state.watched.iter().map(|row| row.key()).collect();
    assert_eq!(
        keys,
        ["binance/BTCUSDT", "binance/ETHUSDT", "binance/SOLUSDT"],
        "the row jumps to the bottom"
    );
    let saved: Vec<String> = rt.state.prefs.watched.iter().map(|row| row.key()).collect();
    assert_eq!(saved, keys, "the new order is persisted");
}

#[test]
fn the_delete_mode_puts_a_delete_button_where_the_price_was() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    for (symbol, base) in [("BTCUSDT", "BTC"), ("ETHUSDT", "ETH")] {
        state.seed_quote(
            Watched::new(ExchangeId::Binance, symbol, base, "USDT"),
            "49856.41000000",
            4.44,
            1_800_000_000_000,
        );
    }
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    rt.state.set_list_mode(crate::app::ListMode::Delete);
    rt.invalidate();
    rt.frame(0.0);
    rt.settle_all();

    let [x, y, w, h] = rt.presented("watchlist/delete/binance/BTCUSDT").unwrap().0;
    assert!(
        (x + w - (390.0 - crate::theme::metrics::PAD)).abs() < 1.0,
        "the delete button takes the price's trailing slot: {}..{}",
        x,
        x + w
    );
    assert!(h < crate::prefs::DEFAULT_ROW_H as f32, "a control inside the row, not the row");

    // A press anywhere else on a row is not the K-line modal in this mode.
    let (rx, ry) = rt.find("row/binance/ETHUSDT").unwrap();
    rt.pointer_down(rx, ry);
    rt.pointer_up(rx, ry);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none());

    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched.len(), 1);
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");

    // The last delete leaves nothing to edit, so the mode ends itself.
    let (x, y) = rt.find("watchlist/delete/binance/ETHUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.watched.is_empty());
    assert_eq!(rt.state.mode, crate::app::ListMode::None);
    assert!(rt.find("watchlist/delete-mode").is_none(), "an empty list has no edit buttons");
}

#[test]
fn the_watchlist_tab_pins_the_list_to_its_top_and_refreshes() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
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
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);
    let top_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];

    // Scroll the list down: the first row leaves the viewport.
    rt.wheel(195.0, 400.0, -600.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let scrolled_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert!(
        scrolled_y < top_y - 100.0,
        "the wheel scrolled the list: {scrolled_y} vs {top_y}"
    );

    // A press on the tab already on screen is the page's gesture: back to the first row and
    // a refresh now, not at the next scheduled tick.
    rt.state.next_refresh = 10_000.0;
    let (x, y) = rt.find("menu/watchlist").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(
        rt.state.next_refresh, 0.0,
        "the press asks for a refresh now"
    );
    let back_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert!(
        (back_y - top_y).abs() < 1.0,
        "the first row is back where it started: {back_y} vs {top_y}"
    );
}

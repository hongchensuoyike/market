//! The search page: typing, clearing, grouping and leaving.

use super::support::*;
use crate::model::{ExchangeId, Watched};

#[test]
fn adding_from_search_keeps_the_page_open() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Search;
    state.query = rune::TextEdit::new("BTC");
    state.hits = vec![crate::model::SearchHit {
        exchange: ExchangeId::Binance,
        symbol: "BTCUSDT".into(),
        base: "BTC".into(),
        quote: "USDT".into(),
    name: String::new(),
}];
    state.search_phase = crate::app::SearchPhase::Ready;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // The row itself is inert: a mis-tap must not change the watchlist.
    let (x, y) = rt.find("search/hit/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.watched.is_empty());

    let (x, y) = rt.find("search/add/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    assert_eq!(
        rt.state.screen,
        crate::app::Screen::Search,
        "the page stays open to add more"
    );
    assert_eq!(rt.state.watched.len(), 1);
    assert_eq!(rt.state.watched[0].key(), "binance/BTCUSDT");

    // A second press on the same row changes nothing.
    let (x, y) = rt.find("search/add/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched.len(), 1);
}

#[test]
fn search_groups_the_indices_before_every_other_source() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Search;
    state.query = rune::TextEdit::new("a");
    state.search_phase = crate::app::SearchPhase::Ready;
    state.hits = vec![
        crate::model::SearchHit {
            exchange: ExchangeId::Binance,
            symbol: "ADAUSDT".into(),
            base: "ADA".into(),
            quote: "USDT".into(),
            name: String::new(),
        },
        crate::model::SearchHit {
            exchange: ExchangeId::Index,
            symbol: "1.000300".into(),
            base: "000300".into(),
            quote: "PTS".into(),
            name: "沪深300".into(),
        },
    ];
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let index = rt.presented("search/hit/index/1.000300").unwrap().0[1];
    let binance = rt.presented("search/hit/binance/ADAUSDT").unwrap().0[1];
    assert!(index < binance, "the index group leads: {index} vs {binance}");

    // Every source still gets its own section, once.
    let mut groups = ExchangeId::SEARCH_GROUPS;
    groups.sort_by(|a, b| a.id().cmp(b.id()));
    let mut all = ExchangeId::ALL;
    all.sort_by(|a, b| a.id().cmp(b.id()));
    assert_eq!(groups, all);
}

#[test]
fn escape_leaves_the_search_page_for_the_watchlist() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Search;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);
    assert!(rt.find("search/page").is_none(), "the page is gone");
}

#[test]
fn typing_in_the_search_field_starts_a_search() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Search;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.poll = Some(|state: &mut crate::app::State, clock, tx| state.tick(clock, tx));
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("search/input").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.paste("BTC");
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    assert_eq!(rt.state.query.text, "BTC");
    assert_eq!(rt.state.search_phase, crate::app::SearchPhase::Loading);
}

#[test]
fn the_search_fields_clear_button_empties_the_query() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Search;
    state.set_scene_query("BTC");
    state.search_phase = crate::app::SearchPhase::Ready;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // The field's own trailing control is the kit's clear button, and it owns the query.
    press(&mut rt, "search/input/action");
    assert_eq!(rt.state.query.text, "");
    assert_eq!(rt.state.search_phase, crate::app::SearchPhase::Idle);
    assert!(
        rt.find("search/input/action").is_none(),
        "an empty field shows no clear button"
    );
}

#[test]
fn the_search_page_keeps_the_bar_and_a_tab_leaves_it() {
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

    let (x, y) = rt.find("watchlist/search").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Search);
    assert!(rt.presented("search/page").is_some());
    assert!(
        rt.presented("search/input").is_some(),
        "the field is the page header"
    );

    // The bar is part of the page, which runs to its bottom edge.
    let [_, page_y, _, page_h] = rt.presented("search/page").unwrap().0;
    let [_, menu_y, _, menu_h] = rt.presented("menu").unwrap().0;
    assert!(
        (page_y + page_h - (menu_y + menu_h)).abs() < 1.0,
        "the bottom bar closes the search page: {} vs {}",
        page_y + page_h,
        menu_y + menu_h
    );

    // A tab press leaves the page: search is a place, not a layer over the list.
    let (wx, wy) = rt.find("menu/watchlist").unwrap();
    rt.pointer_down(wx, wy);
    rt.pointer_up(wx, wy);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);
    assert!(rt.find("search/page").is_none(), "the page is gone");
}

#[test]
fn a_phone_search_page_keeps_the_field_under_the_status_band() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.mobile = true;
    state.screen = crate::app::Screen::Search;
    state.query = rune::TextEdit::new("BTC");
    state.search_phase = crate::app::SearchPhase::Ready;
    state.hits = vec![crate::model::SearchHit {
        exchange: ExchangeId::Binance,
        symbol: "BTCUSDT".into(),
        base: "BTC".into(),
        quote: "USDT".into(),
        name: String::new(),
    }];
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 844.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.set_safe_area([30.0, 0.0, 34.0, 0.0]);
    rt.frame(0.0);
    rt.settle_all();

    // The field is the page's fixed header: the phone-top setting plus the same page inset
    // every page keeps.
    let y = rt.presented("search/input").unwrap().0[1];
    assert!(
        (y - (crate::prefs::DEFAULT_PHONE_TOP_PAD as f32 + crate::theme::metrics::PAD)).abs() < 1.0,
        "the field starts under the phone-top band: {y}"
    );

    // The results begin one unit below the field: the header's bottom inset alone.
    let field_bottom = y + rt.presented("search/input").unwrap().0[3];
    let body_y = rt.presented("search/body").unwrap().0[1];
    assert!(
        (body_y - field_bottom - crate::theme::metrics::PAD).abs() < 1.0,
        "the results start 12 pt under the field: {body_y} vs {field_bottom}"
    );
    let [_, menu_y, _, menu_h] = rt.presented("menu").unwrap().0;
    assert_eq!(menu_y + menu_h, 844.0, "the bar is flush with the bottom edge");
}

#[test]
fn opening_search_puts_the_caret_in_the_field() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    // An empty list has no control bar: its empty state is the way into search.
    assert!(rt.find("watchlist/top").is_none());
    let (x, y) = rt.find("watchlist/empty-search").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Search);

    // Typing reaches the field without a second tap on it.
    rt.paste("BTC");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.query.text, "BTC");

    // The close button beside the field leaves the page, as Esc and a tab do.
    let (x, y) = rt.find("search/close").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);
}

use crate::model::{
    Candle, ExchangeId, FetchError, Pair, Watched, format_pct, format_price, normalize_query,
    rank_hit,
};
use crate::prefs::Prefs;

#[test]
fn price_keeps_the_exchange_digits_and_groups_the_integer_part() {
    assert_eq!(format_price("49856.41000000"), "49,856.41");
    assert_eq!(format_price("0.00001234000000"), "0.00001234");
    assert_eq!(format_price("1.00000000"), "1");
    assert_eq!(format_price("1490.86000000"), "1,490.86");
}

#[test]
fn percent_always_carries_a_sign_and_two_decimals() {
    assert_eq!(format_pct(4.438), "+4.44%");
    assert_eq!(format_pct(-1.2), "-1.20%");
    assert_eq!(format_pct(0.0), "+0.00%");
}

#[test]
fn a_query_accepts_slash_dash_and_concatenated_forms() {
    for query in ["BTC/USDT", "btc-usdt", "BTCUSDT", " btc_usdt "] {
        let (compact, pair) = normalize_query(query);
        assert_eq!(compact, "BTCUSDT");
        if query.contains('/') || query.contains('-') || query.contains('_') {
            assert_eq!(pair, Some(("BTC".into(), "USDT".into())));
        } else {
            assert!(pair.is_none());
        }
    }
}

#[test]
fn exact_base_then_prefix_then_contains() {
    let pair = None;
    assert_eq!(rank_hit("BTC", "USDT", "BTCUSDT", "BTC", pair), Some(0));
    assert_eq!(rank_hit("WBTC", "USDT", "WBTCUSDT", "BTC", pair), Some(2));
    assert_eq!(rank_hit("ETH", "USDT", "ETHUSDT", "BTC", pair), None);
}

#[test]
fn a_pair_query_only_matches_that_pair() {
    let pair = Some(("BTC".to_string(), "USDT".to_string()));
    assert_eq!(rank_hit("BTC", "USDT", "BTCUSDT", "BTCUSDT", pair.as_ref()), Some(0));
    assert_eq!(rank_hit("BTC", "USDC", "BTCUSDC", "BTCUSDC", pair.as_ref()), None);
}

#[test]
fn watched_rows_are_identified_by_exchange_and_native_symbol() {
    let row = Watched::new(ExchangeId::Binance, "BTCUSDT", "btc", "usdt");
    assert_eq!(row.key(), "binance/BTCUSDT");
    assert_eq!(row.pair().display(), "BTC / USDT");
    let pair = Pair::new("eth", "usdt");
    assert_eq!(pair.display(), "ETH / USDT");
}

#[test]
fn preferences_drop_duplicates_and_clamp_the_refresh() {
    let mut prefs = Prefs {
        watched: vec![
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
        ],
        refresh_secs: 7,
        ..Prefs::default()
    };
    prefs.sanitize();
    assert_eq!(prefs.watched.len(), 2);
    assert_eq!(prefs.refresh_secs, 10);
}

#[test]
fn errors_have_short_labels() {
    assert!(!FetchError::Timeout.text().is_empty());
    assert!(FetchError::Http(500).text().contains("500"));
}

#[test]
fn binance_metadata_keeps_trading_symbols_and_tick_decimals() {
    let json = r#"{
      "symbols": [
        {"symbol":"BTCUSDT","status":"TRADING","baseAsset":"BTC","quoteAsset":"USDT",
         "filters":[{"filterType":"PRICE_FILTER","tickSize":"0.01000000"}]},
        {"symbol":"OLDUSDT","status":"BREAK","baseAsset":"OLD","quoteAsset":"USDT","filters":[]}
      ]
    }"#;
    let list = crate::exchanges::binance::parse_instruments(json).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].symbol, "BTCUSDT");
    assert_eq!(list[0].decimals, 2);
}

#[test]
fn okx_metadata_keeps_live_symbols_and_tick_decimals() {
    let json = r#"{
      "code":"0",
      "data": [
        {"instId":"BTC-USDT","baseCcy":"BTC","quoteCcy":"USDT","state":"live","tickSz":"0.1"},
        {"instId":"OLD-USDT","baseCcy":"OLD","quoteCcy":"USDT","state":"suspend","tickSz":"0.1"}
      ]
    }"#;
    let list = crate::exchanges::okx::parse_instruments(json).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].symbol, "BTC-USDT");
    assert_eq!(list[0].decimals, 1);
}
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
#[ignore = "hits the live public endpoints; run manually"]
fn live_apis_answer() {
    let registry = crate::exchanges::Registry::new();
    let search = registry.search("BTC");
    assert!(!search.hits.is_empty(), "search: {:?}", search.errors);
    assert!(search.hits.iter().any(|hit| hit.exchange == ExchangeId::Binance));
    assert!(search.hits.iter().any(|hit| hit.exchange == ExchangeId::Okx));
    let rows = vec![
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
    ];
    let feed = registry.feed(&rows);
    assert_eq!(feed.quotes.len(), 2, "feed errors: {:?}", feed.errors);
    for (_, quote) in feed.quotes {
        assert!(!quote.last.is_empty());
    }
    // One daily series per exchange, oldest first.
    let interval = crate::model::Interval::Day;
    let binance = registry.candles(ExchangeId::Binance, "BTCUSDT", interval, 60);
    let binance = binance.unwrap();
    assert_eq!(binance.len(), 60, "binance candles");
    let okx = registry.candles(ExchangeId::Okx, "BTC-USDT", interval, 60);
    let okx = okx.unwrap();
    assert!(!okx.is_empty(), "okx candles");
    for candle in binance.iter().chain(okx.iter()) {
        assert!(!candle.close.is_empty() && !candle.volume.is_empty());
        assert!(!candle.quote_volume.is_empty());
    }

    // Yearly series are folded on both exchanges: whole UTC years, oldest first.
    for (exchange, symbol) in [
        (ExchangeId::Binance, "BTCUSDT"),
        (ExchangeId::Okx, "BTC-USDT"),
    ] {
        let years = registry
            .candles(exchange, symbol, crate::model::Interval::Year, 60)
            .unwrap();
        assert!(years.len() >= 5, "{exchange:?} years: {}", years.len());
        for candle in &years {
            assert!(
                crate::model::format_date(candle.time_ms).ends_with("-01-01"),
                "{exchange:?} year starts on January 1st"
            );
            assert!(!candle.quote_volume.is_empty());
        }
        for pair in years.windows(2) {
            assert!(pair[0].time_ms < pair[1].time_ms, "{exchange:?} years are ordered");
        }
    }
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
fn layout_settings_resize_the_chrome_and_the_rows() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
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
fn phone_layout_controls_only_appear_without_a_titlebar() {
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
    assert!(rt.find("settings/layout/row-h/slider").is_some());
    assert!(
        rt.find("settings/layout/phone-top/slider").is_none(),
        "desktop has no status bar to clear"
    );

    rt.update(|s: &mut crate::app::State, _| {
        s.mobile = true;
        s.set_phone_top_pad(40);
    });
    rt.frame(0.0);
    rt.settle_all();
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

/// Press one element by key, then land the frame that follows the change.
fn press(rt: &mut rune::Runtime<crate::app::State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not laid out"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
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

/// A desktop runtime whose window the app framed itself: headless runs draw no native
/// controls, so the test supplies the band the Windows host would report.
fn desktop_window(viewport: (f32, f32)) -> rune::Runtime<crate::app::State> {
    let mut state = crate::app::State::default();
    state.scene_state();
    // `State::default` reads the saved and system locale; pin the copy before the first frame.
    crate::i18n::set_locale(0);
    for i in 0..12 {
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
        viewport,
        rune::Env { system_dark: true, scale: 2.0 },
    );
    let mut insets = rune::ChromeInsets::default();
    insets.height = crate::theme::metrics::TITLEBAR_H;
    rt.set_chrome_insets(insets);
    rt
}

/// One element's accessibility label, looked up by key.
fn element_label(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.label)
}

/// One element's accessibility role, looked up by key.
fn element_role(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| e.role.to_string())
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

#[test]
fn volume_uses_one_compact_unit_and_keeps_small_values_exact() {
    assert_eq!(crate::model::format_volume("1234.56780000"), "1.23K");
    assert_eq!(crate::model::format_volume("2500000"), "2.50M");
    assert_eq!(crate::model::format_volume("4100000000"), "4.10B");
    assert_eq!(crate::model::format_volume("999.5"), "999.5");
    assert_eq!(crate::model::format_volume("0.00001234000000"), "0.00001234");
}

#[test]
fn a_candle_date_is_its_utc_calendar_day() {
    assert_eq!(crate::model::format_date(1_700_000_000_000), "2023-11-14");
    assert_eq!(crate::model::format_date(1_767_225_600_000), "2026-01-01");
    assert_eq!(crate::model::format_date(1_735_689_599_999), "2024-12-31");
}

#[test]
fn binance_klines_keep_every_field_in_order() {
    let json = r#"[
      [1700000000000,"49856.41000000","50100.00000000","49500.00000000","50000.00000000","1234.56780000",1700086399999,"61700000.00000000",10,"0","0","0"],
      [1700086400000,"50000.00000000","50500.00000000","49900.00000000","50100.00000000","900.00000000",1700172799999,"0",10,"0","0","0"]
    ]"#;
    let candles = crate::exchanges::binance::parse_klines(json).unwrap();
    assert_eq!(candles.len(), 2);
    assert_eq!(candles[0].open, "49856.41000000");
    assert_eq!(candles[0].high, "50100.00000000");
    assert_eq!(candles[0].low, "49500.00000000");
    assert_eq!(candles[0].close, "50000.00000000");
    assert_eq!(candles[0].volume, "1234.56780000");
    assert_eq!(candles[0].quote_volume, "61700000.00000000");
    assert_eq!(candles[0].time_ms, 1_700_000_000_000);
    assert_eq!(candles[1].close, "50100.00000000");
}

#[test]
fn okx_candles_are_reordered_oldest_first() {
    let json = r#"{"code":"0","data":[
      ["1700086400000","50000","50500","49900","50100","900","0","0","1"],
      ["1700000000000","48000","49000","47000","49800","800","39800000","0","1"]
    ]}"#;
    let candles = crate::exchanges::okx::parse_candles(json).unwrap();
    assert_eq!(candles.len(), 2);
    assert_eq!(candles[0].open, "48000");
    assert_eq!(candles[0].quote_volume, "39800000");
    assert_eq!(candles[0].time_ms, 1_700_000_000_000);
    assert_eq!(candles[1].close, "50100");
}

fn chart_fixture(candles: usize) -> Vec<crate::model::Candle> {
    (0..candles)
        .map(|i| {
            let open = 48_000.0 + i as f32 * 20.0;
            let close = open + if i % 2 == 0 { 30.0 } else { -30.0 };
            crate::model::Candle {
                time_ms: 1_767_225_600_000 + i as i64 * 86_400_000,
                open: format!("{open:.2}"),
                high: format!("{:.2}", open.max(close) + 40.0),
                low: format!("{:.2}", open.min(close) - 40.0),
                close: format!("{close:.2}"),
                volume: format!("{:.4}", 1_000.0 + i as f32 * 5.0),
                quote_volume: format!("{:.4}", (1_000.0 + i as f32 * 5.0) * 50_000.0),
            }
        })
        .collect()
}

#[test]
fn tapping_a_watchlist_row_opens_the_chart_modal() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "49856.41000000",
        4.44,
        1_800_000_000_000,
    );
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    // Start closed: the tap has to open it.
    state.chart = None;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();
    assert!(rt.presented("chart/panel").is_none());

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().expect("the row opens the chart");
    assert_eq!(chart.row.key(), "binance/BTCUSDT");
    assert_eq!(chart.interval, crate::model::Interval::Day);
    assert!(
        rt.presented("chart/panel").is_some(),
        "the panel is drawn over the list"
    );
}

#[test]
fn the_chart_panel_is_ninety_percent_wide_and_centred() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [x, y, w, h] = rt.presented("chart/panel").unwrap().0;
    assert!((w - 351.0).abs() < 0.5, "90% of the 390 pt phone: {w}");
    assert!((x - (390.0 - w) / 2.0).abs() < 0.5, "centred horizontally: {x}");
    // The scrim spans the window, band included, so the panel centres on 876 / 2.
    assert!(
        (y + h / 2.0 - 438.0).abs() < 0.5,
        "centred vertically: {y}+{h}/2"
    );
    assert!(rt.presented("chart/plot").is_some());
    assert!(rt.presented("chart/interval/day").is_some());
}

#[test]
fn the_chart_scrim_dims_the_titlebar_band_too() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [band_x, band_y, band_w, band_h] = rt.presented("window/titlebar").unwrap().0;
    let [x, y, w, h] = rt.presented("chart/scrim").unwrap().0;
    assert_eq!((x, y, w, h), (0.0, 0.0, 390.0, 876.0), "the scrim is the window");
    assert!(
        x <= band_x && y <= band_y && x + w >= band_x + band_w && y + h >= band_y + band_h,
        "the scrim covers the band: {x},{y},{w},{h} vs band {band_x},{band_y},{band_w},{band_h}"
    );
    // Dimming the band means the panel is painted after it, not between band and page.
    let [_, panel_y, _, panel_h] = rt.presented("chart/panel").unwrap().0;
    assert!(panel_y > band_y + band_h, "the panel sits below the band");
    assert!(panel_y + panel_h < y + h, "the panel is inside the window");

    // The band is under the scrim, so a press on it dismisses the sheet like the page's
    // empty space does — it never reaches the band's own controls.
    rt.pointer_down(band_x + band_w * 0.5, band_y + band_h * 0.5);
    rt.pointer_up(band_x + band_w * 0.5, band_y + band_h * 0.5);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none(), "a press on the band dismisses the sheet");
}

#[test]
fn picking_an_interval_switches_the_series() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("chart/interval/week").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.interval, crate::model::Interval::Week);
    assert_eq!(chart.phase, crate::app::ChartPhase::Loading);
    assert!(chart.candles.is_empty(), "the old series is not shown under the new tab");
    assert!(rt.presented("chart/data").is_some());
}

#[test]
fn escape_and_the_close_button_close_the_chart() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Month,
        chart_fixture(24),
    );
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
    assert!(rt.state.chart.is_none());

    rt.update(|s: &mut crate::app::State, _| {
        s.seed_chart(
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            crate::model::Interval::Month,
            chart_fixture(24),
        )
    });
    rt.frame(0.0);
    rt.settle_all();
    let (x, y) = rt.find("chart/close").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.chart.is_none());
}

/// The avatar slot a list row draws: the bundled coin art once decoded, or the ticker's
/// initial in the same 34-point circle.
fn assert_avatar(rt: &rune::Runtime<crate::app::State>, key: &str) {
    let (rect, opacity) = rt.presented(key).unwrap_or_else(|| panic!("no avatar {key}"));
    assert_eq!(opacity, 1.0, "{key} is drawn at full opacity");
    assert!(
        (rect[2] - crate::coins::ICON_SIZE).abs() < 0.6 && (rect[3] - crate::coins::ICON_SIZE).abs() < 0.6,
        "{key} is a square icon slot: {rect:?}"
    );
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
fn moving_over_the_plot_reads_one_candle_at_a_time() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [px, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let mid = py + ph / 2.0;

    // The middle of the plot is the middle candle, and the header and date read that candle.
    hover_plot(&mut rt, px + pw * 0.5, mid);
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.hover, Some(30));
    assert_eq!(chart.plot_w, pw, "the plot reports its own width");
    assert_header_reads(&rt, 30);
    let date = crate::model::format_date(chart.candles[30].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(date.as_str())
    );
    assert!(
        rt.presented("chart/readout").is_none(),
        "the plot carries no price box"
    );
    // The date is centred on the pointed candle's vertical line.
    let centre = (30.0 + 0.5) / 60.0 * pw;
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        (dx + dw * 0.5 - (px + centre)).abs() < 0.6,
        "the date is centred on the candle's line: {} vs {}",
        dx + dw * 0.5,
        px + centre
    );

    // The last slot is the newest candle, and the header follows the pointer there.
    hover_plot(&mut rt, px + pw - 1.0, mid);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));
    assert_header_reads(&rt, 59);
    // At the far right the date may lean a little into the panel's padding, never past it.
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        dx >= px - 12.5 && dx + dw <= px + pw + 12.5,
        "the date stays by the plot: {dx}+{dw}"
    );

    // Leaving the plot puts the newest candle back on show.
    hover_plot(&mut rt, 5.0, 5.0);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, None);
    assert_header_reads(&rt, 59);
    let newest = crate::model::format_date(rt.state.chart.as_ref().unwrap().candles[59].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(newest.as_str())
    );
}

#[test]
fn the_volume_histogram_sits_under_the_candles_and_reads_the_same_column() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [_, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let [vx, vy, vw, vh] = rt.presented("chart/volume/plot").unwrap().0;
    assert!((vw - pw).abs() < 0.5, "the histogram shares the candle width");
    assert!(vy >= py + ph, "the histogram sits under the candles");
    assert!((vh - 44.0).abs() < 0.5, "and keeps its own height: {vh}");
    assert!(rt.presented("chart/volume/bars").is_some());

    // Pointing at the histogram reads the same column, but names no price row, so no box.
    hover_plot(&mut rt, vx + vw * 0.5, vy + vh * 0.5);
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.hover, Some(30));
    assert!(rt.presented("chart/readout").is_none(), "there is no price box");
    let volume = crate::model::format_volume(&chart.candles[30].volume);
    let turnover = crate::model::format_volume(&chart.candles[30].quote_volume);
    assert_eq!(
        element_text(&rt, "chart/volume/base").as_deref(),
        Some(volume.as_str()),
        "the row reads the pointed candle's volume"
    );
    assert_eq!(
        element_text(&rt, "chart/volume/turnover").as_deref(),
        Some(turnover.as_str()),
        "the row reads the pointed candle's turnover"
    );
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!((dx + dw * 0.5 - (vx + (30.0 + 0.5) / 60.0 * vw)).abs() < 0.6);
}

#[test]
fn yearly_candles_fold_utc_months_and_sum_both_volumes() {
    let day = 86_400_000;
    let jan_2025 = 1_735_689_600_000;
    let feb_2025 = jan_2025 + 31 * day;
    let mar_2025 = feb_2025 + 28 * day;
    let jan_2026 = 1_767_225_600_000;
    let month = |time_ms: i64,
                 open: &str,
                 high: &str,
                 low: &str,
                 close: &str,
                 volume: &str,
                 quote_volume: &str| Candle {
        time_ms,
        open: open.into(),
        high: high.into(),
        low: low.into(),
        close: close.into(),
        volume: volume.into(),
        quote_volume: quote_volume.into(),
    };
    // The monthly decimals are deliberately awkward: 9.9 < 10.0, 1.199 < 1.20.
    let years = crate::model::year_candles(vec![
        month(jan_2025, "100", "9.9", "1.20", "5", "10", "100"),
        month(feb_2025, "5", "10.0", "1.199", "7", "20", "300"),
        month(mar_2025, "7", "9.95", "1.30", "4", "5", "50"),
        month(jan_2026, "4", "8", "2", "6", "1", "10"),
    ]);
    assert_eq!(years.len(), 2);
    let first = &years[0];
    assert_eq!(first.time_ms, jan_2025);
    assert_eq!(first.open, "100", "the year opens with January's open");
    assert_eq!(first.high, "10.0", "the highest monthly high keeps its own string");
    assert_eq!(first.low, "1.199", "the lowest monthly low keeps its own string");
    assert_eq!(first.close, "4", "the year closes with the last month's close");
    assert_eq!(first.volume, "35.00000000", "base volumes add up");
    assert_eq!(first.quote_volume, "450.00000000", "turnovers add up");
    let last = &years[1];
    assert_eq!(last.time_ms, jan_2026);
    assert_eq!(last.open, "4");
    assert_eq!(last.high, "8");
    assert_eq!(last.low, "2");
    assert_eq!(last.close, "6");
    assert_eq!(last.volume, "1");
    assert_eq!(last.quote_volume, "10");
    assert_eq!(crate::model::format_year(first.time_ms), "2025");
    assert_eq!(crate::model::format_year(last.time_ms), "2026");
}

#[test]
fn the_year_tab_reads_a_monthly_series_as_utc_years() {
    crate::i18n::set_locale(0);
    assert_eq!(crate::model::Interval::Year.index(), 3);
    assert_eq!(
        crate::model::Interval::from_index(3),
        crate::model::Interval::Year
    );
    // The year series is built from UTC months on both exchanges.
    assert_eq!(crate::model::Interval::Year.binance(), "1M");
    assert_eq!(crate::model::Interval::Year.okx(), "1Mutc");

    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(24),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (x, y) = rt.find("chart/interval/year").expect("a year tab");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.interval, crate::model::Interval::Year);
    assert_eq!(chart.phase, crate::app::ChartPhase::Loading);
    assert!(chart.candles.is_empty(), "the old series goes with the tab");
}

#[test]
fn the_volume_row_splits_turnover_and_volume_into_two_columns() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [tx, ty, tw, _] = rt.presented("chart/volume/turnover").unwrap().0;
    let [vx, vy, _, _] = rt.presented("chart/volume/base").unwrap().0;
    assert!(tx < vx, "turnover is the left column");
    assert!(tx + tw <= vx + 0.5, "the columns do not overlap: {tx}+{tw} vs {vx}");
    assert!((ty - vy).abs() < 0.6, "both figures share a line");
}

/// Move the pointer over the plot and let the move and its commit land.
fn hover_plot(rt: &mut rune::Runtime<crate::app::State>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt.settle_all();
}

/// One element's shown text, looked up by key.
fn element_text(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
}

/// The header's five figures are the candle at `index`, taken from the exchange's raw strings.
fn assert_header_reads(rt: &rune::Runtime<crate::app::State>, index: usize) {
    let candles = &rt.state.chart.as_ref().expect("chart").candles;
    let candle = &candles[index];
    for (field, raw) in [
        ("open", &candle.open),
        ("high", &candle.high),
        ("low", &candle.low),
        ("close", &candle.close),
    ] {
        let key = format!("chart/stat/{field}");
        assert_eq!(
            element_text(rt, &key).as_deref(),
            Some(format_price(raw).as_str()),
            "{key} reads candle {index}"
        );
    }
    assert_eq!(
        element_text(rt, "chart/volume/base").as_deref(),
        Some(crate::model::format_volume(&candle.volume).as_str()),
        "the volume reads candle {index}"
    );
    assert_eq!(
        element_text(rt, "chart/volume/turnover").as_deref(),
        Some(crate::model::format_volume(&candle.quote_volume).as_str()),
        "the turnover reads candle {index}"
    );
}

#[test]
fn dragging_across_the_plot_scrubs_the_candles() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_chart(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        crate::model::Interval::Day,
        chart_fixture(60),
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let [px, py, pw, ph] = rt.presented("chart/candles").unwrap().0;
    let mid = py + ph / 2.0;

    rt.pointer_down(px + 2.0, mid);
    rt.pointer_move(px + 20.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.pointer_move(px + pw - 2.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));

    rt.pointer_up(px + pw - 2.0, mid);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));
}

#[test]
fn shift_decimal_moves_the_point_without_a_float() {
    let shift = crate::model::shift_decimal;
    assert_eq!(shift("597743", 2), "59774300");
    assert_eq!(shift("352270", -3), "352.270");
    assert_eq!(shift("12.5", 2), "1250");
    assert_eq!(shift("-1.48", 1), "-14.8");
    assert_eq!(shift("10", -4), "0.0010");
}

#[test]
fn a_share_row_reads_its_code_above_its_name() {
    crate::i18n::set_locale(0);
    let cn = Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行");
    assert_eq!(cn.key(), "cn_stock/1.600000");
    assert_eq!(cn.title(), "600000");
    assert_eq!(cn.subtitle(), "浦发银行");
    assert_eq!(cn.badge(), "浦发银行");
    assert_eq!(cn.quote, "CNY");

    let us = Watched::listed(ExchangeId::UsStock, "105.AAPL", "aapl", "苹果");
    assert_eq!(us.base, "AAPL");
    assert_eq!(us.quote, "USD");

    let pair = Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT");
    assert_eq!(pair.title(), "BTC / USDT");
    assert_eq!(pair.subtitle(), ExchangeId::Binance.name());
    assert_eq!(pair.badge(), "BTC");
}

#[test]
fn eastmoney_quote_scales_its_integer_and_reads_the_change() {
    let json = r#"{"rc":0,"data":{"f43":352270,"f44":353850,"f45":348140,"f58":"苹果",
        "f59":3,"f60":354050,"f86":1796850000,"f170":-50}}"#;
    let quote = crate::exchanges::eastmoney::parse_quote(json).expect("quote");
    assert_eq!(quote.last, "352.270");
    assert_eq!(quote.high.as_deref(), Some("353.850"));
    assert_eq!(quote.low.as_deref(), Some("348.140"));
    assert_eq!(quote.change_pct, Some(-0.5));
    assert_eq!(quote.at_ms, 1_796_850_000_000);
}

#[test]
fn eastmoney_quote_skips_an_instrument_it_does_not_price() {
    let suspended =
        r#"{"rc":0,"data":{"f43":"-","f44":"-","f45":"-","f59":2,"f60":"-","f86":0,"f170":"-"}}"#;
    assert!(crate::exchanges::eastmoney::parse_quote(suspended).is_none());
    let unknown = r#"{"rc":0,"data":null}"#;
    assert!(crate::exchanges::eastmoney::parse_quote(unknown).is_none());
}

#[test]
fn eastmoney_candles_count_shares_on_both_markets() {
    let cn = r#"{"rc":0,"data":{"klines":["2026-12-10,10.34,10.27,10.35,10.19,561570,577398790.00"]}}"#;
    let candles = crate::exchanges::eastmoney::parse_candles(cn, "1.600000").unwrap();
    assert_eq!(candles.len(), 1);
    let candle = &candles[0];
    // Eastmoney orders date, open, close, high, low.
    assert_eq!(candle.open, "10.34");
    assert_eq!(candle.close, "10.27");
    assert_eq!(candle.high, "10.35");
    assert_eq!(candle.low, "10.19");
    assert_eq!(candle.volume, "56157000", "an A-share lot is a hundred shares");
    assert_eq!(candle.quote_volume, "577398790.00");
    assert_eq!(
        candle.time_ms,
        crate::model::parse_date_ms("2026-12-10").unwrap()
    );

    let us = r#"{"rc":0,"data":{"klines":["2026-12-09,348.840,352.270,354.700,345.330,99816031,35055211008.000"]}}"#;
    let candles = crate::exchanges::eastmoney::parse_candles(us, "105.AAPL").unwrap();
    assert_eq!(candles[0].volume, "99816031", "a US listing counts shares");
}

#[test]
fn eastmoney_search_keeps_the_market_it_was_asked_for() {
    let json = r#"{"QuotationCodeTable":{"Data":[
        {"Code":"AAPL","Name":"苹果","Classify":"UsStock","QuoteID":"105.AAPL"},
        {"Code":"AAPL22","Name":"Apple Inc Notes 2022","Classify":"UsStock","QuoteID":"105.AAPL22"},
        {"Code":"600000","Name":"浦发银行","Classify":"AStock","QuoteID":"1.600000"},
        {"Code":"510300","Name":"沪深300ETF","Classify":"Fund","QuoteID":"1.510300"}
    ]}}"#;
    let us = crate::exchanges::eastmoney::parse_search(json, ExchangeId::UsStock, 10);
    assert_eq!(us.len(), 1, "a note with digits in its code is not a share");
    assert_eq!(us[0].symbol, "105.AAPL");
    assert_eq!(us[0].base, "AAPL");
    assert_eq!(us[0].quote, "USD");
    assert_eq!(us[0].name, "苹果");

    let cn = crate::exchanges::eastmoney::parse_search(json, ExchangeId::CnStock, 10);
    assert_eq!(cn.len(), 1, "a fund is not a share");
    assert_eq!(cn[0].symbol, "1.600000");
    assert_eq!(cn[0].quote, "CNY");
    assert_eq!(cn[0].name, "浦发银行");
}

#[test]
fn one_failing_source_among_five_is_that_sources_error() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.feed = crate::app::FeedState::Partial(vec![(ExchangeId::Okx, FetchError::Timeout)]);
    let text = state.feed_error().expect("one source down is not the network");
    assert!(text.contains("OKX"), "{text}");

    state.feed = crate::app::FeedState::Partial(vec![
        (ExchangeId::Binance, FetchError::Timeout),
        (ExchangeId::Okx, FetchError::Network),
        (ExchangeId::UsStock, FetchError::Timeout),
        (ExchangeId::CnStock, FetchError::Timeout),
        (ExchangeId::Index, FetchError::Timeout),
    ]);
    assert_eq!(
        state.feed_error(),
        Some(crate::t!("feed.network_error").to_string())
    );
}

#[test]
fn tapping_a_share_row_opens_its_chart_with_the_sources_own_id() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::listed(ExchangeId::UsStock, "105.AAPL", "AAPL", "苹果"),
        "352.270",
        0.84,
        1,
    );
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    assert_eq!(
        element_text(&rt, "row/us_stock/105.AAPL/title").as_deref(),
        Some("AAPL")
    );
    assert_eq!(
        element_text(&rt, "row/us_stock/105.AAPL/subtitle").as_deref(),
        Some("苹果")
    );

    let (x, y) = rt.find("row/us_stock/105.AAPL").expect("row");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().expect("the row opens the chart");
    assert_eq!(chart.row.symbol, "105.AAPL");
    assert_eq!(chart.row.title(), "AAPL");
}

#[test]
fn an_index_row_leads_with_its_name_and_keeps_its_code_below() {
    let row = Watched::listed(ExchangeId::Index, "1.000300", "000300", "沪深300");
    assert_eq!(row.key(), "index/1.000300");
    assert_eq!(row.title(), "沪深300");
    assert_eq!(row.subtitle(), "000300");
    assert_eq!(row.badge(), "沪深300");
    assert_eq!(row.quote, "PTS", "an index is counted in points, not in a currency");
}

#[test]
fn eastmoney_search_files_indices_apart_from_shares() {
    let json = r#"{"QuotationCodeTable":{"Data":[
        {"Code":"000300","Name":"沪深300","Classify":"Index","QuoteID":"1.000300"},
        {"Code":"399006","Name":"创业板指","Classify":"Index","QuoteID":"0.399006"},
        {"Code":"NDX100","Name":"纳斯达克100","Classify":"UniversalIndex","QuoteID":"100.NDX100"},
        {"Code":"HXC","Name":"纳斯达克中国金龙指数","Classify":"NDI","QuoteID":"251.HXC"},
        {"Code":"600000","Name":"浦发银行","Classify":"AStock","QuoteID":"1.600000"},
        {"Code":"510300","Name":"沪深300ETF","Classify":"Fund","QuoteID":"1.510300"},
        {"Code":"AAPL","Name":"苹果","Classify":"UsStock","QuoteID":"105.AAPL"}
    ]}}"#;
    let hits = crate::exchanges::eastmoney::parse_search(json, ExchangeId::Index, 10);
    assert_eq!(hits.len(), 4, "shares and funds are not indices");
    assert_eq!(hits[0].symbol, "1.000300");
    assert_eq!(hits[0].quote, "PTS");
    assert_eq!(hits[0].name, "沪深300");
    assert!(hits.iter().any(|hit| hit.symbol == "100.NDX100"));
    assert!(hits.iter().any(|hit| hit.symbol == "251.HXC"));

    // The share sources keep their own classes: an index is not a share.
    let cn = crate::exchanges::eastmoney::parse_search(json, ExchangeId::CnStock, 10);
    assert_eq!(cn.len(), 1);
    assert_eq!(cn[0].base, "600000");
}

#[test]
fn an_index_candle_counts_lots_by_its_own_market() {
    // The CSI 300 counts aggregate lots like an A-share; the Nasdaq 100 counts shares.
    let csi = r#"{"rc":0,"data":{"klines":["2026-12-10,4009.06,4016.95,4053.65,3993.71,179053753,435742169158.00"]}}"#;
    let candle = &crate::exchanges::eastmoney::parse_candles(csi, "1.000300").unwrap()[0];
    assert_eq!(candle.close, "4016.95");
    assert_eq!(candle.volume, "17905375300", "an A-share lot is a hundred shares");
    assert_eq!(candle.quote_volume, "435742169158.00");

    let ndx = r#"{"rc":0,"data":{"klines":["2026-12-09,23920.44,24063.38,24159.43,23674.98,7913897728,0.00"]}}"#;
    let candle = &crate::exchanges::eastmoney::parse_candles(ndx, "100.NDX100").unwrap()[0];
    assert_eq!(candle.volume, "7913897728", "a US listing counts shares");
    assert_eq!(candle.quote_volume, "0.00", "the portal publishes no index turnover");
}
#[test]
#[ignore = "hits the live public endpoints; run manually"]
fn live_stock_apis_answer() {
    let registry = crate::exchanges::Registry::new();

    let us = registry.search("AAPL");
    assert!(!us.hits.is_empty(), "search: {:?}", us.errors);
    let us_hit = us
        .hits
        .iter()
        .find(|hit| hit.exchange == ExchangeId::UsStock && hit.base == "AAPL")
        .expect("AAPL");

    let cn = registry.search("600000");
    assert!(!cn.hits.is_empty(), "search: {:?}", cn.errors);
    let cn_hit = cn
        .hits
        .iter()
        .find(|hit| hit.exchange == ExchangeId::CnStock && hit.base == "600000")
        .expect("600000");

    let rows = vec![us_hit.watched(), cn_hit.watched()];
    let feed = registry.feed(&rows);
    assert_eq!(feed.quotes.len(), 2, "feed errors: {:?}", feed.errors);
    for (_, quote) in &feed.quotes {
        assert!(!quote.last.is_empty());
        assert!(quote.last.parse::<f64>().is_ok_and(|last| last > 0.0));
        assert!(quote.change_pct.is_some());
    }

    for (exchange, symbol) in [
        (ExchangeId::UsStock, us_hit.symbol.as_str()),
        (ExchangeId::CnStock, cn_hit.symbol.as_str()),
    ] {
        let day = registry
            .candles(exchange, symbol, crate::model::Interval::Day, 60)
            .unwrap();
        assert!(!day.is_empty(), "{exchange:?} daily");
        for pair in day.windows(2) {
            assert!(
                pair[0].time_ms < pair[1].time_ms,
                "{exchange:?} candles are ordered"
            );
        }
        for candle in &day {
            assert!(
                candle.close.parse::<f64>().is_ok_and(|close| close > 0.0),
                "{exchange:?} close {}",
                candle.close
            );
            assert!(!candle.volume.is_empty() && !candle.quote_volume.is_empty());
        }

        let years = registry
            .candles(exchange, symbol, crate::model::Interval::Year, 60)
            .unwrap();
        assert!(years.len() >= 3, "{exchange:?} years: {}", years.len());
        assert!(
            crate::model::format_date(years[0].time_ms).ends_with("-01-01"),
            "{exchange:?} year starts on January 1st"
        );
    }

    // Indices: the A-share ones and the US ones are one source with one shape.
    let index = registry.search("沪深300");
    assert!(!index.hits.is_empty(), "index search: {:?}", index.errors);
    let csi = index
        .hits
        .iter()
        .find(|hit| hit.symbol == "1.000300")
        .expect("CSI 300");
    let feed = registry.feed(&[csi.watched()]);
    assert_eq!(feed.quotes.len(), 1, "index feed errors: {:?}", feed.errors);
    assert!(feed.quotes[0].1.change_pct.is_some());

    let ndx = registry
        .candles(ExchangeId::Index, "100.NDX100", crate::model::Interval::Day, 60)
        .unwrap();
    assert!(!ndx.is_empty(), "nasdaq daily");
    let years = registry
        .candles(ExchangeId::Index, "100.NDX100", crate::model::Interval::Year, 60)
        .unwrap();
    assert!(years.len() >= 3, "nasdaq years: {}", years.len());
    assert!(crate::model::format_date(years[0].time_ms).ends_with("-01-01"));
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

// --- Cloudflare R2 sync -------------------------------------------------------------

fn saved_token(rev: &str) -> crate::sync::R2Config {
    crate::sync::R2Config {
        account: "0123456789abcdef0123456789abcdef".into(),
        access_key: "AKIAIOSFODNN7EXAMPLE".into(),
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        rev: rev.into(),
        dirty: false,
    }
}

#[test]
fn the_settings_page_shows_the_r2_form_until_a_token_is_saved() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Settings;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 1700.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    for key in [
        "settings/sync/account",
        "settings/sync/access-key",
        "settings/sync/secret",
        "settings/sync/bucket",
        "settings/sync/connect",
    ] {
        assert!(rt.presented(key).is_some(), "the form shows {key}");
    }
    assert!(
        rt.presented("settings/sync/delete").is_none(),
        "nothing is saved yet, so there is nothing to delete"
    );

    // A blank token is refused here, without a request, and the form keeps its place.
    press(&mut rt, "settings/sync/connect");
    assert_eq!(rt.state.sync_error, Some(crate::sync::R2Error::Fields));
    assert!(rt.state.r2.is_none(), "a rejected token is not saved");
    assert!(
        rt.presented("settings/sync-error").is_some(),
        "the form says what is wrong"
    );
    assert!(rt.presented("settings/sync/account").is_some());
}

#[test]
fn a_saved_token_shows_what_is_saved_and_a_delete_control_instead_of_the_form() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Settings;
    state.r2 = Some(saved_token("2f1c8a"));
    state.sync_phase = crate::app::SyncPhase::Idle;
    // The copy is read by the frame below, so the locale is pinned right before it.
    crate::i18n::set_locale(0);
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 1700.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    assert!(
        rt.presented("settings/sync/account").is_none(),
        "the fields are gone once the token is saved"
    );
    // Another test may hold the process-wide locale, so both columns are accepted.
    let status = element_text(&rt, "settings/sync-status").unwrap_or_default();
    assert!(
        status == "Saved" || status == "已填入",
        "the saved token reads as saved, got {status}"
    );
    assert!(rt.presented("settings/sync/delete").is_some());

    // Delete forgets the token and brings the form back.
    press(&mut rt, "settings/sync/delete");
    assert!(rt.state.r2.is_none());
    assert_eq!(rt.state.sync_phase, crate::app::SyncPhase::Off);
    assert!(rt.state.sync_error.is_none());
    assert!(rt.presented("settings/sync/account").is_some());
    // The button leaves with a fade, so the gone check is the layout one.
    assert!(rt.find("settings/sync/delete").is_none());
}

#[test]
fn a_local_change_is_only_uploaded_when_a_token_is_saved() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.add(Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"));
    assert!(
        !state.sync_dirty,
        "with no token there is nowhere to send the list"
    );

    state.r2 = Some(saved_token("2f1c8a"));
    state.sync_phase = crate::app::SyncPhase::Idle;
    state.add(Watched::new(ExchangeId::Okx, "ETH-USDT", "ETH", "USDT"));
    assert!(state.sync_dirty, "the change waits for the next upload");
    assert!(
        state.r2.as_ref().is_some_and(|token| token.dirty),
        "an upload that never lands is retried before the next run reads"
    );

    state.sync_dirty = false;
    state.move_watched(1, 0);
    assert!(state.sync_dirty, "a reorder is a change too");

    state.sync_dirty = false;
    state.remove(&Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT").key());
    assert!(state.sync_dirty, "a removal is a change too");
}

#[test]
fn a_downloaded_revision_replaces_the_local_list_and_its_cached_quotes() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.seed_quote(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "50100.82000000",
        5.62,
        1_800_000_000_000,
    );
    let remote = vec![
        Watched::new(ExchangeId::Okx, "ETH-USDT", "ETH", "USDT"),
        Watched::new(ExchangeId::Binance, "SOLUSDT", "SOL", "USDT"),
    ];
    state.adopt_remote(remote.clone());

    assert_eq!(state.watched, remote, "the remote list is the list now");
    assert_eq!(state.prefs.watched, remote, "and it is what gets saved");
    assert!(
        state.quotes.is_empty(),
        "the quotes belonged to the rows that are gone"
    );
}

#[test]
fn a_watchlist_object_round_trips_and_refuses_foreign_bytes() {
    let rows = vec![
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行"),
    ];
    let bytes = crate::sync::encode("9f2c", &rows).unwrap();
    assert_eq!(
        crate::sync::decode(&bytes).unwrap(),
        crate::sync::Remote {
            rev: "9f2c".into(),
            rows,
        }
    );
    assert_eq!(
        crate::sync::decode(b"<html>not ours</html>").unwrap_err(),
        crate::sync::R2Error::Parse
    );
    assert_eq!(
        crate::sync::decode(br#"{"rev":"","watched":[]}"#).unwrap_err(),
        crate::sync::R2Error::Parse,
        "an object without a revision cannot be compared"
    );
}

#[test]
fn a_revision_is_32_hex_digits_and_never_repeats() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..256 {
        let rev = crate::sync::new_rev();
        assert_eq!(rev.len(), 32, "128 bits of revision: {rev}");
        assert!(rev.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(seen.insert(rev), "two uploads never share a revision");
    }
}

#[test]
fn a_token_is_checked_for_shape_before_it_is_used() {
    let token = saved_token("");
    assert!(token.is_complete());
    assert!(
        !crate::sync::R2Config {
            account: "0123456789abcdef0123456789abcde".into(),
            ..token.clone()
        }
        .is_complete(),
        "an account id is 32 hex digits"
    );
    assert!(
        !crate::sync::R2Config { secret: String::new(), ..token.clone() }.is_complete(),
        "the secret is required"
    );
    assert!(
        crate::sync::R2Config {
            access_key: " AKIA ".into(),
            account: " 0123456789ABCDEF0123456789ABCDEF ".into(),
            ..token.clone()
        }
        .tidy()
        .is_complete(),
        "a pasted token is trimmed and its account case folded"
    );
    // The bucket is the build's own, so there is nothing to type or validate.
    assert_eq!(crate::sync::BUCKET, "market");
}

#[test]
fn a_scene_never_asks_r2_anything() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.r2 = Some(saved_token("2f1c8a"));
    state.sync_phase = crate::app::SyncPhase::Idle;
    state.screen = crate::app::Screen::Settings;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.poll = Some(crate::poll);
    rt.frame(0.0);
    rt.settle_all();
    // Well past the first check that a configured app would start.
    rt.frame(40.0);
    rt.settle_all();

    assert_eq!(rt.state.sync_phase, crate::app::SyncPhase::Idle);
    assert_eq!(rt.state.sync_next, 0.0, "a scene arms no sync timer");
    assert!(rt.state.sync_error.is_none());
}

#[test]
fn r2_json_keeps_the_account_and_the_revision_but_never_the_token() {
    let token = crate::sync::R2Config {
        dirty: true,
        ..saved_token("2f1c8a")
    };
    let text = crate::sync::file_text(&token).unwrap();
    assert!(text.contains(&token.account), "the account finds the store entry again");
    assert!(text.contains("2f1c8a"), "the revision is what a check compares");
    assert!(text.contains("\"dirty\": true"), "an upload that never landed is retried");
    assert!(
        !text.contains(&token.access_key) && !text.contains(&token.secret),
        "the two S3 keys are credential store business, not a file field: {text}"
    );
}

#[test]
fn the_token_round_trips_through_the_platform_store() {
    let account = "0123456789abcdef0123456789abcdef";
    let token = crate::secret::Token {
        access_key: "AKIAIOSFODNN7EXAMPLE".into(),
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
    };
    crate::secret::save(account, &token).unwrap();
    assert_eq!(
        crate::secret::load(),
        Some(token.clone()),
        "what a worker wrote is what the next launch reads"
    );
    // A token that reaches a log or a panic message is a token out of the store.
    let debug = format!("{token:?}");
    assert!(!debug.contains(&token.secret) && !debug.contains(&token.access_key));

    crate::secret::forget().unwrap();
    assert_eq!(crate::secret::load(), None, "forget leaves no entry behind");
}

/// What R2 holds right now, with the token from the environment. Read-only: nothing is
/// created and nothing is uploaded, so a failed run never leaves an empty object behind.
///
/// ```text
/// $env:MARKET_R2_ACCOUNT="..."; $env:MARKET_R2_ACCESS_KEY="..."; $env:MARKET_R2_SECRET="..."
/// cargo test --offline live_r2_answers -- --ignored --nocapture
/// ```
#[test]
#[ignore = "network + MARKET_R2_ACCOUNT / MARKET_R2_ACCESS_KEY / MARKET_R2_SECRET"]
fn live_r2_answers() {
    let (Ok(account), Ok(access_key), Ok(secret)) = (
        std::env::var("MARKET_R2_ACCOUNT"),
        std::env::var("MARKET_R2_ACCESS_KEY"),
        std::env::var("MARKET_R2_SECRET"),
    ) else {
        println!("set MARKET_R2_ACCOUNT / MARKET_R2_ACCESS_KEY / MARKET_R2_SECRET to probe R2");
        return;
    };
    let config = crate::sync::R2Config {
        account,
        access_key,
        secret,
        rev: String::new(),
        dirty: false,
    }
    .tidy();
    assert!(config.is_complete(), "the token in the environment is incomplete");
    match crate::sync::peek(&config) {
        Ok(Some(remote)) => println!(
            "R2 holds {} rows at revision {}",
            remote.rows.len(),
            remote.rev
        ),
        Ok(None) => println!("R2 has no {} object in {}", crate::sync::OBJECT_KEY, crate::sync::BUCKET),
        Err(error) => panic!("R2 read failed: {error:?}"),
    }
}

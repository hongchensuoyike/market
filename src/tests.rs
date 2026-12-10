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
fn preferences_drop_duplicates_and_keep_one_exchange() {
    let mut prefs = Prefs {
        watched: vec![
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
            Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
        ],
        binance: false,
        okx: false,
        refresh_secs: 7,
        ..Prefs::default()
    };
    prefs.sanitize();
    assert_eq!(prefs.watched.len(), 2);
    assert!(prefs.binance);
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
fn the_bottom_tabs_switch_screens_in_a_fixed_order() {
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

    let (watch_x, _) = rt.find("menu/watchlist").unwrap();
    let (markets_x, _) = rt.find("menu/markets").unwrap();
    let (settings_x, _) = rt.find("menu/settings").unwrap();
    assert!(
        watch_x < markets_x && markets_x < settings_x,
        "markets sits between watchlist and settings: {watch_x}, {markets_x}, {settings_x}"
    );

    for (key, screen) in [
        ("menu/markets", crate::app::Screen::Markets),
        ("menu/settings", crate::app::Screen::Settings),
        ("menu/watchlist", crate::app::Screen::Watchlist),
    ] {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        assert_eq!(rt.state.screen, screen);
    }
}

#[test]
fn adding_from_search_keeps_the_sheet_open() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.open_search();
    state.query = rune::TextEdit::new("BTC");
    state.hits = vec![crate::model::SearchHit {
        exchange: ExchangeId::Binance,
        symbol: "BTCUSDT".into(),
        base: "BTC".into(),
        quote: "USDT".into(),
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

    assert!(rt.state.search_open, "the sheet stays open to add more");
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
fn swiping_a_row_left_reveals_delete_and_deletes_the_row() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    let open = |rt: &mut rune::Runtime<crate::app::State>| {
        rt.touch(1, rune::TouchPhase::Started, x, y, 0.0);
        rt.touch(1, rune::TouchPhase::Moved, x - 120.0, y, 0.25);
        rt.touch(1, rune::TouchPhase::Ended, x - 120.0, y, 0.5);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
    };
    open(&mut rt);
    assert!(rt.state.swipe.is_open(&"binance/BTCUSDT".to_string()));

    let delete_key = "watchlist/swipe/binance/BTCUSDT-action-delete";
    let [ax, _, aw, _] = rt.presented(delete_key).unwrap().0;
    assert!((aw - 76.0).abs() < 0.5, "delete action width: {aw}");
    assert!(ax + aw <= 390.0, "delete action inside the window: {ax}+{aw}");

    let (ax, ay) = rt.find(delete_key).unwrap();
    rt.pointer_down(ax, ay);
    rt.pointer_up(ax, ay);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.watched.is_empty());
}

#[test]
fn dragging_a_row_left_with_the_mouse_reveals_delete_and_deletes_the_row() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x - 40.0, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_move(x - 120.0, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x - 120.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(
        rt.state.swipe.is_open(&"binance/BTCUSDT".to_string()),
        "open row: {:?}",
        rt.state.swipe.phase()
    );

    let delete_key = "watchlist/swipe/binance/BTCUSDT-action-delete";
    let [ax, _, aw, _] = rt.presented(delete_key).unwrap().0;
    assert!((aw - 76.0).abs() < 0.5, "delete action width: {aw}");
    assert!(ax + aw <= 390.0, "delete action inside the window: {ax}+{aw}");

    let (ax, ay) = rt.find(delete_key).unwrap();
    rt.pointer_down(ax, ay);
    rt.pointer_up(ax, ay);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.watched.is_empty());
}

#[test]
fn a_small_sideways_drag_leaves_the_delete_tray_closed() {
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

    let key = "binance/BTCUSDT".to_string();
    let content = "watchlist/swipe/binance/BTCUSDT-content";
    let resting = rt.presented(content).unwrap().0[0];
    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();

    // Under the dead zone: no tray, no movement, no drag state.
    rt.pointer_down(x, y);
    rt.pointer_move(x - 20.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.swipe.is_dragging(&key));
    assert!(rt.state.swipe.open_row().is_none());
    let still = rt.presented(content).unwrap().0[0];
    assert!((still - resting).abs() < 0.5, "content at {still}, rest {resting}");
    rt.pointer_up(x - 20.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    // Past it: the tray starts revealing with the excess travel.
    rt.pointer_down(x, y);
    rt.pointer_move(x - 60.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.swipe.is_dragging(&key));
    let moved = rt.presented(content).unwrap().0[0];
    assert!(
        moved < resting - 20.0,
        "60 pt of travel reveals about 28 pt: content at {moved}"
    );
    rt.pointer_up(x - 60.0, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
}

#[test]
fn opening_one_row_closes_the_previous_row() {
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

    let btc = "binance/BTCUSDT".to_string();
    let eth = "binance/ETHUSDT".to_string();
    let btc_content = "watchlist/swipe/binance/BTCUSDT-content";
    let closed_x = rt.presented(btc_content).unwrap().0[0];
    let (bx, by) = rt.find("row/binance/BTCUSDT").unwrap();
    let (ex, ey) = rt.find("row/binance/ETHUSDT").unwrap();

    let drag = |rt: &mut rune::Runtime<crate::app::State>, x: f32, y: f32| {
        rt.pointer_down(x, y);
        rt.pointer_move(x - 40.0, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(x - 120.0, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x - 120.0, y);
        rt.frame(1.0 / 60.0);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        rt.settle_all();
    };

    drag(&mut rt, bx, by);
    assert!(rt.state.swipe.is_open(&btc));
    let open_x = rt.presented(btc_content).unwrap().0[0];
    assert!((open_x - (closed_x - 76.0)).abs() < 1.0, "content at {open_x}");

    drag(&mut rt, ex, ey);
    assert!(rt.state.swipe.is_open(&eth));
    assert!(!rt.state.swipe.is_open(&btc));
    let closed_again = rt.presented(btc_content).unwrap().0[0];
    assert!((closed_again - closed_x).abs() < 1.0, "content at {closed_again}");
}

#[test]
fn a_press_outside_an_open_tray_only_hides_it() {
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

    let btc = "binance/BTCUSDT".to_string();
    let open = |rt: &mut rune::Runtime<crate::app::State>| {
        let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x - 40.0, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_move(x - 120.0, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x - 120.0, y);
        rt.frame(1.0 / 60.0);
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        rt.settle_all();
        assert!(rt.state.swipe.is_open(&btc));
    };
    let tap = |rt: &mut rune::Runtime<crate::app::State>, key: &str| {
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
    };

    // The open row's own body: hide the tray, do not open its chart.
    open(&mut rt);
    tap(&mut rt, "row/binance/BTCUSDT");
    assert!(rt.state.swipe.open_row().is_none(), "the tray hid");
    assert!(rt.state.chart.is_none(), "the covered row did not open");

    // Another row: same, and that row opens on the next, separate press.
    open(&mut rt);
    tap(&mut rt, "row/binance/ETHUSDT");
    assert!(rt.state.swipe.open_row().is_none(), "the tray hid");
    assert!(rt.state.chart.is_none(), "the covered row did not open");
    tap(&mut rt, "row/binance/ETHUSDT");
    assert_eq!(
        rt.state.chart.as_ref().map(|c| c.row.key()),
        Some("binance/ETHUSDT".to_string()),
        "the second press reaches the row"
    );
    rt.state.chart = None;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    // Empty space below the rows: the page itself hides the tray.
    open(&mut rt);
    rt.pointer_down(195.0, 700.0);
    rt.pointer_up(195.0, 700.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.swipe.open_row().is_none(), "the page hid the tray");

    // A tab: hide the tray and stay on the watchlist for this press.
    open(&mut rt);
    tap(&mut rt, "menu/settings");
    assert!(rt.state.swipe.open_row().is_none(), "the tray hid");
    assert_eq!(rt.state.screen, crate::app::Screen::Watchlist);

    // The watchlist tab's own gesture (back to top and refresh) waits for the next press.
    rt.state.next_refresh = 12.0;
    open(&mut rt);
    tap(&mut rt, "menu/watchlist");
    assert!(rt.state.swipe.open_row().is_none(), "the tray hid");
    assert_eq!(rt.state.next_refresh, 12.0, "the tab did not refresh yet");
}

#[test]
fn holding_a_row_briefly_then_dragging_reorders_the_watchlist() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.15);
    assert!(rt.state.reorder.is_none(), "the 200 ms hold has not elapsed");
    assert_eq!(rt.state.watched[0].key(), "binance/BTCUSDT");

    rt.frame(0.06);
    assert!(rt.state.reorder.is_some(), "a 200 ms hold starts a reorder");
    rt.settle_all();
    let handle = "watchlist/drag-handle/binance/BTCUSDT";
    assert!(
        rt.presented(handle).is_some(),
        "the lifted row shows its drag handle"
    );
    let (_, lifted) = rt.presented("row/binance/BTCUSDT").unwrap();
    let (_, other) = rt.presented("row/binance/ETHUSDT").unwrap();
    assert!(lifted > other, "the rest of the list dims: {lifted} vs {other}");

    // One row down: past half the 66 pt slot.
    rt.pointer_move(x, y + 70.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");
    assert_eq!(rt.state.watched[1].key(), "binance/BTCUSDT");

    rt.pointer_up(x, y + 70.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.reorder.is_none(), "releasing ends the reorder");
    assert_eq!(
        rt.state.prefs.watched[0].key(),
        "binance/ETHUSDT",
        "the new order is kept"
    );

    // A quick press is still the row's own tap, never a reorder.
    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.reorder.is_none());
    assert_eq!(
        rt.state.chart.as_ref().map(|chart| chart.row.key()),
        Some("binance/BTCUSDT".to_string())
    );
}

#[test]
fn mouse_travel_while_holding_still_starts_a_reorder() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    // The hand starts pulling before the hold threshold; the hold must still fire.
    rt.pointer_move(x + 6.0, y + 40.0);
    rt.frame(0.21);
    assert!(rt.state.reorder.is_some(), "travel before the hold must not cancel it");

    rt.pointer_move(x + 6.0, y + 110.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");
    rt.pointer_up(x + 6.0, y + 110.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.reorder.is_none());
}

#[test]
fn a_diagonal_start_still_reaches_the_hold() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.pointer_down(x, y);
    // A hand starting to pull diagonally before the guard time is up.
    rt.pointer_move(x + 50.0, y + 20.0);
    rt.frame(0.21);
    assert!(
        rt.state.reorder.is_some(),
        "a slightly diagonal start must still lift the row"
    );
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
fn right_clicking_a_row_offers_delete() {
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

    let (x, y) = rt.find("row/binance/BTCUSDT").unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    let (mx, my) = rt.find("delete").unwrap();
    rt.pointer_down(mx, my);
    rt.pointer_up(mx, my);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.watched.is_empty());
}

#[test]
fn the_search_sheet_closes_with_escape() {
    let mut state = crate::app::State::default();
    state.scene_state();
    state.open_search();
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
    assert!(!rt.state.search_open);
}

#[test]
#[ignore = "hits the live public endpoints; run manually"]
fn live_apis_answer() {
    let registry = crate::exchanges::Registry::new();
    let search = registry.search("BTC", &ExchangeId::ALL);
    assert!(!search.hits.is_empty(), "search: {:?}", search.errors);
    assert!(search.hits.iter().any(|hit| hit.exchange == ExchangeId::Binance));
    assert!(search.hits.iter().any(|hit| hit.exchange == ExchangeId::Okx));
    let rows = vec![
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
    ];
    let feed = registry.feed(&rows, &ExchangeId::ALL);
    assert_eq!(feed.quotes.len(), 2, "feed errors: {:?}", feed.errors);
    for (_, quote) in feed.quotes {
        assert!(!quote.last.is_empty());
    }
    let markets = registry.market_rows().unwrap();
    assert!(markets.len() >= 80, "markets: {}", markets.len());
    assert!(markets.iter().all(|row| row.exchange == ExchangeId::Binance));
    let feed = registry.feed(&markets, &[ExchangeId::Binance]);
    assert!(feed.errors.is_empty(), "markets feed: {:?}", feed.errors);
    assert!(feed.quotes.len() + 2 >= markets.len(), "quotes: {}", feed.quotes.len());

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
    state.open_search();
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

    // No tab carries a title band: markets and settings both start with their content.
    rt.update(|s: &mut crate::app::State, _| s.screen = crate::app::Screen::Markets);
    rt.frame(0.0);
    rt.settle_all();
    assert!(
        rt.presented("markets/header").is_none(),
        "the markets tab has no title band either"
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
    let top_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert_eq!(
        top_y,
        crate::prefs::DEFAULT_PHONE_TOP_PAD as f32 + crate::theme::metrics::PAD,
        "content starts at the phone-top setting plus the page inset"
    );

    rt.wheel(195.0, 400.0, -200.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    let scrolled_y = rt.presented("watchlist/row/binance/C0USDT").unwrap().0[1];
    assert!(
        scrolled_y < 30.0,
        "rows scroll into the status band instead of stopping below it: {scrolled_y}"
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
fn the_markets_page_lists_ranked_pairs_and_adds_from_the_row() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Markets;
    state.seed_market(
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        "50100.82000000",
        5.62,
        1_800_000_000_000,
    );
    state.seed_market(
        Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"),
        "1490.86000000",
        3.59,
        1_800_000_000_000,
    );
    state.markets.phase = crate::app::MarketsPhase::Ready;
    state.markets.feed = crate::app::FeedState::Ready;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let btc_y = rt.presented("markets/row/binance/BTCUSDT").unwrap().0[1];
    let eth_y = rt.presented("markets/row/binance/ETHUSDT").unwrap().0[1];
    assert!(btc_y < eth_y, "rank order is top to bottom: {btc_y} < {eth_y}");

    let (x, y) = rt.find("markets/add/binance/ETHUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    assert_eq!(rt.state.screen, crate::app::Screen::Markets);
    assert_eq!(rt.state.watched.len(), 1);
    assert_eq!(rt.state.watched[0].key(), "binance/ETHUSDT");
}

#[test]
fn the_markets_page_opens_the_search_sheet() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Markets;
    state.seed_market(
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

    let (x, y) = rt.find("menu/markets-action").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.search_open);
    assert!(rt.presented("search/page").is_some());
}

#[test]
fn the_search_page_keeps_the_bottom_bar_and_a_tab_leaves_it() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Markets;
    state.seed_market(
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

    let (x, y) = rt.find("menu/markets-action").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(rt.state.search_open);

    // The bar is part of the search page: it closes the page, and its slots are plain tabs
    // while the search page stands in for the tab that opened it.
    let [_, page_y, _, page_h] = rt.presented("search/page").unwrap().0;
    let [_, menu_y, _, menu_h] = rt.presented("menu").unwrap().0;
    assert!(
        (page_y + page_h - (menu_y + menu_h)).abs() < 1.0,
        "the bottom bar closes the search page: {} vs {}",
        page_y + page_h,
        menu_y + menu_h
    );
    assert!(rt.find("menu/markets").is_some(), "the slot is a tab here");
    assert!(rt.find("menu/markets-action").is_none());

    let (mx, my) = rt.find("menu/markets").unwrap();
    rt.pointer_down(mx, my);
    rt.pointer_up(mx, my);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(!rt.state.search_open, "a tab press leaves the search page");
    assert_eq!(rt.state.screen, crate::app::Screen::Markets);
    assert!(
        rt.find("menu/markets-action").is_some(),
        "and the slot is the markets action again"
    );
}

#[test]
fn the_markets_slot_turns_from_search_into_back_to_top() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Markets;
    for i in 0..40 {
        state.seed_market(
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
    assert!(!rt.state.markets.scrolled, "the list starts at its top");
    assert!(
        rt.find("menu/markets-action").is_some(),
        "the slot is the search control"
    );
    let top_y = rt.presented("markets/row/binance/C0USDT").unwrap().0[1];

    // Scroll the list down: the same slot offers the way back.
    rt.wheel(195.0, 400.0, -600.0);
    for _ in 0..20 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    assert!(rt.state.markets.scrolled, "a scrolled list swaps the slot");

    let (x, y) = rt.find("menu/markets-action").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    assert!(!rt.state.markets.scrolled, "the slot scrolled the list back");
    let back_y = rt.presented("markets/row/binance/C0USDT").unwrap().0[1];
    assert!(
        (back_y - top_y).abs() < 1.0,
        "the first row is back where it started: {back_y} vs {top_y}"
    );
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
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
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
fn the_ranking_keeps_market_cap_order_and_one_row_per_ticker() {
    let json = r#"[
      {"symbol":"eth","market_cap_rank":2},
      {"symbol":"btc","market_cap_rank":1},
      {"symbol":"wbtc","market_cap_rank":99},
      {"symbol":"BTC","market_cap_rank":100}
    ]"#;
    let rank = crate::exchanges::coingecko::parse_rank(json).unwrap();
    assert_eq!(rank, vec!["BTC", "ETH", "WBTC"]);
}

#[test]
fn the_markets_rows_skip_coins_binance_does_not_trade_against_usdt() {
    use crate::exchanges::binance::Instrument;
    let rank: Vec<String> = ["USDT", "BTC", "NOPE", "ETH"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let instruments = vec![
        Instrument {
            symbol: "BTCUSDT".into(),
            base: "BTC".into(),
            quote: "USDT".into(),
            decimals: 2,
        },
        Instrument {
            symbol: "ETHBTC".into(),
            base: "ETH".into(),
            quote: "BTC".into(),
            decimals: 8,
        },
    ];
    let rows = crate::exchanges::rows_from_rank(&rank, &instruments, 10);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].symbol, "BTCUSDT");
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
    assert!(rt.state.swipe.open_row().is_none(), "a tap is not a swipe");
}

#[test]
fn tapping_a_markets_row_opens_the_chart_modal_and_the_add_star_still_adds() {
    crate::i18n::set_locale(0);
    let mut state = crate::app::State::default();
    state.scene_state();
    state.screen = crate::app::Screen::Markets;
    state.seed_market(
        Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"),
        "1490.86000000",
        3.59,
        1_800_000_000_000,
    );
    state.markets.phase = crate::app::MarketsPhase::Ready;
    let mut rt = rune::Runtime::new(
        state,
        crate::view::view,
        (390.0, 876.0),
        rune::Env { system_dark: true, scale: 2.0 },
    );
    rt.frame(0.0);
    rt.settle_all();

    let (ax, ay) = rt.find("markets/add/binance/ETHUSDT").unwrap();
    rt.pointer_down(ax, ay);
    rt.pointer_up(ax, ay);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.state.watched.len(), 1, "the star adds");
    assert!(rt.state.chart.is_none(), "the star does not open the chart");

    let (x, y) = rt.find("markets/content/binance/ETHUSDT").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(
        rt.state.chart.as_ref().map(|c| c.row.key()),
        Some("binance/ETHUSDT".to_string())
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
    // The phone column starts under the 32 pt titlebar: 32 + 844 / 2.
    assert!(
        (y + h / 2.0 - 454.0).abs() < 0.5,
        "centred vertically: {y}+{h}/2"
    );
    assert!(rt.presented("chart/plot").is_some());
    assert!(rt.presented("chart/interval/day").is_some());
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
        s.screen = crate::app::Screen::Markets;
        s.seed_market(
            Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT"),
            "1490.86000000",
            3.59,
            1_800_000_000_000,
        );
    });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_avatar(&rt, "markets/icon/binance/ETHUSDT");

    rt.update(|s: &mut crate::app::State, _| {
        s.open_search();
        s.query = rune::TextEdit::new("SOL");
        s.hits = vec![crate::model::SearchHit {
            exchange: ExchangeId::Binance,
            symbol: "SOLUSDT".into(),
            base: "SOL".into(),
            quote: "USDT".into(),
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
    // Above the whole ladder: no candle reaches this high in the fixture.
    let top = py + 2.0;

    // The middle of the plot is the middle candle, and the header reads that candle.
    hover_plot(&mut rt, px + pw * 0.5, top);
    let chart = rt.state.chart.as_ref().unwrap();
    assert_eq!(chart.hover, Some(30));
    assert_eq!(chart.level, Some(0), "above the high names the high");
    assert_eq!(chart.plot_w, pw, "the plot reports its own width");
    assert_header_reads(&rt, 30);
    let high = format_price(&chart.candles[30].high);
    let date = crate::model::format_date(chart.candles[30].time_ms);
    assert_eq!(
        element_text(&rt, "chart/readout/value").as_deref(),
        Some(high.as_str())
    );
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(date.as_str())
    );
    // Halfway across the plot leaves room on the right: the box sits on the plot's right
    // edge, away from the candles, and the date sits centred under the pointed column.
    let centre = (30.0 + 0.5) / 60.0 * pw;
    let [bx, by, bw, bh] = rt.presented("chart/readout").unwrap().0;
    assert!(
        (bx + bw - (px + pw - 6.0)).abs() < 0.6,
        "the box sits on the plot's right edge: {} vs {}",
        bx + bw,
        px + pw - 6.0
    );
    assert!(bx > px + centre, "clear of the candles in the middle");
    assert!(by >= py - 0.5 && by + bh <= py + ph + 0.5, "inside the plot");
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        (dx + dw * 0.5 - (px + centre)).abs() < 0.6,
        "the date is centred on the candle's line: {} vs {}",
        dx + dw * 0.5,
        px + centre
    );

    // The last slot is the newest candle, and the header follows the pointer there.
    hover_plot(&mut rt, px + pw - 1.0, top);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, Some(59));
    assert_header_reads(&rt, 59);
    // No room past the newest candle: the box flips to the plot's left edge.
    let [bx, by, bw, bh] = rt.presented("chart/readout").unwrap().0;
    assert!(
        (bx - (px + 6.0)).abs() < 0.6,
        "the box flips to the left edge: {bx} vs {}",
        px + 6.0
    );
    assert!(bx + bw < px + pw, "and stays inside the plot");
    assert!(by >= py - 0.5 && by + bh <= py + ph + 0.5, "inside the plot");
    // At the far right the date may lean a little into the panel's padding, never past it.
    let [dx, _, dw, _] = rt.presented("chart/date/value").unwrap().0;
    assert!(
        dx >= px - 12.5 && dx + dw <= px + pw + 12.5,
        "the date stays by the plot: {dx}+{dw}"
    );

    // Leaving the plot puts the newest candle back on show and drops the readout.
    hover_plot(&mut rt, 5.0, 5.0);
    assert_eq!(rt.state.chart.as_ref().unwrap().hover, None);
    assert_eq!(rt.state.chart.as_ref().unwrap().level, None);
    assert!(rt.presented("chart/readout").is_none());
    assert_header_reads(&rt, 59);
    let newest = crate::model::format_date(rt.state.chart.as_ref().unwrap().candles[59].time_ms);
    assert_eq!(
        element_text(&rt, "chart/date/value").as_deref(),
        Some(newest.as_str())
    );
}

#[test]
fn the_readout_follows_the_candles_own_price_ladder() {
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
    let x = px + 30.5 / 60.0 * pw;
    let candles = rt.state.chart.as_ref().unwrap().candles.clone();
    let candle = &candles[30];
    assert!(
        candle.close.parse::<f32>().unwrap() > candle.open.parse::<f32>().unwrap(),
        "candle 30 is a rising one: its close is the second level"
    );
    let heights = crate::ui::chart::level_heights(&candles, 30);
    let [high, second, third, _] = heights;
    // Highest first: high, close, open, low for this candle.
    let expected = [&candle.high, &candle.close, &candle.open, &candle.low];
    let rows = [
        py + 2.0,                        // above the high
        py + (high + second) / 2.0,      // between the high and the second level
        py + (second + third) / 2.0,     // between the two body prices
        py + ph - 2.0,                   // below the low
    ];
    let mut tops = Vec::new();
    for (level, (y, raw)) in rows.iter().zip(expected.iter()).enumerate() {
        hover_plot(&mut rt, x, *y);
        let chart = rt.state.chart.as_ref().unwrap();
        assert_eq!(chart.level, Some(level as u8), "level {level}");
        assert_eq!(
            element_text(&rt, "chart/readout/value").as_deref(),
            Some(format_price(raw).as_str()),
            "level {level} names its own price"
        );
        let [_, by, _, bh] = rt.presented("chart/readout").unwrap().0;
        assert!(by >= py - 0.5 && by + bh <= py + ph + 0.5, "inside the plot");
        tops.push(by);
    }
    assert!(
        tops[0] < tops[3],
        "the high's box sits above the low's: {tops:?}"
    );

    // A falling candle swaps the middle two: its second level is the open.
    let down_x = px + 31.5 / 60.0 * pw;
    let down = &candles[31];
    assert!(
        down.close.parse::<f32>().unwrap() < down.open.parse::<f32>().unwrap(),
        "candle 31 is a falling one"
    );
    let down_heights = crate::ui::chart::level_heights(&candles, 31);
    hover_plot(&mut rt, down_x, py + (down_heights[0] + down_heights[1]) / 2.0);
    assert_eq!(rt.state.chart.as_ref().unwrap().level, Some(1));
    assert_eq!(
        element_text(&rt, "chart/readout/value").as_deref(),
        Some(format_price(&down.open).as_str()),
        "the falling candle's second level is its open"
    );

    // The keyboard path: a tap focuses the plot, then Down and Up walk the ladder.
    rt.pointer_down(x, py + 2.0);
    rt.pointer_up(x, py + 2.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert_eq!(rt.presented_focus_key(), Some("chart/plot"));
    assert_eq!(rt.state.chart.as_ref().unwrap().level, Some(0));

    for (key, level) in [
        (rune::Key::Down, 1u8),
        (rune::Key::Down, 2),
        (rune::Key::Down, 3),
        (rune::Key::Up, 2),
    ] {
        rt.key(rune::KeyEvent { key: key.clone(), mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        assert_eq!(rt.state.chart.as_ref().unwrap().level, Some(level), "{key:?}");
    }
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
    assert_eq!(chart.level, None);
    assert!(rt.presented("chart/readout").is_none(), "the volume names no price");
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

/// Move the pointer over the plot and let the move, its commit and the readout's redraw land.
/// A pinned box draws its new rect on the frame after the state change that moved it.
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
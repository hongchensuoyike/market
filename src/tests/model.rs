//! Formatting, queries, preferences and small model helpers.

use crate::model::{
    Candle, ExchangeId, FetchError, Pair, Watched, align_benchmark, compare_stats, format_pct,
    format_price, normalize_query, rank_hit,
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
fn only_non_btc_crypto_pairs_compare_against_their_exchanges_btc() {
    let eth = Watched::new(ExchangeId::Binance, "ETHUSDT", "ETH", "USDT");
    assert!(eth.can_compare());
    assert_eq!(eth.btc_benchmark().unwrap().key(), "binance/BTCUSDT");
    assert_eq!(eth.btc_benchmark().unwrap().title(), "BTC / USDT");

    let sol = Watched::new(ExchangeId::Okx, "SOL-USDT", "SOL", "USDT");
    assert!(sol.can_compare());
    assert_eq!(sol.btc_benchmark().unwrap().key(), "okx/BTC-USDT");

    for row in [
        Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT"),
        Watched::new(ExchangeId::Okx, "BTC-USDC", "BTC", "USDC"),
        Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
        Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行"),
        Watched::listed(ExchangeId::Index, "usNDX", "NDX", "纳斯达克"),
    ] {
        assert!(!row.can_compare(), "{} has no BTC benchmark", row.key());
        assert!(row.btc_benchmark().is_none());
    }
}

#[test]
fn a_benchmark_aligns_by_open_time_not_by_index() {
    let candle = |time_ms: i64, close: &str| Candle {
        time_ms,
        open: "1".into(),
        high: "2".into(),
        low: "1".into(),
        close: close.into(),
        volume: "10".into(),
        quote_volume: "10".into(),
    };
    let coin = vec![
        candle(10, "1"),
        candle(20, "1"),
        candle(30, "1"),
        candle(40, "1"),
    ];
    // The benchmark is missing the 20 bar and has one older bar before the timeline.
    let btc = vec![
        candle(0, "9"),
        candle(10, "100"),
        candle(30, "300"),
        candle(40, "400"),
    ];
    let aligned = align_benchmark(&coin, &btc);
    assert_eq!(aligned.len(), 4, "one slot per viewed candle");
    assert_eq!(aligned[0].as_ref().unwrap().close, "100");
    assert!(aligned[1].is_none(), "a missing BTC bar leaves a gap");
    assert_eq!(aligned[2].as_ref().unwrap().close, "300");
    assert_eq!(aligned[3].as_ref().unwrap().close, "400");
}

fn stat_candle(time_ms: i64, open: &str, close: &str, quote_volume: &str) -> Candle {
    Candle {
        time_ms,
        open: open.into(),
        high: open.into(),
        low: close.into(),
        close: close.into(),
        volume: "1".into(),
        quote_volume: quote_volume.into(),
    }
}

#[test]
fn compare_stats_counts_counter_trend_bars_against_shared_slots() {
    let pair = vec![
        stat_candle(1, "10", "12", "300"),
        stat_candle(2, "12", "11", "100"),
        stat_candle(3, "11", "13", "200"),
        stat_candle(4, "13", "14", "999"),
        stat_candle(5, "14", "16", "500"),
    ];
    let btc = vec![
        Some(stat_candle(1, "100", "90", "0")),
        Some(stat_candle(2, "90", "95", "0")),
        Some(stat_candle(3, "95", "96", "0")),
        None,
        Some(stat_candle(5, "96", "95", "0")),
    ];
    let stats = compare_stats(&pair, &btc);
    assert_eq!(stats.shared, 4, "the slot without a BTC bar is not shared");
    assert_eq!(stats.counter_up, 2);
    assert_eq!(stats.counter_down, 1);
    let ratio = stats.up_volume_ratio.unwrap();
    assert!((ratio - 1.6).abs() < 1e-9, "mean 400 / median 250: {ratio}");
    let down = stats.down_volume_ratio.unwrap();
    assert!((down - 0.4).abs() < 1e-9, "mean 100 / median 250: {down}");
    let relative = stats.relative_pct.unwrap();
    assert!(
        (relative - 65.0).abs() < 1e-9,
        "pair +60% minus BTC -5%: {relative}"
    );
}

#[test]
fn compare_stats_keeps_exact_directions_and_empty_cases() {
    // Exact decimals: 1.10 -> 1.2 is up; BTC 2.00 -> 2 is flat, not down.
    let pair = vec![stat_candle(1, "1.10", "1.2", "50")];
    let btc = vec![Some(stat_candle(1, "2.00", "2", "10"))];
    let stats = compare_stats(&pair, &btc);
    assert_eq!(stats.shared, 1);
    assert_eq!(stats.counter_up, 0);
    assert_eq!(stats.counter_down, 0);
    assert_eq!(stats.up_volume_ratio, None, "no counter-trend bars");
    assert_eq!(stats.down_volume_ratio, None);
    assert!(stats.relative_pct.is_some());

    // A flat pair against a rising BTC is not a counter-trend down bar either.
    let flat_pair = vec![stat_candle(1, "5", "5", "10")];
    let rising_btc = vec![Some(stat_candle(1, "4", "6", "10"))];
    let stats = compare_stats(&flat_pair, &rising_btc);
    assert_eq!(stats.counter_up, 0);
    assert_eq!(stats.counter_down, 0);

    // A falling bar with no turnover cannot yield a multiple.
    let falling_btc = vec![Some(stat_candle(1, "2", "1.9", "10"))];
    let pair = vec![stat_candle(1, "1", "1.1", "")];
    let stats = compare_stats(&pair, &falling_btc);
    assert_eq!(stats.counter_up, 1);
    assert_eq!(stats.up_volume_ratio, None);
    assert_eq!(stats.down_volume_ratio, None);

    let empty = compare_stats(&[], &[]);
    assert_eq!(empty, crate::model::CompareStats::default());
    assert_eq!(empty.shared, 0);
    assert_eq!(empty.up_volume_ratio, None);
    assert_eq!(empty.down_volume_ratio, None);
    assert_eq!(empty.relative_pct, None);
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

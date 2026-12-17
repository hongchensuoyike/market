//! Binance, OKX and Tencent adapters: parsing, units, search classes and the live smoke tests.

use super::support::*;
use crate::model::{ExchangeId, FetchError, Watched};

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

#[test]
fn a_share_row_reads_its_code_above_its_name() {
    crate::i18n::set_locale(0);
    let cn = Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行");
    assert_eq!(cn.key(), "cn_stock/sh600000");
    assert_eq!(cn.title(), "600000");
    assert_eq!(cn.subtitle(), "浦发银行");
    assert_eq!(cn.badge(), "浦发银行");
    assert_eq!(cn.quote, "CNY");

    let us = Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "aapl", "苹果");
    assert_eq!(us.base, "AAPL");
    assert_eq!(us.quote, "USD");

    let pair = Watched::new(ExchangeId::Binance, "BTCUSDT", "BTC", "USDT");
    assert_eq!(pair.title(), "BTC / USDT");
    assert_eq!(pair.subtitle(), ExchangeId::Binance.name());
    assert_eq!(pair.badge(), "BTC");
}

fn tencent_fields(last: &str, prev: &str, pct: &str, high: &str, low: &str, at: &str) -> Vec<String> {
    let mut fields = vec![String::new(); 35];
    fields[3] = last.to_string();
    fields[4] = prev.to_string();
    fields[30] = at.to_string();
    fields[32] = pct.to_string();
    fields[33] = high.to_string();
    fields[34] = low.to_string();
    fields
}

fn tencent_line(code: &str, fields: &[String]) -> String {
    format!("v_{code}=\"{}\";", fields.join("~"))
}

#[test]
fn tencent_quotes_parse_the_batch_and_keep_exact_decimals() {
    let rows = vec![
        Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
        Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行"),
    ];
    let body = [
        tencent_line("usAAPL", &tencent_fields("352.270", "349.240", "0.84", "353.850", "348.140", "2026-12-16 14:20:00")),
        tencent_line("sh600000", &tencent_fields("10.40", "10.32", "0.78", "10.43", "10.24", "20261216161456")),
        tencent_line("OTHER", &tencent_fields("1.0", "1.0", "0.00", "1.0", "1.0", "20261216161456")),
    ]
    .join("\n");
    let now = 1_796_850_000_000;
    let quotes = crate::exchanges::tencent::parse_quotes_for_test(&body, &rows, now);
    assert_eq!(quotes.len(), 2, "an unrequested row is ignored");
    let (key, quote) = &quotes[0];
    assert_eq!(key, "us_stock/usAAPL.OQ");
    assert_eq!(quote.last, "352.270", "the decimal is the exact text");
    assert_eq!(quote.high.as_deref(), Some("353.850"));
    assert_eq!(quote.low.as_deref(), Some("348.140"));
    assert!((quote.change_pct.unwrap() - 0.0084).abs() < 1e-9);
    assert_eq!(quote.at_ms, now, "a US quote uses the fetch time");
    let (key, quote) = &quotes[1];
    assert_eq!(key, "cn_stock/sh600000");
    assert_eq!(quote.last, "10.40");
    assert!((quote.change_pct.unwrap() - 0.0078).abs() < 1e-9);
    let beijing = crate::model::parse_date_ms("2026-12-16").unwrap()
        + (16 * 3600 + 14 * 60 + 56) * 1000
        - 8 * 3600 * 1000;
    assert_eq!(quote.at_ms, beijing, "an A-share timestamp is Beijing time");
}

#[test]
fn tencent_quote_skips_an_instrument_it_does_not_price() {
    let rows = vec![Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行")];
    let suspended = tencent_line("sh600000", &tencent_fields("-", "-", "-", "-", "-", "20261216161456"));
    assert!(crate::exchanges::tencent::parse_quotes_for_test(&suspended, &rows, 0).is_empty());
    let unknown = r#"v_pv_none_match="1";"#;
    assert!(crate::exchanges::tencent::parse_quotes_for_test(unknown, &rows, 0).is_empty());
}

#[test]
fn tencent_candles_count_shares_on_both_markets() {
    // Tencent orders date, open, close, high, low, volume, factor, turnover rate, turnover.
    let cn = r#"{"code":0,"data":{"sh600000":{"day":[["2026-12-10","10.34","10.27","10.35","10.19","561570",{},"0.18","38423.50","0.00","0.00"]]}}}"#;
    let candles = crate::exchanges::tencent::parse_candles(cn, "sh600000", "day", 60).unwrap();
    assert_eq!(candles.len(), 1);
    let candle = &candles[0];
    assert_eq!(candle.open, "10.34");
    assert_eq!(candle.close, "10.27");
    assert_eq!(candle.high, "10.35");
    assert_eq!(candle.low, "10.19");
    assert_eq!(candle.volume, "56157000", "an A-share lot is a hundred shares");
    assert_eq!(
        candle.quote_volume, "384235000",
        "an A-share turnover arrives in 万元 and becomes yuan"
    );
    assert_eq!(
        candle.time_ms,
        crate::model::parse_date_ms("2026-12-10").unwrap()
    );

    let us = r#"{"code":0,"data":{"usAAPL.OQ":{"day":[["2026-12-09","348.840","352.270","354.700","345.330","99816031",{},"0.68","34971249554.37","0.00","0.00"]]}}}"#;
    let candles = crate::exchanges::tencent::parse_candles(us, "usAAPL.OQ", "day", 60).unwrap();
    assert_eq!(candles[0].volume, "99816031", "a US listing counts shares");
    assert_eq!(
        candles[0].quote_volume, "34971249554.37",
        "a US share turnover arrives in dollars"
    );

    let no_amount = r#"{"code":0,"data":{"sh600000":{"day":[["2026-12-10","10.34","10.27","10.35","10.19","561570"]]}}}"#;
    let candle = &crate::exchanges::tencent::parse_candles(no_amount, "sh600000", "day", 60).unwrap()[0];
    assert_eq!(candle.quote_volume, "", "a row without turnover stays empty");
}

#[test]
fn tencent_search_keeps_the_market_it_was_asked_for() {
    let body = r#"v_hint="sh~600000~\u6d66\u53d1\u94f6\u884c~pfyh~GP-A^us~aapl.oq~\u82f9\u679c~pg~GP^us~aapl22.oq~Apple Notes 2022~pg~GP^sh~510300~\u6caa\u6df1300ETF~hs300etf~ETF^jj~000001~\u534e\u590f\u6210\u957f~hxczhh~KJ";"#;
    let us = crate::exchanges::tencent::parse_search(body, ExchangeId::UsStock, 10);
    assert_eq!(us.len(), 1, "a note with digits in its code is not a share");
    assert_eq!(us[0].symbol, "usAAPL.OQ");
    assert_eq!(us[0].base, "AAPL");
    assert_eq!(us[0].quote, "USD");
    assert_eq!(us[0].name, "苹果");

    let cn = crate::exchanges::tencent::parse_search(body, ExchangeId::CnStock, 10);
    assert_eq!(cn.len(), 1, "a fund is not a share");
    assert_eq!(cn[0].symbol, "sh600000");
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
        Watched::listed(ExchangeId::UsStock, "usAAPL.OQ", "AAPL", "苹果"),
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
        element_text(&rt, "row/us_stock/usAAPL.OQ/title").as_deref(),
        Some("AAPL")
    );
    assert_eq!(
        element_text(&rt, "row/us_stock/usAAPL.OQ/subtitle").as_deref(),
        Some("苹果")
    );

    let (x, y) = rt.find("row/us_stock/usAAPL.OQ").expect("row");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();

    let chart = rt.state.chart.as_ref().expect("the row opens the chart");
    assert_eq!(chart.row.symbol, "usAAPL.OQ");
    assert_eq!(chart.row.title(), "AAPL");
}

#[test]
fn an_index_row_leads_with_its_name_and_keeps_its_code_below() {
    let row = Watched::listed(ExchangeId::Index, "sh000300", "000300", "沪深300");
    assert_eq!(row.key(), "index/sh000300");
    assert_eq!(row.title(), "沪深300");
    assert_eq!(row.subtitle(), "000300");
    assert_eq!(row.badge(), "沪深300");
    assert_eq!(row.quote, "PTS", "an index is counted in points, not in a currency");
}

#[test]
fn tencent_search_files_indices_apart_from_shares() {
    let body = r#"v_hint="sh~000300~\u6caa\u6df1300~hs300~ZS^sz~399006~\u521b\u4e1a\u677f\u6307~cyb~ZS^us~ndx~\u7eb3\u65af\u8fbe\u514b100~nsdk100~ZS^sh~600000~\u6d66\u53d1\u94f6\u884c~pfyh~GP-A^sh~510300~\u6caa\u6df1300ETF~hs300etf~ETF^us~aapl.oq~\u82f9\u679c~pg~GP";"#;
    let hits = crate::exchanges::tencent::parse_search(body, ExchangeId::Index, 10);
    assert_eq!(hits.len(), 3, "shares and funds are not indices");
    assert_eq!(hits[0].symbol, "sh000300");
    assert_eq!(hits[0].quote, "PTS");
    assert_eq!(hits[0].name, "沪深300");
    assert!(hits.iter().any(|hit| hit.symbol == "sz399006"));
    assert!(hits.iter().any(|hit| hit.symbol == "usNDX"));

    // The share sources keep their own classes: an index is not a share.
    let cn = crate::exchanges::tencent::parse_search(body, ExchangeId::CnStock, 10);
    assert_eq!(cn.len(), 1);
    assert_eq!(cn[0].base, "600000");
}

#[test]
fn an_index_candle_counts_lots_by_its_own_market() {
    // The CSI 300 counts aggregate lots like an A-share; the Nasdaq 100 counts shares.
    let csi = r#"{"code":0,"data":{"sh000300":{"day":[["2026-12-17","4003.41","3992.54","4015.23","3987.81","141736854",{},"0.43","39209281.89","0.00","0.00"]]}}}"#;
    let candle = &crate::exchanges::tencent::parse_candles(csi, "sh000300", "day", 60).unwrap()[0];
    assert_eq!(candle.close, "3992.54");
    assert_eq!(candle.volume, "14173685400", "an A-share lot is a hundred shares");
    assert_eq!(
        candle.quote_volume, "392092818900",
        "an A-share index turnover arrives in 万元 and becomes yuan"
    );

    let ndx = r#"{"code":0,"data":{"usNDX":{"month":[["2026-12-17","26744.61","27406.29","27411.28","26715.66","1907536604",{},"","52278510701769","",""]]}}}"#;
    let candle = &crate::exchanges::tencent::parse_candles(ndx, "usNDX", "month", 60).unwrap()[0];
    assert_eq!(candle.close, "27406.29");
    assert_eq!(candle.high, "27411.28");
    assert_eq!(candle.volume, "1907536604", "a US listing counts shares");
    assert_eq!(
        candle.quote_volume, "",
        "Tencent's US-index amount is volume × index level, not turnover"
    );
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
            assert!(!candle.volume.is_empty());
            assert!(!candle.quote_volume.is_empty(), "{exchange:?} turnover");
        }

        let years = registry
            .candles(exchange, symbol, crate::model::Interval::Year, 60)
            .unwrap();
        assert!(years.len() >= 3, "{exchange:?} years: {}", years.len());
        assert!(
            crate::model::format_date(years[0].time_ms).ends_with("-01-01"),
            "{exchange:?} year starts on January 1st"
        );
        assert!(years.iter().all(|candle| !candle.quote_volume.is_empty()));
    }

    // Indices: the A-share ones and the US ones are one source with one shape.
    let index = registry.search("沪深300");
    assert!(!index.hits.is_empty(), "index search: {:?}", index.errors);
    let csi = index
        .hits
        .iter()
        .find(|hit| hit.symbol == "sh000300")
        .expect("CSI 300");
    let feed = registry.feed(&[csi.watched()]);
    assert_eq!(feed.quotes.len(), 1, "index feed errors: {:?}", feed.errors);
    assert!(feed.quotes[0].1.change_pct.is_some());
    let csi_day = registry
        .candles(ExchangeId::Index, "sh000300", crate::model::Interval::Day, 60)
        .unwrap();
    assert!(!csi_day.is_empty(), "CSI 300 daily");
    assert!(csi_day.iter().all(|candle| !candle.quote_volume.is_empty()));

    let ndx = registry
        .candles(ExchangeId::Index, "usNDX", crate::model::Interval::Day, 60)
        .unwrap();
    assert!(!ndx.is_empty(), "nasdaq daily");
    assert!(
        ndx.iter().all(|candle| candle.quote_volume.is_empty()),
        "US index amount is not turnover"
    );
    let years = registry
        .candles(ExchangeId::Index, "usNDX", crate::model::Interval::Year, 60)
        .unwrap();
    assert!(years.len() >= 3, "nasdaq years: {}", years.len());
    assert!(crate::model::format_date(years[0].time_ms).ends_with("-01-01"));
}

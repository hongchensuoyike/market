//! Binance, OKX and Eastmoney adapters: parsing, units, search classes and the live smoke tests.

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
fn okx_bulk_tickers_are_filtered_to_the_watched_rows() {
    let json = r#"{"code":"0","data":[
      {"instId":"BTC-USDT","last":"43443.2","open24h":"45437.3","high24h":"45790.1","low24h":"42511.6","ts":"1797447863363"},
      {"instId":"ETH-USDT","last":"1321.96","open24h":"1405.0","high24h":"1420.0","low24h":"1300.0","ts":"1797447862000"},
      {"instId":"OTHER-USDT","last":"1.0","open24h":"1.0","high24h":"1.1","low24h":"0.9","ts":"1797447862000"}
    ]}"#;
    let rows = vec![
        Watched::new(ExchangeId::Okx, "BTC-USDT", "BTC", "USDT"),
        Watched::new(ExchangeId::Okx, "ETH-USDT", "ETH", "USDT"),
    ];
    let quotes = crate::exchanges::okx::parse_tickers(json, &rows, 0);
    assert_eq!(quotes.len(), 2, "only watched symbols are returned");
    let (key, quote) = &quotes[0];
    assert_eq!(key, "okx/BTC-USDT");
    assert_eq!(quote.last, "43443.2");
    assert_eq!(quote.high.as_deref(), Some("45790.1"));
    assert_eq!(quote.low.as_deref(), Some("42511.6"));
    assert!((quote.change_pct.unwrap() - ((43443.2 - 45437.3) / 45437.3 * 100.0)).abs() < 1e-9);
    assert_eq!(quote.at_ms, 1_797_447_863_363);
    assert_eq!(quotes[1].0, "okx/ETH-USDT");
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
fn eastmoney_quotes_parse_the_batch_and_keep_exact_decimals() {
    let rows = vec![
        Watched::listed(ExchangeId::UsStock, "105.AAPL", "AAPL", "苹果"),
        Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行"),
    ];
    let json = r#"{"rc":0,"data":{"total":3,"diff":[
        {"f2":352.270,"f3":0.84,"f12":"AAPL","f13":105,"f15":353.850,"f16":348.140,"f18":349.240,"f124":1796850000},
        {"f2":10.27,"f3":-0.48,"f12":"600000","f13":1,"f15":10.35,"f16":10.19,"f18":10.32,"f124":1796850012},
        {"f2":1.0,"f3":0.0,"f12":"OTHER","f13":1,"f124":1796850012}
    ]}}"#;
    let quotes = crate::exchanges::eastmoney::parse_quotes(json, &rows);
    assert_eq!(quotes.len(), 2, "an unrequested row is ignored");
    let (key, quote) = &quotes[0];
    assert_eq!(key, "us_stock/105.AAPL");
    assert_eq!(quote.last, "352.270", "the JSON decimal is the exact text");
    assert_eq!(quote.high.as_deref(), Some("353.850"));
    assert_eq!(quote.low.as_deref(), Some("348.140"));
    assert!((quote.change_pct.unwrap() - 0.0084).abs() < 1e-9);
    assert_eq!(quote.at_ms, 1_796_850_000_000);
    let (key, quote) = &quotes[1];
    assert_eq!(key, "cn_stock/1.600000");
    assert_eq!(quote.last, "10.27");
    assert_eq!(quote.change_pct, Some(-0.0048));
}

#[test]
fn eastmoney_quote_skips_an_instrument_it_does_not_price() {
    let rows = vec![Watched::listed(ExchangeId::CnStock, "1.600000", "600000", "浦发银行")];
    let suspended = r#"{"rc":0,"data":{"diff":[
        {"f2":"-","f3":"-","f12":"600000","f13":1,"f15":"-","f16":"-","f18":"-","f124":0}
    ]}}"#;
    assert!(crate::exchanges::eastmoney::parse_quotes(suspended, &rows).is_empty());
    let unknown = r#"{"rc":0,"data":null}"#;
    assert!(crate::exchanges::eastmoney::parse_quotes(unknown, &rows).is_empty());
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

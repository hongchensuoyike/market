//! Runtime and assertion helpers shared by the test modules.

use crate::model::{ExchangeId, Watched, format_price};

/// Press one element by key, then land the frame that follows the change.
pub(super) fn press(rt: &mut rune::Runtime<crate::app::State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is not laid out"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
}

/// A desktop runtime whose window the app framed itself: headless runs draw no native
/// controls, so the test supplies the band the Windows host would report.
pub(super) fn desktop_window(viewport: (f32, f32)) -> rune::Runtime<crate::app::State> {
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
pub(super) fn element_label(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.label)
}

/// One element's accessibility role, looked up by key.
pub(super) fn element_role(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .map(|e| e.role.to_string())
}

pub(super) fn chart_fixture(candles: usize) -> Vec<crate::model::Candle> {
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

/// The avatar slot a list row draws: the bundled coin art once decoded, or the ticker's
/// initial in the same 34-point circle.
pub(super) fn assert_avatar(rt: &rune::Runtime<crate::app::State>, key: &str) {
    let (rect, opacity) = rt.presented(key).unwrap_or_else(|| panic!("no avatar {key}"));
    assert_eq!(opacity, 1.0, "{key} is drawn at full opacity");
    assert!(
        (rect[2] - crate::coins::ICON_SIZE).abs() < 0.6 && (rect[3] - crate::coins::ICON_SIZE).abs() < 0.6,
        "{key} is a square icon slot: {rect:?}"
    );
}

/// Move the pointer over the plot and let the move and its commit land.
pub(super) fn hover_plot(rt: &mut rune::Runtime<crate::app::State>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt.settle_all();
}

/// One element's shown text, looked up by key.
pub(super) fn element_text(rt: &rune::Runtime<crate::app::State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
}

/// The header's five figures are the candle at `index`, taken from the exchange's raw strings.
pub(super) fn assert_header_reads(rt: &rune::Runtime<crate::app::State>, index: usize) {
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

pub(super) fn saved_token(rev: &str) -> crate::sync::R2Config {
    crate::sync::R2Config {
        account: "0123456789abcdef0123456789abcdef".into(),
        access_key: "AKIAIOSFODNN7EXAMPLE".into(),
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
        rev: rev.into(),
        dirty: false,
    }
}

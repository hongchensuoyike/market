//! Cloudflare R2 sync: the form, the saved card, revisions and the round trip.

use super::support::*;
use crate::model::{ExchangeId, Watched};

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
        Watched::listed(ExchangeId::CnStock, "sh600000", "600000", "浦发银行"),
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

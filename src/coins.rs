//! Bundled coin logos and their decode cache.
//!
//! A logo is keyed by the ticker the exchange lists (`BTC`, `1000PEPE`, `SOL`). The bytes come
//! from `assets/coin-icons/` through a table `build.rs` generates, so they are part of the
//! binary on every target. Decoding happens on Rune's image worker: the view only asks for an
//! already decoded image and draws a monogram until one exists.

use std::collections::HashMap;

use rune::{Image, ImageCache, Waker};

include!(concat!(env!("OUT_DIR"), "/coin_assets.rs"));

/// The square every list row draws; rasters decode at this size times the display scale.
pub const ICON_SIZE: f32 = 34.0;

/// Distinct tickers kept decoded. The lists show far fewer; scrolling past this reloads.
const KEPT_ICONS: usize = 512;

/// The bundled art for a ticker and whether it is an SVG: exact match first, then the
/// multiplier prefix dropped (`1000PEPE` -> `pepe`, `1MBABYDOGE` -> `babydoge`).
pub fn asset(base: &str) -> Option<(&'static [u8], bool)> {
    let lower = base.trim().to_ascii_lowercase();
    lookup(&lower).or_else(|| strip_multiplier(&lower).and_then(lookup))
}

fn lookup(ticker: &str) -> Option<(&'static [u8], bool)> {
    COIN_ASSETS
        .binary_search_by(|(name, _, _)| name.cmp(&ticker))
        .ok()
        .map(|index| (COIN_ASSETS[index].1, COIN_ASSETS[index].2))
}

/// `1000SHIB` and `1MBABYDOGE` name a unit, not a coin; their art is filed under the coin.
fn strip_multiplier(lower: &str) -> Option<&str> {
    let rest = lower.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() == lower.len() || rest.is_empty() {
        return None;
    }
    match rest.strip_prefix('m') {
        Some(coin) if lower.starts_with("1m") && !coin.is_empty() => Some(coin),
        _ => Some(rest),
    }
}

/// The letter a ticker without art shows, ignoring a multiplier prefix (`1000PEPE` -> `P`).
pub fn monogram(base: &str) -> String {
    let lower = base.trim().to_ascii_lowercase();
    let symbol = strip_multiplier(&lower).unwrap_or(&lower);
    symbol
        .chars()
        .next()
        .map(|first| first.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string())
}

/// Ticker -> decoded image, created once in `AppSpec::setup` with its waker.
#[derive(Default)]
pub struct CoinIcons {
    cache: Option<ImageCache>,
    decoded: HashMap<String, Option<Image>>,
}

impl CoinIcons {
    pub fn set_waker(&mut self, waker: Waker) {
        self.cache = Some(ImageCache::new(waker));
    }

    /// Ask the image worker for every ticker not seen yet. Called from `poll`, so it must stay
    /// a set lookup on the common path.
    pub fn ensure<'a>(&mut self, bases: impl IntoIterator<Item = &'a str>, scale: f32) {
        let Some(cache) = &self.cache else {
            return;
        };
        for base in bases {
            if self.decoded.contains_key(base) {
                continue;
            }
            if self.decoded.len() >= KEPT_ICONS {
                self.decoded.clear();
            }
            let image = asset(base).map(|(bytes, svg)| {
                if svg {
                    cache.svg(bytes, ICON_SIZE, scale)
                } else {
                    cache.load_scaled(bytes, ICON_SIZE, scale)
                }
            });
            self.decoded.insert(base.to_owned(), image);
        }
    }

    /// Block until every requested logo is decoded. Only headless scenes call this, so a
    /// snapshot shows the same pixels on every machine instead of racing the image worker.
    pub fn settle(&mut self) {
        for image in self.decoded.values().flatten() {
            if !image.is_ready() {
                let _ = image.wait();
            }
        }
    }

    /// The decoded art for a ticker: `None` while this build has none, while the worker is
    /// still decoding, or when the file failed to decode.
    pub fn ready(&self, base: &str) -> Option<&Image> {
        let image = self.decoded.get(base)?.as_ref()?;
        (image.is_ready() && image.error().is_none()).then_some(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_tickers_resolve_case_insensitively() {
        assert!(asset("BTC").is_some());
        assert!(asset("btc").is_some());
        assert_eq!(asset("BTC"), asset("btc"));
        assert_eq!(asset("BTC").map(|(_, svg)| svg), Some(true));
        assert!(asset("NOT-A-COIN").is_none());
    }

    #[test]
    fn index_names_resolve() {
        for name in ["上证指数", "深证成指", "纳斯达克", "道琼斯"] {
            assert!(asset(name).is_some(), "{name}");
        }
    }

    #[test]
    fn multiplier_tickers_fall_back_to_the_coin() {
        assert_eq!(asset("1000PEPE"), asset("PEPE"));
        assert_eq!(asset("1MBABYDOGE"), asset("BABYDOGE"));
        assert_eq!(monogram("1000PEPE"), "P");
        assert_eq!(monogram("btc"), "B");
        assert_eq!(monogram(""), "?");
    }
}
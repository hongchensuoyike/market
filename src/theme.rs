//! Colours and the stock kit built from them.

use rune::Color;
use rune::color::hex;
use rune_kit::{Kit, PaletteSeed};

#[derive(Clone, Copy)]
pub struct AppTheme {
    pub dark: bool,
    pub bg: Color,
    pub sunken: Color,
    pub surface: Color,
    pub surface_2: Color,
    pub line: Color,
    pub line_strong: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub brand: Color,
    pub brand_soft: Color,
    pub on_brand: Color,
    pub ok: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub shadow: Color,
}

fn c(spec: &str) -> Color {
    hex(spec).expect("theme colour literal")
}

pub fn theme(dark: bool) -> AppTheme {
    if dark {
        let brand = c("#4C8DFF");
        AppTheme {
            dark,
            bg: c("#0A0B0F"),
            sunken: c("#06070A"),
            surface: c("#14161D"),
            surface_2: c("#1C1F28"),
            line: Color::WHITE.alpha(0.07),
            line_strong: Color::WHITE.alpha(0.13),
            text: c("#F4F6FA"),
            muted: c("#9AA1B0"),
            faint: c("#687080"),
            brand,
            brand_soft: brand.alpha(0.16),
            on_brand: c("#FFFFFF"),
            ok: c("#29C281"),
            danger: c("#FF5A64"),
            danger_soft: c("#FF5A64").alpha(0.14),
            shadow: Color::BLACK.alpha(0.45),
        }
    } else {
        let brand = c("#1F6FEB");
        AppTheme {
            dark,
            bg: c("#F4F6FA"),
            sunken: c("#E9EDF4"),
            surface: c("#FFFFFF"),
            surface_2: c("#F2F5FA"),
            line: Color::BLACK.alpha(0.07),
            line_strong: Color::BLACK.alpha(0.12),
            text: c("#12151C"),
            muted: c("#596273"),
            faint: c("#727B8C"),
            brand,
            brand_soft: brand.alpha(0.10),
            on_brand: c("#FFFFFF"),
            ok: c("#0B7A50"),
            danger: c("#CF3B48"),
            danger_soft: c("#CF3B48").alpha(0.09),
            shadow: Color::BLACK.alpha(0.10),
        }
    }
}

pub fn kit(dark: bool) -> Kit {
    let t = theme(dark);
    let mut kit = Kit::from_palette(PaletteSeed {
        bg: t.bg,
        fg: t.text,
        accent: t.brand,
    });
    kit.dark = dark;
    kit.c.page = t.bg;
    kit.c.bg_base = t.surface;
    kit.c.bg_deep = t.sunken;
    kit.c.layer_01 = t.surface;
    kit.c.layer_02 = t.surface_2;
    kit.c.layer_03 = t.line;
    kit.c.text_base = t.text;
    kit.c.text_muted = t.muted;
    kit.c.text_faint = t.faint;
    kit.c.icon_base = t.text;
    kit.c.icon_muted = t.muted;
    kit.c.border_muted = t.line;
    kit.c.border_base = t.line_strong;
    kit.c.bg_accent = t.brand;
    kit.c.text_accent = t.brand;
    kit.c.icon_accent = t.brand;
    kit.c.knob_on = t.on_brand;
    kit.c.border_focus = t.brand;
    // Overlays: the app's scrim and the panel's 18 pt corners and 12 pt padding, so the kit's
    // dialogs keep this app's spacing unit and the same darkening as before they were kit ones.
    kit.c.scrim = Color::BLACK.alpha(0.42);
    kit.metrics.dialog = Some(rune_kit::DialogMetrics {
        radius: 18.0,
        padding: metrics::PAD,
        title: None,
        fill: None,
        border_width: 0.0,
        border_color: None,
        close_button_size: None,
    });
    kit
}

/// Up and down colours for the current convention.
pub fn change_colors(t: &AppTheme, red_up: bool) -> (Color, Color) {
    if red_up {
        (t.danger, t.ok)
    } else {
        (t.ok, t.danger)
    }
}

pub fn lighten(c: Color, dark: bool) -> Color {
    let [l, a, b, alpha] = c.to_oklab();
    let step = if dark { 0.06 } else { -0.05 };
    Color::from_oklab([(l + step).clamp(0.0, 1.0), a, b, alpha])
}

pub mod metrics {
    /// The page's one spacing unit: the inset every page keeps on all four sides, the gap
    /// between its blocks and the padding inside a card.
    pub const PAD: f32 = 12.0;
    pub const CARD_RADIUS: f32 = 16.0;
    pub const TITLEBAR_H: f32 = 32.0;
    pub const MENU_ICON: f32 = 26.0;
    pub const PHONE_W: f32 = 390.0;
    pub const PHONE_H: f32 = 844.0;
    /// The desktop window keeps the phone's 390 pt width; only its height is user-resizable.
    /// This is the floor, the titlebar band included, so the tabs, a scrollable body and a
    /// row all still fit.
    pub const WINDOW_H_MIN: f32 = 480.0;
    /// winit takes one (width, height) maximum pair, so the height limit is a finite number
    /// past any display: it reads as "no height limit".
    pub const WINDOW_H_MAX: f32 = 10_000.0;
    /// A screen at least this wide is a tablet rather than a phone: it keeps the phone's
    /// column instead of stretching it across the display.
    pub const TABLET_MIN_W: f32 = 600.0;
}
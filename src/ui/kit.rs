//! Small shared pieces: type scale, cards, scroll body, buttons and the empty state.

use rune::tok::motion;
use rune::{Align, El, TextCase, TextStyle, col, el, row, text};

use crate::app::State;
use crate::model::{Quote, format_pct, format_price};
use crate::theme::{AppTheme, change_colors, lighten, metrics};
use crate::ui::icons;

pub const HEADING: TextStyle = TextStyle::new(16.0, 600.0);
pub const BODY: TextStyle = TextStyle::new(14.0, 450.0);
pub const LABEL: TextStyle = TextStyle::new(13.0, 550.0);
pub const CAPTION: TextStyle = TextStyle::new(12.0, 450.0);
pub const MICRO: TextStyle = TextStyle::new(10.5, 600.0);
pub const PRICE: TextStyle = TextStyle::new(16.0, 600.0).mono();

pub fn section(t: &AppTheme, label: impl Into<String>) -> El {
    text(label.into())
        .font(MICRO)
        .color(t.faint)
        .w_full()
        .px(4.0)
        .text_case(TextCase::Uppercase)
}

/// The app's card: one spacing unit of padding, one unit between its blocks, a 1 pt border.
/// The kit's `Card` is not this: it paints a 2 pt accent rule down the left edge and pads
/// 10/8/12, so it stays for titled surfaces, not for these cards.
pub fn card(t: &AppTheme) -> El {
    col()
        .w_full()
        .gap(metrics::PAD)
        .padding(metrics::PAD)
        .radius(metrics::CARD_RADIUS)
        .fill(t.surface)
        .border(1.0, t.line)
}

/// A separator in the app's hairline colour. The kit divider says it is one to assistive
/// technology; the fill is the card's own line colour rather than the stronger border token.
pub fn divider(t: &AppTheme) -> El {
    rune_kit::Divider::horizontal()
        .build(&crate::theme::kit(t.dark))
        .fill(t.line)
}

/// A scrollable body. The padding lives on the content column because a scroll viewport's own
/// padding is not part of the measured range.
///
/// Every page keeps `metrics::PAD` on all four sides, plus the phone-top setting above a
/// phone. A phone draws edge to edge under the status bar: the content starts at that setting
/// (an absolute distance from the window top, not the platform safe area) and the viewport
/// fades what scrolls through that band, so the list slides under the clock instead of being
/// clipped below a dead strip. Desktop windows own their titlebar band and keep the plain
/// padding.
pub fn body(s: &State, children: impl IntoIterator<Item = El>) -> El {
    let inset = if s.mobile { s.phone_top_inset() } else { 0.0 };
    scroll_body(inset, metrics::PAD + inset, children)
}

/// A body under a page's own fixed header: the header already holds the phone-top band, so
/// the content starts right under it and no fade is needed.
pub fn body_fixed(children: impl IntoIterator<Item = El>) -> El {
    scroll_body(0.0, 0.0, children)
}

fn scroll_body(inset: f32, top: f32, children: impl IntoIterator<Item = El>) -> El {
    let viewport = col()
        .key("body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(Default::default())
        .child(
            col()
                .key("body/content")
                .w_full()
                .gap(metrics::PAD)
                .px(metrics::PAD)
                .pt(top)
                .pb(metrics::PAD + 8.0)
                .children(children),
        );
    if inset > 0.0 {
        viewport.scroll_edge_fade(inset.max(20.0))
    } else {
        viewport
    }
}

pub fn primary<F>(t: &AppTheme, label: impl Into<String>, key: &str, on: F) -> El
where
    F: Fn(&mut crate::app::State, &mut rune::Tx) + 'static,
{
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(48.0)
        .radius(14.0)
        .center()
        .fill(t.brand)
        .hover(lighten(t.brand, t.dark))
        .press(lighten(lighten(t.brand, t.dark), t.dark))
        .motion(motion::SNAPPY)
        .on_press(on)
        .child(
            text(label)
                .font(TextStyle::new(15.0, 600.0))
                .color(t.on_brand),
        )
}

pub fn secondary<F>(t: &AppTheme, label: impl Into<String>, key: &str, on: F) -> El
where
    F: Fn(&mut crate::app::State, &mut rune::Tx) + 'static,
{
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label.clone())
        .focusable(true)
        .w_full()
        .h(46.0)
        .radius(14.0)
        .center()
        .fill(t.surface)
        .border(1.0, t.line_strong)
        .hover(t.surface_2)
        .press(t.line)
        .motion(motion::SNAPPY)
        .on_press(on)
        .child(text(label).font(LABEL).color(t.text))
}

/// The trailing control both list pages use: a star until the pair is watched, then the same
/// star filled and disabled. Tapping the row itself never adds anything.
pub fn add_button<F>(t: &AppTheme, key: impl Into<String>, added: bool, on: F) -> El
where
    F: Fn(&mut crate::app::State) + 'static,
{
    let key: String = key.into();
    let button = row()
        .key(key)
        .role("button")
        .size(30.0, 30.0)
        .radius(10.0)
        .center();
    if added {
        button
            .label(crate::t!("search.added"))
            .focusable(false)
            .fill(t.surface_2)
            .border(1.0, t.line)
            .child(icons::watch_filled(15.0, t.faint))
    } else {
        button
            .label(crate::t!("search.add"))
            .focusable(true)
            .fill(t.brand_soft)
            .border(1.0, t.brand.alpha(0.35))
            .hover(t.brand.alpha(0.24))
            .press(t.brand.alpha(0.30))
            .motion(motion::SNAPPY)
            .on_press(on)
            .child(icons::watch(15.0, t.brand))
    }
}

/// The price and 24h change a row shows on the right. No quote yet is two dashes, not a
/// zero.
pub fn quote_cell(t: &AppTheme, quote: Option<&Quote>, red_up: bool) -> El {
    let Some(quote) = quote else {
        return col()
            .items_end()
            .gap(3.0)
            .child(text("—").font(PRICE).color(t.faint))
            .child(text("—").font(CAPTION).color(t.faint));
    };
    let (up_color, down_color) = change_colors(t, red_up);
    let (color, label) = match quote.change_pct {
        Some(change) if change > 0.0 => (up_color, format_pct(change)),
        Some(change) if change < 0.0 => (down_color, format_pct(change)),
        Some(change) => (t.muted, format_pct(change)),
        None => (t.faint, "—".to_string()),
    };
    col()
        .items_end()
        .gap(3.0)
        .child(
            text(format_price(&quote.last))
                .font(PRICE)
                .color(t.text),
        )
        .child(text(label).font(CAPTION).color(color))
}

pub fn soft_icon<M>(
    t: &AppTheme,
    key: &str,
    label: impl Into<String>,
    icon: El,
    filled: bool,
    on: impl rune::IntoPressHandler<M>,
) -> El {
    let label = label.into();
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(34.0, 34.0)
        .radius(17.0)
        .center()
        .fill(if filled { t.brand_soft } else { t.surface_2 })
        .border(1.0, if filled { t.brand.alpha(0.35) } else { t.line })
        .hover(lighten(t.surface_2, t.dark))
        .press(t.line_strong)
        .motion(motion::SNAPPY)
        .on_press(on)
        .child(icon)
}

/// A round logo from the bundled icon set, looked up by the row's badge: a ticker for a pair,
/// its name for a share. Until the image worker finishes, or for an instrument this build has
/// no art for, it is the badge's first character in the same circle, so the row keeps its size
/// and alignment either way.
pub fn coin_avatar(s: &crate::app::State, t: &AppTheme, key: impl Into<String>, badge: &str) -> El {
    let size = crate::coins::ICON_SIZE;
    let key: String = key.into();
    let avatar = el()
        .key(key)
        .size(size, size)
        .radius(size / 2.0)
        .clip_rounded(size / 2.0)
        .a11y_hidden()
        .role("presentation");
    match s.coin_icons.ready(badge) {
        Some(image) => avatar.pixels(image.pixels()),
        None => avatar
            .fill(t.surface_2)
            .border(1.0, t.line)
            .center()
            .child(
                text(crate::coins::monogram(badge))
                    .font(TextStyle::new(14.0, 600.0))
                    .color(t.faint),
            ),
    }
}

pub fn empty(t: &AppTheme, glyph: El, title: impl Into<String>, action: Option<El>) -> El {
    let mut content = col()
        .w_full()
        .gap(12.0)
        .padding(24.0)
        .items_center()
        .child(
            el().size(56.0, 56.0)
                .radius(28.0)
                .center()
                .fill(t.surface_2)
                .child(glyph),
        )
        .child(
            text(title.into())
                .font(HEADING)
                .color(t.text)
                .align(Align::Center),
        );
    if let Some(action) = action {
        content = content.child(action);
    }
    content
}


//! Small shared pieces: type scale, cards, scroll body, buttons and the empty state.

use rune::tok::motion;
use rune::{Align, El, TextCase, TextStyle, col, el, row, text};

use crate::theme::{AppTheme, lighten, metrics};

pub const TITLE: TextStyle = TextStyle::new(21.0, 650.0);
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

pub fn card(t: &AppTheme) -> El {
    col()
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .radius(metrics::CARD_RADIUS)
        .fill(t.surface)
        .border(1.0, t.line)
}

pub fn divider(t: &AppTheme) -> El {
    el().w_full().h(1.0).fill(t.line)
}

/// A scrollable body. The padding lives on the content column because a scroll viewport's own
/// padding is not part of the measured range.
pub fn body(children: impl IntoIterator<Item = El>) -> El {
    col()
        .key("body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(Default::default())
        .child(
            col()
                .key("body/content")
                .w_full()
                .gap(14.0)
                .padding(metrics::PAD)
                .pb(metrics::PAD + 8.0)
                .children(children),
        )
}

pub fn primary<F>(t: &AppTheme, label: impl Into<String>, key: &str, on: F) -> El
where
    F: Fn(&mut crate::app::State) + 'static,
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
    F: Fn(&mut crate::app::State) + 'static,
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

pub fn soft_icon<F>(
    t: &AppTheme,
    key: &str,
    label: impl Into<String>,
    icon: El,
    filled: bool,
    on: F,
) -> El
where
    F: Fn(&mut crate::app::State) + 'static,
{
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


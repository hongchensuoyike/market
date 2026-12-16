//! Hand-drawn line icons on one 24-unit grid.

use rune::{Color, El, Icon};

macro_rules! mark {
    ($name:literal, $body:literal) => {
        Icon::svg(
            $name,
            concat!(
                r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        )
    };
}

fn glyph(mark: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(mark, size)
        .color(color)
        .a11y_hidden()
        .role("presentation")
}

pub const SEARCH: Icon = mark!(
    "search",
    r#"<circle cx="10.7" cy="10.7" r="6.4"/><path d="M15.4 15.4 20 20"/>"#
);
pub fn search(size: f32, color: Color) -> El {
    glyph(&SEARCH, size, color)
}

const SETTINGS: Icon = mark!(
    "settings",
    r#"<path d="M21.06 10.4 21.06 13.6 18.63 13.9 18.03 15.35 19.54 17.28 17.28 19.54 15.35 18.03 13.9 18.63 13.6 21.06 10.4 21.06 10.1 18.63 8.65 18.03 6.72 19.54 4.46 17.28 5.97 15.35 5.37 13.9 2.94 13.6 2.94 10.4 5.37 10.1 5.97 8.65 4.46 6.72 6.72 4.46 8.65 5.97 10.1 5.37 10.4 2.94 13.6 2.94 13.9 5.37 15.35 5.97 17.28 4.46 19.54 6.72 18.03 8.65 18.63 10.1Z"/><circle cx="12" cy="12" r="2.9"/>"#
);
pub fn settings(size: f32, color: Color) -> El {
    glyph(&SETTINGS, size, color)
}

const WATCH: Icon = mark!(
    "watch",
    r#"<path d="M12 3.6l2.55 5.17 5.7.83-4.12 4.02.97 5.68L12 16.62l-5.1 2.68.97-5.68-4.12-4.02 5.7-.83z"/>"#
);
pub fn watch(size: f32, color: Color) -> El {
    glyph(&WATCH, size, color)
}

/// The same star, filled: a pair already on the watchlist.
const WATCH_FILLED: Icon = Icon::svg(
    "watch-filled",
    r#"<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M12 3.6l2.55 5.17 5.7.83-4.12 4.02.97 5.68L12 16.62l-5.1 2.68.97-5.68-4.12-4.02 5.7-.83z"/></svg>"#,
);
pub fn watch_filled(size: f32, color: Color) -> El {
    glyph(&WATCH_FILLED, size, color)
}

pub const TRASH_ICON: Icon = mark!(
    "trash",
    r#"<path d="M4.2 6.4h15.6M9.6 6.4V4.9a1.5 1.5 0 0 1 1.5-1.5h1.8a1.5 1.5 0 0 1 1.5 1.5v1.5"/><path d="M6.3 6.4l.85 12.1a2 2 0 0 0 2 1.9h5.7a2 2 0 0 0 2-1.9l.85-12.1"/>"#
);
/// A row's own delete control in the batch-delete mode.
pub fn trash(size: f32, color: Color) -> El {
    glyph(&TRASH_ICON, size, color)
}

const COMPARE: Icon = mark!(
    "compare",
    r#"<path d="M7.5 4.2v3.8M7.5 15.2v4.6M16.5 3.4v2.8M16.5 16.4v4.4"/><rect x="5.2" y="8" width="4.6" height="7.2" rx="1"/><rect x="14.2" y="6.2" width="4.6" height="10.2" rx="1"/>"#
);
/// Two candlesticks side by side: the compare switch on a pair's chart.
pub fn compare(size: f32, color: Color) -> El {
    glyph(&COMPARE, size, color)
}

const CLOSE: Icon = mark!(
    "close",
    r#"<path d="M6.2 6.2 17.8 17.8M17.8 6.2 6.2 17.8" stroke-width="2"/>"#
);
pub fn close(size: f32, color: Color) -> El {
    glyph(&CLOSE, size, color)
}

const GRIP: Icon = mark!(
    "grip",
    r#"<g fill="currentColor" stroke="none"><circle cx="8.8" cy="6.9" r="1.5"/><circle cx="15.2" cy="6.9" r="1.5"/><circle cx="8.8" cy="12" r="1.5"/><circle cx="15.2" cy="12" r="1.5"/><circle cx="8.8" cy="17.1" r="1.5"/><circle cx="15.2" cy="17.1" r="1.5"/></g>"#
);
/// The drag handle a lifted list row shows.
pub fn grip(size: f32, color: Color) -> El {
    glyph(&GRIP, size, color)
}

const MOVE_TOP: Icon = mark!(
    "move-top",
    r#"<path d="M6.2 5.2h11.6"/><path d="M12 19V8.2"/><path d="M7.4 12.6 12 8 16.6 12.6"/>"#
);
/// Move-to-top: an up arrow meeting the top edge of a list.
pub fn move_top(size: f32, color: Color) -> El {
    glyph(&MOVE_TOP, size, color)
}

const MOVE_BOTTOM: Icon = mark!(
    "move-bottom",
    r#"<path d="M6.2 18.8h11.6"/><path d="M12 5v10.8"/><path d="M7.4 11.4 12 16l4.6-4.6"/>"#
);
/// Move-to-bottom: a down arrow meeting the bottom edge of a list.
pub fn move_bottom(size: f32, color: Color) -> El {
    glyph(&MOVE_BOTTOM, size, color)
}

const MINIMIZE: Icon = mark!("minimize", r#"<path d="M5.4 12h13.2" stroke-width="2"/>"#);
pub fn minimize(size: f32, color: Color) -> El {
    glyph(&MINIMIZE, size, color)
}

const MAXIMIZE: Icon = mark!(
    "maximize",
    r#"<rect x="5.4" y="5.4" width="13.2" height="13.2" rx="1.6" stroke-width="1.8"/>"#
);
pub fn maximize(size: f32, color: Color) -> El {
    glyph(&MAXIMIZE, size, color)
}

/// The restore glyph: the maximized window's two panes.
const RESTORE: Icon = mark!(
    "restore",
    r#"<rect x="4.6" y="7.4" width="10.4" height="10.4" rx="1.4" stroke-width="1.8"/><path d="M8.2 7.1V6.2a1.6 1.6 0 0 1 1.6-1.6h8a1.6 1.6 0 0 1 1.6 1.6v8a1.6 1.6 0 0 1-1.6 1.6h-.9" stroke-width="1.8"/>"#
);
pub fn restore(size: f32, color: Color) -> El {
    glyph(&RESTORE, size, color)
}
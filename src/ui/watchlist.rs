//! The watchlist tab: one row per exchange/pair, and a footer only when a refresh failed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Drag, DragAutoScroll, DragHandler, El, GrowthSpec, Key, KeyEvent, KeyHandler, Phase,
    ScrollPos, StateAccess, Tx, col, el, row, text,
};

use crate::app::{ListMode, Screen, State};
use crate::model::Watched;
use crate::theme::{AppTheme, metrics};
use crate::ui::{self, icons};

/// The drag mode scrolls the list while a lifted row is held near the viewport's edge. These
/// are the framework's own sortable reorder defaults: a 48 pt band, a slow quadratic ramp
/// from 60 to 600 pt/s, and the band capped at 40% of the viewport so the centre never moves.
const DRAG_EDGE_ZONE: f32 = 48.0;
const DRAG_MIN_SPEED: f32 = 60.0;
const DRAG_MAX_SPEED: f32 = 600.0;

/// The list viewport's current vertical offset, kept for the life of the runtime: the drag
/// handlers read it across view rebuilds, so it cannot be a plain value built with the view.
#[derive(Default)]
struct ScrollTrack(Cell<f32>);

fn scroll_offset() -> Rc<RefCell<ScrollTrack>> {
    rune::runtime_slot(ScrollTrack::default, None)
}

pub fn watchlist(s: &State, t: &AppTheme) -> El {
    let body = if s.watched.is_empty() {
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .child(ui::empty(
                t,
                icons::watch(26.0, t.faint),
                crate::t!("watchlist.empty"),
                Some(
                    ui::primary(
                        t,
                        crate::t!("nav.search"),
                        "watchlist/empty-search",
                        |s: &mut State, tx: &mut Tx| s.set_screen(Screen::Search, tx),
                    )
                    .w(220.0),
                ),
            ))
    } else {
        // The control bar is the page's fixed header, so the list starts right under it.
        // The list tracks its scroll offset and scrolls itself while the drag mode holds a row
        // at an edge, so a long watchlist can be sorted past the visible rows.
        let scroll_y = scroll_offset();
        let track = Rc::clone(&scroll_y);
        let mut body = ui::body_fixed(vec![list(s, t, &scroll_y)])
            .on_scroll_offset(move |at: ScrollPos| track.borrow().0.set(at.offset[1]));
        // Only the drag mode holds a row at an edge on purpose; a plain list's drag is just a
        // press that went nowhere (and must never double as a pan or a delete).
        if s.mode == ListMode::Reorder {
            body = body.scroll_drag_auto_scroll(
                DragAutoScroll::new(DRAG_EDGE_ZONE, DRAG_MAX_SPEED)
                    .min_speed(DRAG_MIN_SPEED)
                    .max_zone_fraction(0.4)
                    .on_pointer_drag(true),
            );
        }
        body
    };

    let foot = ui::feed_footer(t, "watchlist", s.feed_error());
    // An empty list has nothing to edit: its own empty state carries the way into search.
    let top = (!s.watched.is_empty()).then(|| top_bar(s, t));
    let page = ui::screen(s, t, top, body, foot);
    // The bar is a fixed header, so the page holds the status band itself (the absolute
    // phone-top setting) instead of letting the rows scroll under the clock.
    if s.mobile { page.pt(s.phone_top_inset()) } else { page }
}

/// The watchlist's control bar: the two edit toggles on the left, search on the right. It
/// exists only over a list worth editing; an empty watchlist offers search in its place.
fn top_bar(s: &State, t: &AppTheme) -> El {
    // The 12 pt unit on top and at the sides, none below: the list's own row height is the
    // space between the bar and the first row.
    let mut bar = row()
        .key("watchlist/top")
        .w_full()
        .px(metrics::PAD)
        .pt(metrics::PAD)
        .gap(8.0)
        .center_y()
        .fill(t.bg);
    bar = bar
        .child(mode_button(
            s,
            t,
            "watchlist/drag-mode",
            ListMode::Reorder,
            crate::t!("watchlist.mode_reorder"),
            icons::grip(
                15.0,
                if s.mode == ListMode::Reorder {
                    t.brand
                } else {
                    t.muted
                },
            ),
        ))
        .child(mode_button(
            s,
            t,
            "watchlist/delete-mode",
            ListMode::Delete,
            crate::t!("watchlist.mode_delete"),
            icons::trash(
                15.0,
                if s.mode == ListMode::Delete {
                    t.brand
                } else {
                    t.muted
                },
            ),
        ));
    bar.child(el().grow(1.0)).child(
        ui::soft_icon(
            t,
            "watchlist/search",
            crate::t!("nav.search"),
            icons::search(15.0, t.muted),
            false,
            |s: &mut State, tx: &mut Tx| s.set_screen(Screen::Search, tx),
        )
        .size(30.0, 30.0)
        .radius(15.0),
    )
}

/// One edit toggle: brand-filled while its mode is on, plain otherwise.
fn mode_button(
    s: &State,
    t: &AppTheme,
    key: &'static str,
    mode: ListMode,
    label: &'static str,
    icon: El,
) -> El {
    ui::soft_icon(t, key, label, icon, s.mode == mode, move |s: &mut State| {
        s.set_list_mode(mode)
    })
    .size(30.0, 30.0)
    .radius(15.0)
    .role("switch")
    .checked(s.mode == mode)
}

fn list(s: &State, t: &AppTheme, scroll_y: &Rc<RefCell<ScrollTrack>>) -> El {
    let theme = *t;
    let scroll_y = Rc::clone(scroll_y);
    col()
        .key("watchlist/list")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.watched.len(),
            s.row_h() + 1.0,
            |s: &State, i| format!("watchlist/row/{}", s.watched[i].key()).into(),
            move |s: &State, i| {
                let watched = &s.watched[i];
                row_widget(s, &theme, watched, i + 1 == s.watched.len(), &scroll_y)
            },
        )
}

fn row_widget(
    s: &State,
    t: &AppTheme,
    watched: &Watched,
    last: bool,
    scroll_y: &Rc<RefCell<ScrollTrack>>,
) -> El {
    let key = watched.key();
    let reordering = s.reorder.is_some();
    let dragging = s.is_reordering(&key);
    let press = watched.clone();
    let keys_key = key.clone();
    let title = watched.title();
    let mut content = row()
        .key(format!("row/{key}"))
        .focusable(true)
        .w_full()
        .h(s.row_h())
        .gap(12.0)
        .center_y()
        .motion(motion::SNAPPY)
        .on_key_handler(KeyHandler::from_erased(
            move |state: StateAccess<'_>, ev: &KeyEvent, _| {
                let Some(state) = state.cast::<State>() else {
                    return false;
                };
                if !ev.mods.ctrl {
                    return false;
                }
                match ev.key {
                    Key::Up => state.move_row(&keys_key, -1),
                    Key::Down => state.move_row(&keys_key, 1),
                    _ => false,
                }
            },
        ))
        .child(ui::coin_avatar(
            s,
            t,
            format!("watchlist/icon/{key}"),
            watched.badge(),
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.clone())
                        .key(format!("row/{key}/title"))
                        .font(ui::HEADING)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(watched.subtitle())
                        .key(format!("row/{key}/subtitle"))
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        )
        .child(if dragging {
            drag_handle(t, &key)
        } else if s.mode == ListMode::Reorder {
            mode_grip(t, &key)
        } else if s.mode == ListMode::Delete {
            delete_button(t, &key, &title)
        } else {
            ui::quote_cell(t, s.quotes.get(&key), s.up_color())
        });

    // The plain list's row is the K-line control; an edit mode owns the press for its drag or
    // its delete, so the row itself does nothing. The drag handler only marks travel: the
    // runtime makes a press that moved a drag, and a drag never lands as the row's tap.
    if s.mode == ListMode::None {
        content = content
            .role("button")
            .label(crate::tf!("chart.view", &[("pair", &title)]))
            .on_drag(|_: &mut State, _: &mut Drag, _: &mut Tx| {})
            .on_press(move |s: &mut State| s.open_chart(press.clone()));
    }

    // The drag mode moves the row from where the finger lands; the lift starts on the first
    // travel, not at the press, so a tap neither lifts a row nor dims the list.
    if s.mode == ListMode::Reorder {
        content = content
            .touch_drags_at_once()
            .on_drag_handler(reorder_drag(key.clone(), Rc::clone(scroll_y)));
    }

    // A lifted row grows past its slot: a card with a brand edge and a shadow, so its movement
    // shows over the dimmed list.
    if dragging {
        content = content
            .fill(t.surface)
            .radius(14.0)
            .clip_rounded(14.0)
            .border(1.5, t.brand.alpha(0.55))
            .shadow(6.0, 18.0, t.shadow)
            .scale(1.03);
    }

    let up_key = key.clone();
    let down_key = key.clone();
    content = content
        .a11y_action(
            "move_up",
            crate::t!("watchlist.move_up"),
            move |s: &mut State, _: &mut Tx| {
                s.move_row(&up_key, -1);
            },
        )
        .a11y_action(
            "move_down",
            crate::t!("watchlist.move_down"),
            move |s: &mut State, _: &mut Tx| {
                s.move_row(&down_key, 1);
            },
        );

    let mut block = col()
        .key(format!("watchlist/block/{key}"))
        .w_full()
        .role("listitem")
        .label(title.clone())
        .motion(motion::SNAPPY)
        .child(content);
    if !last {
        block = block.child(ui::divider(t));
    }
    // Dim the rest of the list so the lifted row reads as the one being moved.
    if reordering && !dragging {
        block = block.opacity(0.45);
    }
    block
}

/// The badge that replaces a lifted row's quote: a filled handle, so holding a row visibly
/// changes it before any movement.
fn drag_handle(t: &AppTheme, key: &str) -> El {
    row()
        .key(format!("watchlist/drag-handle/{key}"))
        .size(34.0, 34.0)
        .mr(10.0)
        .radius(10.0)
        .center()
        .fill(t.brand)
        .shadow(3.0, 10.0, t.shadow)
        .a11y_hidden()
        .role("presentation")
        .child(icons::grip(17.0, t.on_brand))
}

/// The drag mode's trailing control: a handle where the quote sits, so the row reads as
/// draggable before it moves. The whole row is the target; this is the badge that says so.
fn mode_grip(t: &AppTheme, key: &str) -> El {
    row()
        .key(format!("watchlist/drag-slot/{key}"))
        .size(36.0, 36.0)
        .radius(12.0)
        .center()
        .fill(t.brand_soft)
        .a11y_hidden()
        .role("presentation")
        .child(icons::grip(17.0, t.brand))
}

/// The batch-delete mode's trailing control: the row's own delete, where the quote sits in
/// the plain list.
fn delete_button(t: &AppTheme, key: &str, title: &str) -> El {
    let press_key = key.to_owned();
    row()
        .key(format!("watchlist/delete/{key}"))
        .role("button")
        .label(crate::tf!("watchlist.delete", &[("pair", &title)]))
        .focusable(true)
        .size(36.0, 36.0)
        .radius(12.0)
        .center()
        .fill(t.danger_soft)
        .hover(t.danger.alpha(0.22))
        .press(t.danger.alpha(0.30))
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.remove(&press_key))
        .child(icons::trash(17.0, t.danger))
}

/// The drag mode's gesture: the finger moves the row from where it lands. The reorder starts
/// at the first travel, not at the press, so a tap neither lifts a row nor dims the list. The
/// list's own scroll is part of the travel, so a row held at an edge keeps moving past the
/// rows that were on screen when the drag began.
fn reorder_drag(key: String, scroll_y: Rc<RefCell<ScrollTrack>>) -> DragHandler {
    DragHandler::from_erased(move |state: StateAccess<'_>, d: &mut Drag, tx: &mut Tx| {
        let Some(state) = state.cast::<State>() else {
            return;
        };
        match d.phase {
            Phase::Down => d.data = scroll_y.borrow().0.get(),
            Phase::Move => {
                if state.reorder.is_none() {
                    if !state.begin_reorder(&key) {
                        return;
                    }
                    d.data = scroll_y.borrow().0.get();
                }
                if !state.drag_reorder(d.dy + scroll_y.borrow().0.get() - d.data) {
                    // Nothing moved this frame: a live-only frame is enough.
                    tx.live_only();
                }
            }
            Phase::Up if d.cancelled() => state.cancel_reorder(),
            Phase::Up => state.end_reorder(),
        }
    })
}

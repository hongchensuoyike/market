//! The watchlist tab: one row per exchange/pair, and a footer only when a refresh failed.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use rune::tok::motion;
use rune::{
    Drag, DragHandler, El, GrowthSpec, Key, KeyEvent, KeyHandler, Live, Phase, PointerEvent,
    PointerHandler, StateAccess, Tx, col, el, icon, row, text,
};
use rune_kit::{
    SwipeAction, SwipeActions, SwipeEvent, SwipeRowBounds,
};

use crate::app::{Screen, State};
use crate::model::Watched;
use crate::theme::AppTheme;
use crate::ui::{self, icons};

const KEPT_ROWS: usize = 256;

fn swipe_content_key(key: &str) -> String {
    format!("{key}-content")
}

fn swipe_action_key(row_key: &str, action_id: &str) -> String {
    format!("{row_key}-action-{action_id}")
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
                        crate::t!("nav.markets"),
                        "watchlist/empty-markets",
                        |s: &mut State, tx: &mut Tx| s.set_screen(Screen::Markets, tx),
                    )
                    .w(220.0),
                ),
            ))
    } else {
        ui::body(vec![list(s, t)])
    };

    let foot = ui::feed_footer(t, "watchlist", s.feed_error());
    ui::screen(s, t, None, body, foot)
}

fn list(s: &State, t: &AppTheme) -> El {
    let theme = *t;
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
                row_widget(s, &theme, watched, i + 1 == s.watched.len())
            },
        )
}

fn row_widget(s: &State, t: &AppTheme, watched: &Watched, last: bool) -> El {
    let key = watched.key();
    let enabled = match watched.exchange {
        crate::model::ExchangeId::Binance => s.prefs.binance,
        crate::model::ExchangeId::Okx => s.prefs.okx,
    };
    let reordering = s.reorder.is_some();
    let dragging = s.is_reordering(&key);
    let press = watched.clone();
    let keys_key = key.clone();
    let mut content = row()
        .key(format!("row/{key}"))
        .role("button")
        .label(crate::tf!("chart.view", &[("pair", &watched.pair().display())]))
        .focusable(true)
        .w_full()
        .h(s.row_h())
        .gap(12.0)
        .center_y()
        .opacity(if enabled { 1.0 } else { 0.45 })
        .motion(motion::SNAPPY)
        .on_press(move |s: &mut State| s.open_chart(press.clone()))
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
            &watched.base,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(watched.pair().display())
                        .font(ui::HEADING)
                        .color(t.text)
                        .truncate(),
                )
                .child(
                    text(watched.exchange.name())
                        .font(ui::CAPTION)
                        .color(t.faint)
                        .truncate(),
                ),
        )
        .child(if dragging {
            drag_handle(t, &key)
        } else {
            ui::quote_cell(t, s.quotes.get(&key), s.up_color())
        });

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
        .motion(motion::SNAPPY)
        .child(swipe_widget(s, t, watched, content, dragging));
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
        .radius(10.0)
        .center()
        .fill(t.brand)
        .shadow(3.0, 10.0, t.shadow)
        .a11y_hidden()
        .role("presentation")
        .child(icons::grip(17.0, t.on_brand))
}

/// A row that reveals its trailing action tray under a horizontal drag. Unlike the kit's
/// `SwipeRow` (touch only), a mouse drag works too, so the desktop window gets the same gesture.
fn swipe_widget(s: &State, t: &AppTheme, watched: &Watched, content: El, dragging: bool) -> El {
    let key = watched.key();
    let swipe_key = format!("watchlist/swipe/{key}");
    let action_w = s.swipe.config().action_width;
    let slot = live_slot(&swipe_key);
    let open = s.swipe.is_open(&key);

    if !s.swipe.is_dragging(&key) {
        slot.dragging.set(false);
        let x = s.swipe.physical_offset_for(&key, false);
        slot.offset.set([x, 0.0]);
    }

    let delete_label = crate::t!("common.delete").to_string();
    let mut tray_action = row()
        .key(swipe_action_key(&swipe_key, "delete"))
        .role("button")
        .label(delete_label.clone())
        .w(action_w)
        .h_full()
        .center()
        .fill(t.danger)
        .motion(motion::SNAPPY)
        .child(delete_icon(delete_label));
    if open {
        let press_key = key.clone();
        tray_action = tray_action
            .focusable(true)
            .on_press(move |s: &mut State| s.remove(&press_key));
    } else {
        tray_action = tray_action.focusable(false).a11y_hidden();
    }

    let mut root = el()
        .key(swipe_key.clone())
        .w_full()
        .min_w(0.0)
        .role("listitem")
        .label(watched.pair().display())
        .a11y_action("delete", crate::t!("common.delete"), {
            let action_key = key.clone();
            move |s: &mut State, _| s.remove(&action_key)
        });
    // A lifted row grows past its slot, so only a normal row is clipped to the slot.
    if !dragging {
        root = root.clip_soft(0.0);
    }

    let layout_slot = Rc::clone(&slot);
    root = root.on_layout_any(move |rect, _| layout_slot.rect.set(rect));

    // While a row is lifted for reordering its delete tray would peek through the rounded
    // corners, and the gesture cannot swipe anyway.
    if !dragging {
        root = root.child(
            row()
                .key(format!("{swipe_key}-trailing-tray"))
                .h_full()
                .pin(None, Some(0.0), Some(0.0), Some(0.0))
                .child(tray_action),
        );
    }

    let drag_id = key.clone();
    let drag_slot = Rc::clone(&slot);
    let drag_handler = DragHandler::from_erased(
        move |state: StateAccess<'_>, d: &mut Drag, tx: &mut Tx| {
            let Some(state) = state.cast::<State>() else { return };
            let swipe = &mut state.swipe;
            let row_w = drag_slot.rect.get()[2].max(0.0);
            let bounds = SwipeRowBounds {
                row_width: row_w,
                leading_width: 0.0,
                trailing_width: action_w.min(row_w),
                leading_full_swipe: false,
                trailing_full_swipe: false,
            };
            let now = tx.clock();
            match d.phase {
                Phase::Down => {
                    let effects = swipe.step(SwipeEvent::DragStart {
                        id: drag_id.clone(),
                        bounds,
                        now,
                    });
                    drag_slot.dragging.set(true);
                    drag_slot
                        .offset
                        .snap([swipe.physical_offset_for(&drag_id, false), 0.0]);
                    // Another row closing needs a rebuild; a plain drag start stays live-only.
                    if effects.is_empty() {
                        tx.live_only();
                    }
                }
                Phase::Move => {
                    if !swipe.is_dragging(&drag_id) {
                        return;
                    }
                    let _ = swipe.step(SwipeEvent::DragMove {
                        id: drag_id.clone(),
                        logical_dx: d.dx,
                        bounds,
                        now,
                    });
                    drag_slot
                        .offset
                        .snap([swipe.physical_offset_for(&drag_id, false), 0.0]);
                    tx.live_only();
                }
                Phase::Up if d.cancelled() => {
                    let _ = swipe.step(SwipeEvent::DragCancel {
                        id: drag_id.clone(),
                    });
                    drag_slot.dragging.set(false);
                    let x = swipe.physical_offset_for(&drag_id, false);
                    drag_slot.offset.set([x, 0.0]);
                }
                Phase::Up => {
                    let _ = swipe.step(SwipeEvent::DragEnd {
                        id: drag_id.clone(),
                        logical_dx: d.dx,
                        bounds,
                        now,
                    });
                    drag_slot.dragging.set(false);
                    let x = swipe.physical_offset_for(&drag_id, false);
                    drag_slot.offset.set([x, 0.0]);
                }
            }
        },
    );

    let mut body = el()
        .key(swipe_content_key(&swipe_key))
        .w_full()
        .min_w(0.0)
        .fill(if dragging { t.surface } else { t.bg })
        .live_offset(slot.offset.smooth(motion::SNAPPY))
        .child(content)
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .drag_threshold(8.0)
        // A hold is not a click: the pointer usually starts moving a moment before the
        // one-second threshold, and the default 4 pt slop would cancel the hold for it.
        // Horizontal travel still goes to the swipe once it claims the axis; vertical travel
        // is nobody's gesture until this hold fires.
        .click_slop(1_000.0)
        .on_drag_handler(drag_handler);
    if dragging {
        body = body
            .radius(14.0)
            .clip_rounded(14.0)
            .border(1.5, t.brand.alpha(0.55))
            .shadow(6.0, 18.0, t.shadow)
            .scale(1.03)
            .motion(motion::SNAPPY);
    }

    // A one-second hold lifts the row into a reorder drag; a quicker press stays a tap.
    let hold_key = key.clone();
    body = body
        .long_press_delay(Duration::from_secs(1))
        .on_long_press_drag_handler(DragHandler::from_erased(
            move |state: StateAccess<'_>, d: &mut Drag, _| {
                let Some(state) = state.cast::<State>() else {
                    return;
                };
                match d.phase {
                    Phase::Down => {
                        state.begin_reorder(&hold_key);
                    }
                    Phase::Move => state.drag_reorder(d.dy),
                    Phase::Up if d.cancelled() => state.cancel_reorder(),
                    Phase::Up => state.end_reorder(),
                }
            },
        ));

    let menu_key = key.clone();
    body = body.on_secondary_press_local_handler(PointerHandler::from_erased(
        move |state: StateAccess<'_>, ev: PointerEvent, _| {
            let Some(state) = state.cast::<State>() else { return };
            let pt = ev.window();
            let _ = state.swipe.open_context_menu(menu_key.clone(), [pt.x, pt.y]);
        },
    ));

    let escape_key = key.clone();
    root = root.on_key_handler(KeyHandler::from_erased(
        move |state: StateAccess<'_>, ev: &KeyEvent, _| {
            if ev.key == Key::Escape {
                let Some(state) = state.cast::<State>() else { return false };
                if state.swipe.is_open(&escape_key) {
                    let _ = state.swipe.close_row(escape_key.clone());
                    return true;
                }
            }
            false
        },
    ));

    root.child(body)
}

fn delete_icon(label: String) -> El {
    col()
        .center()
        .gap(2.0)
        .child(
            icon(&icons::TRASH_ICON, 16.0)
                .color(rune::Color::WHITE)
                .a11y_hidden()
                .role("presentation"),
        )
        .child(
            text(label)
                .font(ui::CAPTION)
                .color(rune::Color::WHITE)
                .truncate(),
        )
}

struct RowSlot {
    offset: Live<[f32; 2]>,
    rect: Cell<[f32; 4]>,
    dragging: Cell<bool>,
}

impl RowSlot {
    fn new() -> Self {
        Self {
            offset: Live::new([0.0, 0.0]),
            rect: Cell::new([0.0; 4]),
            dragging: Cell::new(false),
        }
    }
}

#[derive(Default)]
struct SlotMap(HashMap<String, Rc<RowSlot>>);

fn live_slot(key: &str) -> Rc<RowSlot> {
    let slot = rune::runtime_slot(SlotMap::default, None);
    let mut guard = slot.borrow_mut();
    let map = &mut guard.0;
    if map.len() >= KEPT_ROWS && !map.contains_key(key) {
        map.retain(|_, v| Rc::strong_count(v) > 1 || v.dragging.get());
        if map.len() >= KEPT_ROWS {
            map.retain(|_, v| v.dragging.get());
        }
    }
    Rc::clone(map.entry(key.to_owned()).or_insert_with(|| Rc::new(RowSlot::new())))
}

pub fn actions(key: String) -> SwipeActions {
    SwipeActions::new().trailing(
        SwipeAction::new("delete", crate::t!("common.delete"))
            .danger()
            .icon(&icons::TRASH_ICON)
            .on_trigger(move |s: &mut State| s.remove(&key)),
    )
}

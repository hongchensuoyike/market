//! The watchlist tab: one row per exchange/pair, a footer timestamp and the refresh error.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Drag, DragHandler, El, GrowthSpec, Key, KeyEvent, KeyHandler, Live, Phase, PointerEvent,
    PointerHandler, StateAccess, Tx, col, el, icon, row, text,
};
use rune_kit::{
    SwipeAction, SwipeActions, SwipeEvent, SwipeRowBounds,
};

use crate::app::{FeedState, State};
use crate::model::{format_pct, format_price, Quote, Watched};
use crate::theme::{AppTheme, change_colors, metrics};
use crate::ui::{self, icons};

const BINANCE: &str = "#F0B90B";
const OKX: &str = "#8C9BFF";
const KEPT_ROWS: usize = 256;

fn swipe_content_key(key: &str) -> String {
    format!("{key}-content")
}

fn swipe_action_key(row_key: &str, action_id: &str) -> String {
    format!("{row_key}-action-{action_id}")
}

pub fn watchlist(s: &State, t: &AppTheme) -> El {
    let top = ui::page_header(
        s,
        t,
        "watchlist/header",
        crate::t!("watchlist.title"),
        Some(ui::soft_icon(
            t,
            "watchlist/search",
            crate::t!("watchlist.search"),
            icons::search(17.0, t.text),
            false,
            |s: &mut State| s.open_search(),
        )),
    );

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
                    ui::primary(t, crate::t!("watchlist.search"), "watchlist/empty-search", |s: &mut State| {
                        s.open_search()
                    })
                    .w(220.0),
                ),
            ))
    } else {
        ui::body(vec![list(s, t)])
    };

    let foot = (!s.watched.is_empty()).then(|| footer(s, t));
    ui::screen(s, t, top, body, foot)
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
    let content = row()
        .key(format!("row/{key}"))
        .w_full()
        .h(s.row_h())
        .gap(12.0)
        .center_y()
        .opacity(if enabled { 1.0 } else { 0.45 })
        .child(
            el().size(8.0, 8.0).radius(4.0).fill(match watched.exchange {
                crate::model::ExchangeId::Binance => {
                    rune::color::hex(BINANCE).expect("binance dot")
                }
                crate::model::ExchangeId::Okx => rune::color::hex(OKX).expect("okx dot"),
            }),
        )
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
        .child(match s.quotes.get(&key) {
            Some(quote) => quote_right(t, quote, s.up_color()),
            None => col()
                .items_end()
                .gap(3.0)
                .child(text("—").font(ui::PRICE).color(t.faint))
                .child(text("—").font(ui::CAPTION).color(t.faint)),
        });

    let mut block = col()
        .key(format!("watchlist/block/{key}"))
        .w_full()
        .child(swipe_widget(s, t, watched, content));
    if !last {
        block = block.child(ui::divider(t));
    }
    block
}

/// A row that reveals its trailing action tray under a horizontal drag. Unlike the kit's
/// `SwipeRow` (touch only), a mouse drag works too, so the desktop window gets the same gesture.
fn swipe_widget(s: &State, t: &AppTheme, watched: &Watched, content: El) -> El {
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
        .clip_soft(0.0)
        .role("listitem")
        .label(watched.pair().display())
        .a11y_action("delete", crate::t!("common.delete"), {
            let action_key = key.clone();
            move |s: &mut State, _| s.remove(&action_key)
        });

    let layout_slot = Rc::clone(&slot);
    root = root.on_layout_any(move |rect, _| layout_slot.rect.set(rect));

    root = root.child(
        row()
            .key(format!("{swipe_key}-trailing-tray"))
            .h_full()
            .pin(None, Some(0.0), Some(0.0), Some(0.0))
            .child(tray_action),
    );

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
        .fill(t.bg)
        .live_offset(slot.offset.smooth(motion::SNAPPY))
        .child(content)
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .drag_threshold(8.0)
        .on_drag_handler(drag_handler);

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

fn quote_right(t: &AppTheme, quote: &Quote, red_up: bool) -> El {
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
                .font(ui::PRICE)
                .color(t.text),
        )
        .child(text(label).font(ui::CAPTION).color(color))
}

pub fn actions(key: String) -> SwipeActions {
    SwipeActions::new().trailing(
        SwipeAction::new("delete", crate::t!("common.delete"))
            .danger()
            .icon(&icons::TRASH_ICON)
            .on_trigger(move |s: &mut State| s.remove(&key)),
    )
}

fn footer(s: &State, t: &AppTheme) -> El {
    let left = if let Some(updated) = s.updated_text() {
        row()
            .key("watchlist/updated")
            .role("button")
            .label(updated.clone())
            .focusable(true)
            .h(26.0)
            .px(4.0)
            .center()
            .radius(6.0)
            .hover(t.surface_2)
            .motion(rune::tok::motion::SNAPPY)
            .on_press(|s: &mut State, tx: &mut rune::Tx| s.refresh_now(tx))
            .child(text(updated).font(ui::CAPTION).color(t.faint))
    } else if matches!(s.feed, FeedState::Loading) {
        text(crate::t!("watchlist.loading"))
            .font(ui::CAPTION)
            .color(t.faint)
    } else {
        el()
    };

    let mut bar = row()
        .key("watchlist/footer")
        .w_full()
        .h(32.0)
        .px(metrics::PAD)
        .pb(4.0)
        .center_y()
        .gap(8.0)
        .child(left);
    if let Some(error) = s.feed_error() {
        bar = bar
            .child(el().grow(1.0))
            .child(text(error).font(ui::CAPTION).color(t.danger).truncate())
            .child(
                row()
                    .key("watchlist/retry")
                    .role("button")
                    .label(crate::t!("watchlist.retry"))
                    .focusable(true)
                    .h(26.0)
                    .px(8.0)
                    .center()
                    .radius(8.0)
                    .fill(t.danger_soft)
                    .hover(t.danger.alpha(0.22))
                    .motion(rune::tok::motion::SNAPPY)
                    .on_press(|s: &mut State, tx: &mut rune::Tx| s.refresh_now(tx))
                    .child(
                        text(crate::t!("watchlist.retry"))
                            .font(ui::CAPTION)
                            .color(t.danger),
                    ),
            );
    }
    bar
}

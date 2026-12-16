//! The watchlist tab: one row per exchange/pair, and a footer only when a refresh failed.

use rune::tok::motion;
use rune::{El, GrowthSpec, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::sortable::{
    SortableDragPresentation, SortableItem, SortableList, SortableMove, watch_scroll_viewport,
};

use crate::app::{ListMode, Screen, State};
use crate::model::Watched;
use crate::theme::{self, AppTheme, lighten, metrics};
use crate::ui::{self, icons};

/// The drag mode's list key: its rows, virtual body, floating copy and insertion bar all hang
/// off it.
const SORTABLE: &str = "watchlist-sort";
/// The page's scroll viewport key, shared by the plain list and the sortable one.
const BODY: &str = "body";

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
    } else if s.mode == ListMode::Reorder {
        // The sortable list follows the finger with a floating copy and an insertion line
        // where the row will land, and scrolls the page at its edges. It targets the page's
        // own viewport, so the control bar stays fixed above it.
        let body = ui::body_fixed(vec![sortable_list(s, t)]);
        watch_scroll_viewport(body, SORTABLE)
    } else {
        // The control bar is the page's fixed header, so the list starts right under it.
        ui::body_fixed(vec![list(s, t)])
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

/// The plain and batch-delete lists: fixed-height virtual rows, no pointer reordering.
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
                row_widget(s, &theme, watched, i + 1 == s.watched.len(), false)
            },
        )
}

/// The drag mode's list: the kit's sortable list lifts the pressed row out of its slot and
/// glues it to the pointer, opens the landing slot between the other rows with springs, and
/// commits the move on release. The same 48 pt edge band and 60–600 pt/s ramp as the kit's
/// other sortable lists scrolls a long list while the row is held at an edge.
fn sortable_list(s: &State, t: &AppTheme) -> El {
    let theme = *t;
    let kit = theme::kit(t.dark);
    SortableList::new(SORTABLE)
        .label(crate::t!("nav.watchlist"))
        .gap(0.0)
        .scroll_viewport_key(BODY)
        .drag_presentation(SortableDragPresentation::Lift)
        .virtual_rows_version(s.sortable_version)
        .virtual_rows(
            s.watched.len(),
            s.row_h() + 1.0,
            |s: &State, i| s.watched[i].key().into(),
            move |s: &State, i| {
                let watched = &s.watched[i];
                let key = watched.key();
                let title = watched.title();
                SortableItem::new(
                    key,
                    title,
                    row_widget(s, &theme, watched, i + 1 == s.watched.len(), true),
                )
            },
        )
        .state(&s.sortable, |s: &mut State| &mut s.sortable)
        .on_move(|s: &mut State, mv: SortableMove| {
            s.move_watched(mv.from_index, mv.to_index);
        })
        .build(&kit)
}

/// One row. `sortable` rows are owned by the sortable slot (its press, drag, keyboard and
/// accessibility); a plain row owns its own tap and Ctrl+arrow path.
fn row_widget(
    s: &State,
    t: &AppTheme,
    watched: &Watched,
    last: bool,
    sortable: bool,
) -> El {
    let key = watched.key();
    let dragging = sortable && s.sortable.dragging_id() == Some(key.as_str());
    let press = watched.clone();
    let keys_key = key.clone();
    let title = watched.title();
    let mut content = row()
        .key(format!("row/{key}"))
        .w_full()
        .h(s.row_h())
        .gap(12.0)
        .center_y()
        .motion(motion::SNAPPY)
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
        .child(if sortable {
            if dragging {
                drag_handle(t, &key)
            } else {
                mode_actions(t, &key, &title)
            }
        } else if s.mode == ListMode::Delete {
            delete_button(t, &key, &title)
        } else {
            ui::quote_cell(t, s.quotes.get(&key), s.up_color())
        });

    // The plain list's row is the K-line control; an edit mode owns the press for its delete,
    // and the sortable list owns it for its drag. The drag handler only marks travel: the
    // runtime makes a press that moved a drag, and a drag never lands as the row's tap.
    if !sortable {
        content = content
            .focusable(true)
            .on_key(move |state: &mut State, ev: &KeyEvent, _| {
                if !ev.mods.ctrl {
                    return false;
                }
                match ev.key {
                    Key::Up => state.move_row(&keys_key, -1),
                    Key::Down => state.move_row(&keys_key, 1),
                    _ => false,
                }
            });
        if s.mode == ListMode::None {
            content = content
                .role("button")
                .label(crate::tf!("chart.view", &[("pair", &title)]))
                // The handler only marks travel so a moved press never lands as the row's tap;
                // horizontal on touch keeps a vertical swipe free to pan the list under it.
                .on_drag(|_: &mut State, _: &mut rune::Drag, _: &mut Tx| {})
                .touch_drag_axis(true)
                .on_press(move |s: &mut State| s.open_chart(press.clone()));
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
    }

    let mut block = col()
        .key(format!("watchlist/block/{key}"))
        .w_full()
        .motion(motion::SNAPPY)
        .child(content);
    if !sortable {
        block = block.role("listitem").label(title.clone());
    }
    if !last {
        block = block.child(ui::divider(t));
    }
    block
}

/// The badge on the floating copy, where a moving row's quote would be: a filled handle, so
/// the lifted row reads as the one being moved.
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

/// The drag mode's trailing controls: one-tap move-to-top and move-to-bottom buttons to the
/// left of the grip badge that says the row can be dragged.
fn mode_actions(t: &AppTheme, key: &str, title: &str) -> El {
    let top_key = key.to_owned();
    let bottom_key = key.to_owned();
    row()
        .gap(6.0)
        .center_y()
        .child(order_button(
            t,
            format!("watchlist/move-top/{key}"),
            crate::tf!("watchlist.move_top", &[("pair", &title)]),
            crate::t!("watchlist.top"),
            move |s: &mut State| {
                s.move_row_to_top(&top_key);
            },
        ))
        .child(order_button(
            t,
            format!("watchlist/move-bottom/{key}"),
            crate::tf!("watchlist.move_bottom", &[("pair", &title)]),
            crate::t!("watchlist.bottom"),
            move |s: &mut State| {
                s.move_row_to_bottom(&bottom_key);
            },
        ))
        .child(mode_grip(t, key))
}

fn order_button(
    t: &AppTheme,
    key: String,
    label: String,
    text_label: &'static str,
    on: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(34.0)
        .px(10.0)
        .radius(11.0)
        .center()
        .fill(t.surface_2)
        .border(1.0, t.line)
        .hover(lighten(t.surface_2, t.dark))
        .press(t.line_strong)
        .motion(motion::SNAPPY)
        .on_press(on)
        .child(text(text_label).font(ui::CAPTION).color(t.text).truncate())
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

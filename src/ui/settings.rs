//! Settings: language, appearance, price colours, refresh rhythm, Cloudflare R2 and about.

use rune::tok::motion;
use rune::{Align, El, TextEdit, col, row, text};
use rune_kit::{Kit, SegmentedControl, Slider, TextInput};

use crate::app::{State, SyncPhase};
use crate::theme::{AppTheme, metrics};
use crate::ui::{self, icons};

pub fn settings(s: &State, t: &AppTheme, phone: bool) -> El {
    let k = crate::theme::kit(t.dark);

    let language = ui::card(t).key("settings/language-card").child(
        SegmentedControl::new(
            &[
                crate::t!("settings.language_system"),
                "English",
                "简体中文",
            ],
            Some(s.locale_choice()),
        )
        .label(crate::t!("settings.language"))
        .width(None)
        .on_pick(|s: &mut State, picked, _| s.set_locale_choice(picked))
        .build(&k),
    );

    let appearance = ui::card(t).key("settings/appearance-card").child(
        SegmentedControl::new(
            &[
                crate::t!("settings.appearance_system"),
                crate::t!("settings.appearance_light"),
                crate::t!("settings.appearance_dark"),
            ],
            Some(s.prefs.appearance.index()),
        )
        .label(crate::t!("settings.appearance"))
        .width(None)
        .on_pick(|s: &mut State, picked, _| s.set_appearance(picked))
        .build(&k),
    );

    // A phone has a status bar to clear and no titlebar band, so the extra top gap
    // belongs there only; a desktop window owns its own chrome.
    let layout = ui::card(t)
        .key("settings/layout")
        .children(layout_rows(s, t, &k, phone));

    let updown = ui::card(t).key("settings/updown-card").child(
        SegmentedControl::new(
            &[
                crate::t!("settings.updown_green"),
                crate::t!("settings.updown_red"),
            ],
            Some(s.prefs.up_down.index()),
        )
        .label(crate::t!("settings.updown"))
        .width(None)
        .on_pick(|s: &mut State, picked, _| s.set_up_down(picked))
        .build(&k),
    );

    let refresh = ui::card(t).key("settings/refresh-card").child(
        SegmentedControl::new(
            &[
                crate::t!("settings.refresh_5"),
                crate::t!("settings.refresh_10"),
                crate::t!("settings.refresh_30"),
                crate::t!("settings.refresh_60"),
            ],
            Some(s.prefs.refresh_index()),
        )
        .label(crate::t!("settings.refresh"))
        .width(None)
        .on_pick(|s: &mut State, picked, _| s.set_refresh(picked))
        .build(&k),
    );

    let sync = sync_card(s, t, &k);

    let about = ui::card(t)
        .key("settings/about")
        .child(
            row()
                .w_full()
                .gap(metrics::PAD)
                .center_y()
                .child(
                    text(crate::t!("app.name"))
                        .font(ui::BODY)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(
                    text(crate::tf!(
                        "settings.version",
                        &[("version", &env!("CARGO_PKG_VERSION"))]
                    ))
                    .font(ui::CAPTION)
                    .color(t.muted),
                ),
        )
        .child(ui::divider(t))
        .child(
            text(crate::t!("settings.source"))
                .font(ui::CAPTION)
                .color(t.faint)
                .w_full()
                .wrap(),
        );

    let danger = row()
        .key("settings/clear")
        .role("button")
        .label(crate::t!("settings.clear"))
        .focusable(true)
        .w_full()
        .h(46.0)
        .center()
        .radius(14.0)
        .fill(t.danger_soft)
        .hover(t.danger.alpha(0.20))
        .motion(rune::tok::motion::SNAPPY)
        .on_press(|s: &mut State| s.clear_confirm = true)
        .child(
            text(crate::t!("settings.clear"))
                .font(ui::LABEL)
                .color(t.danger),
        );

    let body = ui::body(s, vec![
        ui::section(t, crate::t!("settings.language")),
        language,
        ui::section(t, crate::t!("settings.appearance")),
        appearance,
        ui::section(t, crate::t!("settings.layout")),
        layout,
        ui::section(t, crate::t!("settings.updown")),
        updown,
        ui::section(t, crate::t!("settings.refresh")),
        refresh,
        ui::section(t, crate::t!("settings.sync")),
        sync,
        ui::section(t, crate::t!("settings.about")),
        about,
        danger,
    ]);

    ui::screen(s, t, None, body, None)
}

/// The R2 card: the four fields until a round trip proves the token, then what is saved and
/// the way to forget it. The form never stays beside a working token.
fn sync_card(s: &State, t: &AppTheme, k: &Kit) -> El {
    let Some(config) = &s.r2 else {
        return sync_form(s, t, k);
    };
    let mut card = ui::card(t).key("settings/sync-card").child(
        row()
            .w_full()
            .gap(metrics::PAD)
            .center_y()
            .child(
                col()
                    .key("settings/sync/saved")
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(crate::sync::BUCKET)
                            .font(ui::BODY)
                            .color(t.text)
                            .truncate(),
                    )
                    .child(
                        text(config.account.clone())
                            .font(ui::CAPTION)
                            .color(t.faint)
                            .truncate_middle(),
                    ),
            )
            .child(
                text(crate::t!("sync.saved"))
                    .key("settings/sync-status")
                    .font(ui::CAPTION)
                    .color(t.muted)
                    .max_lines(1),
            )
            .child(delete_button(t)),
    );
    if let Some(error) = &s.sync_error {
        card = card.child(
            text(error.text())
                .key("settings/sync-error")
                .font(ui::CAPTION)
                .color(t.danger)
                .w_full()
                .wrap(),
        );
    }
    card
}

fn delete_button(t: &AppTheme) -> El {
    row()
        .key("settings/sync/delete")
        .role("button")
        .label(crate::t!("common.delete"))
        .focusable(true)
        .size(30.0, 30.0)
        .radius(10.0)
        .center()
        .fill(t.danger_soft)
        .hover(t.danger.alpha(0.20))
        .press(t.danger.alpha(0.28))
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.forget_r2())
        .child(icons::trash(15.0, t.danger))
}

fn sync_form(s: &State, t: &AppTheme, k: &Kit) -> El {
    let busy = matches!(s.sync_phase, SyncPhase::Busy(_));
    let mut card = ui::card(t)
        .key("settings/sync-card")
        .child(sync_field(
            t,
            k,
            "settings/sync/account",
            crate::t!("sync.account"),
            &s.sync_form.account,
            "",
            |s: &mut State| &mut s.sync_form.account,
        ))
        .child(sync_field(
            t,
            k,
            "settings/sync/access-key",
            crate::t!("sync.access_key"),
            &s.sync_form.access_key,
            "",
            |s: &mut State| &mut s.sync_form.access_key,
        ))
        .child(sync_field(
            t,
            k,
            "settings/sync/secret",
            crate::t!("sync.secret"),
            &s.sync_form.secret,
            "",
            |s: &mut State| &mut s.sync_form.secret,
        ))
        .child(
            // Not a field: the build names its own bucket, and `BUCKET` is what gets created.
            text(crate::tf!("sync.bucket", &[("bucket", &crate::sync::BUCKET)]))
                .key("settings/sync/bucket")
                .font(ui::CAPTION)
                .color(t.faint)
                .w_full()
                .wrap(),
        );
    if let Some(error) = &s.sync_error {
        card = card.child(
            text(error.text())
                .key("settings/sync-error")
                .font(ui::CAPTION)
                .color(t.danger)
                .w_full()
                .wrap(),
        );
    }
    card.child(
        ui::primary(
            t,
            if busy {
                crate::t!("sync.verifying")
            } else {
                crate::t!("sync.connect")
            },
            "settings/sync/connect",
            |s: &mut State, _| s.connect_r2(),
        )
        .disabled(busy),
    )
}

/// One labelled field. The key goes on the column and the input inside it, so a test and the
/// keyboard both reach the same editor.
fn sync_field<F>(
    t: &AppTheme,
    k: &Kit,
    key: &str,
    label: &str,
    edit: &TextEdit,
    placeholder: &str,
    write: F,
) -> El
where
    F: for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
{
    col()
        .key(key)
        .w_full()
        .gap(6.0)
        .child(text(label.to_string()).font(ui::CAPTION).color(t.muted))
        .child(
            TextInput::new(edit)
                .label(label.to_string())
                .placeholder(placeholder.to_string())
                .height(40.0)
                .width(None)
                // A phone's keyboard covers the page's foot: scroll the field into view.
                .reveal_caret_on_focus(true)
                .on_edit(write)
                .on_submit(|s: &mut State, _| s.connect_r2())
                .build(k)
                .key(format!("{key}/input")),
        )
}

fn layout_rows(s: &State, t: &AppTheme, k: &Kit, phone: bool) -> Vec<El> {
    let mut rows = Vec::new();
    if phone {
        rows.push(px_row(
            t,
            k,
            "settings/layout/phone-top",
            crate::t!("settings.phone_top"),
            s.prefs.phone_top_pad,
            crate::prefs::PHONE_TOP_PAD_MIN,
            crate::prefs::PHONE_TOP_PAD_MAX,
            |s: &State| s.prefs.phone_top_pad,
            State::set_phone_top_pad,
        ));
        rows.push(ui::divider(t));
    }
    rows.push(px_row(
        t,
        k,
        "settings/layout/row-h",
        crate::t!("settings.row_h"),
        s.prefs.row_h,
        crate::prefs::ROW_H_MIN,
        crate::prefs::ROW_H_MAX,
        |s: &State| s.prefs.row_h,
        State::set_row_h,
    ));
    rows.push(ui::divider(t));
    rows.push(px_row(
        t,
        k,
        "settings/layout/bottom-h",
        crate::t!("settings.bottom_h"),
        s.prefs.bottom_bar_h,
        crate::prefs::BOTTOM_BAR_H_MIN,
        crate::prefs::BOTTOM_BAR_H_MAX,
        |s: &State| s.prefs.bottom_bar_h,
        State::set_bottom_bar_h,
    ));
    rows.push(ui::divider(t));
    rows.push(px_row(
        t,
        k,
        "settings/layout/bottom-y",
        crate::t!("settings.bottom_y"),
        s.prefs.bottom_content_y,
        crate::prefs::BOTTOM_CONTENT_Y_MIN,
        crate::prefs::BOTTOM_CONTENT_Y_MAX,
        |s: &State| s.prefs.bottom_content_y,
        State::set_bottom_content_y,
    ));
    rows
}

/// One layout row: a label, a slider with a point step, two steppers and the value.
#[allow(clippy::too_many_arguments)] // one row spec: label, range, getter, setter
fn px_row<G, F>(
    t: &AppTheme,
    k: &Kit,
    key: &str,
    label: &str,
    value: i32,
    min: i32,
    max: i32,
    get: G,
    set: F,
) -> El
where
    G: Fn(&State) -> i32 + Copy + 'static,
    F: Fn(&mut State, i32) + Clone + 'static,
{
    let dec = set.clone();
    let dec_get = get;
    let inc = set.clone();
    let inc_get = get;
    let change = set;
    col()
        .key(key)
        .w_full()
        .gap(metrics::PAD)
        .child(
            text(label.to_string())
                .font(ui::BODY)
                .color(t.text)
                .w_full()
                .truncate(),
        )
        .child(
            row()
                .key(format!("{key}/controls"))
                .w_full()
                .gap(metrics::PAD)
                .center_y()
                .child(step_button(
                    t,
                    format!("{key}/minus"),
                    "−",
                    format!("{label} −"),
                    move |s: &mut State| {
                        let next = (dec_get(s) - 1).clamp(min, max);
                        dec(s, next);
                    },
                ))
                .child(
                    Slider::new(format!("{key}/slider"), value as f32)
                        .range(min as f32..=max as f32)
                        .step(1.0)
                        .label(label.to_string())
                        .hide_label()
                        .value_text(format!("{value} pt"))
                        .width(170.0)
                        .on_change(move |s: &mut State, next, _done| {
                            change(s, (next.round() as i32).clamp(min, max));
                        })
                        .build(k)
                        // A horizontal slider: a mostly-vertical touch swipe pans the page instead
                        // of turning the knob. The kit's Slider leaves its drag axis unset, so a
                        // vertical swipe starting on the track would otherwise be eaten by it.
                        .touch_drag_axis(true),
                )
                .child(step_button(
                    t,
                    format!("{key}/plus"),
                    "+",
                    format!("{label} +"),
                    move |s: &mut State| {
                        let next = (inc_get(s) + 1).clamp(min, max);
                        inc(s, next);
                    },
                ))
                .child(
                    text(format!("{value} pt"))
                        .key(format!("{key}/value"))
                        .font(ui::CAPTION)
                        .color(t.muted)
                        .w(46.0)
                        .align(Align::End),
                ),
        )
}

fn step_button<F>(
    t: &AppTheme,
    key: impl Into<String>,
    glyph: &str,
    label: impl Into<String>,
    on: F,
) -> El
where
    F: Fn(&mut State) + 'static,
{
    let key: String = key.into();
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(28.0, 28.0)
        .radius(9.0)
        .center()
        .fill(t.surface_2)
        .border(1.0, t.line_strong)
        .hover(t.surface)
        .press(t.line)
        .motion(motion::SNAPPY)
        .on_press(on)
        .child(text(glyph.to_string()).font(ui::CAPTION).color(t.text))
}

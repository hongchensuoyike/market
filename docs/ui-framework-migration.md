# UI framework migration tasks

This is a working plan, not product documentation. Rune is a path dependency on `../rune`;
its source is the contract. The app's design system (`theme.rs`, `ui/kit.rs`, `ui/icons.rs`)
stays; this document only lists where the framework already has a better widget and a
migration is worth the churn.

## Rules

- One task per commit, independently shippable.
- Keep existing element keys, roles and labels unless the task explicitly says they change.
  Framework widgets that generate their own keys are a migration cost, not a detail.
- Each UI task ends with `cargo check --all-targets --offline`, `cargo test --offline`, a
  dark and light `--snap` of every affected scene, and a `--tree` check of keys/roles/labels.
- Do not edit `../rune`. If a widget lacks a hook this app needs, record it as an upstream
  issue instead of forking or hand-rolling around it.
- Before starting, note the framework revision:
  `git -C ../rune rev-parse --short HEAD`.
- Sortable reordering is already on the framework (`rune_kit::sortable::SortableList`) and is
  not part of this plan.

## Summary

| ID | Task | Decision | Why |
|---|---|---|---|
| T1 | Clear-confirm dialog -> `Dialog` | **Do** | Focus trap, scrim, Escape, close, focus restore for free |
| T2 | Desktop titlebar -> `WindowTitlebar` | **Do** | Window drag, double-click zoom, right-click window menu, chrome insets |
| T3 | Search hit row -> `ListRow` | **Done** | Less row code, stable key supported; scene pixel-identical |
| T4 | Cards/dividers -> `Card` / `Divider` | **Done (divider)** | Divider is a keyed 1 pt separator; the kit card would paint an accent rule |
| T5 | Loading / error -> `Spinner` / `Callout` | Skip | Current text is clear; avoids extra animation frames |
| T6 | Buttons -> `Button` / `IconButton` | Skip | Generated keys break tests/tree/a11y; bespoke geometry and skins |
| T7 | Chart intervals -> `SegmentedControl` | Skip | Loses `chart/interval/*` keys and the current tab look |
| T8 | Chart shell -> `Sheet` | Skip | The chart is a centred 90% panel, not a detent sheet |
| — | Bottom nav, candle plot, coin avatars, window snap, control bar, empty state | Keep custom | No suitable framework component (see below) |

## T1 - Clear-confirm dialog

**Current:** `src/view.rs::clear_dialog` builds a `settings/scrim` layer and a
`settings/clear-dialog` panel with a title and two custom buttons, held by `.modal(true)`
and `.modal_scope("phone")`. Focus lifecycle, scrim and Escape are assembled here.

**Target:** `rune_kit::Dialog`.

```rust
let mut layer = Vec::new();
Dialog::new("settings/clear-dialog", crate::t!("settings.clear_title"))
    .open(true)
    .width(300.0)
    .fit()
    .header(false)
    .close_button(false)
    .body_padded(true)
    .layer_margin(12.0)
    .child(body)          // the question
    .footer(buttons)      // settings/clear-cancel + settings/clear-confirm, unchanged
    .on_close(|s: &mut State| s.clear_confirm = false)
    .build(&kit, &mut layer);
```

**Steps**

1. Replace `view.rs::clear_dialog` with a `Dialog` built in `view` (keep `build` in the same
   place, push into `layers` after the chart layer).
2. Keep the two footer buttons and their keys/labels; keep the title text.
3. Drop the hand-built `settings/scrim`; `Dialog` owns the scrim layer. Check no test or
   scene targeted that key (none does today).
4. Add one focus test: open the dialog, press Tab, assert focus stays inside; Escape and a
   press on the scrim close it; cancel and confirm still do what they did.

**Acceptance**

- `clear-dialog` scene matches the current panel at 2x, both themes.
- Focus is trapped while open and returns to `settings/clear` after close.
- Keys `settings/clear-cancel` and `settings/clear-confirm` still resolve; `settings/clear-dialog`
  is the dialog root.
- Idle frame budget unchanged after the dialog closes.

**Risk:** `Dialog` adds a header and a close button by default; both are disabled above. If its
padding differs, use `.body_padded(false)` and lay the body out explicitly.

## T2 - Desktop titlebar

**Current:** `src/ui/chrome.rs::titlebar` is a custom `window/titlebar` row with
`.window_drag()`, the app name and three window buttons. `view.rs` only draws it when the
native band exists; `lib.rs` keeps `Titlebar::new(32).controls(false)`.

**Target:** `rune_kit::WindowTitlebar`.

```rust
WindowTitlebar::from_insets(cx.chrome_insets())
    .key("window/titlebar")
    .height(metrics::TITLEBAR_H)
    .fill(t.surface)
    .leading(text(crate::t!("app.name")))
    .trailing(window_buttons)   // existing window/minimize, window/maximize, window/close
    .build(&kit)
```

**Steps**

1. Change `view.rs` to pass `cx` (or chrome insets) into `ui::titlebar`.
2. Rebuild the band with `WindowTitlebar`; keep the three custom buttons for now, including
   their keys, labels and `maximized` state.
3. Remove `.window_drag()` from the custom row; the widget owns the drag band, double-click
   zoom and the right-click window menu.
4. Keep `.controls(false)` on the native `rune::Titlebar`; the app still draws its own band.
5. Add a pointer test for double-click zoom if the `Runtime` exposes it; otherwise verify the
   behaviour by hand on Windows and record it in the commit message.

**Acceptance**

- `window/titlebar` keeps its 32 pt band, app name on the left and three buttons on the right.
- `window/maximize` still switches between Maximize and Restore; the existing titlebar test
  passes unchanged.
- Dragging empty band areas moves the window; double-click zooms; right-click opens the window
  menu (manual check on Windows).
- Phones and tablets draw no band at all; `phone_layout_controls_only_appear_without_a_titlebar`
  stays green.
- Desktop snapshots before/after are pixel-comparable outside the new band internals.

**Risk:** `WindowTitlebar` is the full window width and reserves native control insets; in this
app the column already is the window width. If the native titlebar's insets fight the app's
32 pt band, fall back to `.height(32.0)` and keep `controls(false)`.

## T3 - Search hits on ListRow (optional)

**Current:** `src/ui/search.rs::hit_row` assembles a row with avatar, title/subtitle and a
trailing add button.

**Target:** `ListRow::new(title).key("search/hit/<key>").description(subtitle).leading(avatar)
.trailing(add_button).on_press(...).build(&kit)`.

**Trigger to do it:** the result row gains another accessory (badge, price, market icon) or
the row code grows past its current ~50 lines. (Landed early at rev `7cb993de`: the row keeps
its 54 pt height, 12 pt padding and gap by overriding the kit row's 10 pt metrics, the two
text lines come through `title_with` with the page's own type, and the subtitle is both drawn
and set as the accessible description. Before/after snapshots are pixel-identical in both
themes.)

**Acceptance:** `search` scene unchanged; tapping the row still does not add; the star still
adds; `search/hit/<key>` and `search/add/<key>` resolve; `adding_from_search_keeps_the_page_open`
passes.

## T4 - Card and Divider (optional)

**Current:** `ui::card` and `ui::divider` are tiny wrappers over `col` and `el`.

**Target:** `rune_kit::Card` and `rune_kit::Divider`, wrapped in a keyed element because both
generate their own keys.

**Decision:** the divider moved, the card did not. `rune_kit::Divider` is a 1 pt line
(`divider_thickness()`) with `role="separator"`, and `ui::divider` only overrides its fill to the
card's `line` token instead of `border_base`; the settings snapshots are pixel-identical in both
themes. `rune_kit::Card` is not this card: it paints a 2 pt accent rule down the left edge and
pads 10/8/12, so migrating would redesign every settings card away from the 12 pt unit and its
1 pt border. Revisit only if the kit card gains a plain, keyed surface variant.

## Explicitly not migrating

- **Buttons (`Button`/`IconButton`).** The kit derives element keys from the control itself;
  this app's tests, scenes and a11y automation use stable keys such as
  `watchlist/drag-mode`, `settings/layout/row-h/minus`, `search/add/<key>`. Migrating would
  either change those keys or need keyed wrappers whose focus and a11y keys still differ. The
  app's 30/34/36/48 pt geometry and button skins are part of the design system. Revisit only
  for a new control with no existing key contract.
- **Chart interval tabs.** `SegmentedControl` is a single control with generated keys; the
  four `chart/interval/*` tabs and their selected style are deliberate. Not worth the key and
  layout churn.
- **Chart shell as a `Sheet`.** The K-line panel is a centred 90% panel with a fixed header,
  plot, volume chart and date row. A detent sheet changes that geometry and the phone gesture.
  Keep the custom modal panel.
- **Candle plot and volume histogram.** `rune-kit` ships `BarChart`/`LineChart`, not
  candlesticks. Keep `canvas_with` + `Shape` + the pointer scrub.
- **Bottom tab bar.** `NavigationStack` is a page stack with a back bar; `TabStrip` is a top
  tab strip. There is no bottom-nav component that carries this app's height/content-offset
  preferences. Keep the custom bar.
- **Coin avatars and the icon cache.** `assets/coin-icons`, `build.rs`, `ImageCache` and the
  monogram fallback are app asset infrastructure, not a generic widget.
- **Phone/tablet columns and window snap correction.** The framework offers min/max window
  hints only; pulling a WM-tiled window back to 390 pt is app policy.
- **Watchlist control bar, empty state, quote cell.** Product composition; no generic widget
  fits without losing the app's own keys and spacing.
- **Theme and icons.** `theme.rs` maps the brand palette into `Kit`; `icons.rs` owns the SVG
  art. Both already use framework primitives (`PaletteSeed`, `Icon`).

## Upstream gaps found

- **`rune_kit::Dialog` has no `modal_scope` hook** (rev 7cb993de). T1 mounted the dialog inside
  the phone column, where its scrim covers the page only, but the framework's modal trap is
  window-wide: on desktop the titlebar band looks live while it is inert. A
  `Dialog::modal_scope(host)` forwarding to `El::modal_scope` would restore the old scoped
  trap. Not forked around here.

## Suggested order

1. **T1** (small, real behaviour gain).
2. **T2** (small diff, desktop behaviour gain).
3. Re-evaluate **T3** only when the search row grows.
4. Leave the rest until a concrete need appears.

## Verification commands

```powershell
cargo check --all-targets --offline
cargo test --offline
cargo run --offline -- --snap tmp/t1-clear-dark.png --scene clear-dialog --settle --scale 2
cargo run --offline -- --snap tmp/t1-clear-light.png --scene clear-dialog --settle --scale 2 --theme light
cargo run --offline -- --snap tmp/t2-titlebar.png --scene watchlist --settle --scale 2
cargo run --offline -- --tree tmp/t2-tree.json --scene watchlist --settle
# the Rune checkout's startup/frame-budget heuristic, run from this repo
bash ../rune/scripts/app-audit .
```

Delete the snapshots and tree dumps when the task lands.

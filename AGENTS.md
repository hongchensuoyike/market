# Market — agent rules

A personal, read-only market viewer built with Rune (Rust GPU UI). It is a 390 × 844
phone-shaped column on desktop, a full screen on a phone, and a fixed-width column on a tablet.
Two tabs, Watchlist and Settings; search is a page the watchlist's own bar opens. Crypto
pairs come from the public Binance/OKX spot
endpoints; US-listed shares, Chinese A-shares and share indices come from Tencent's public
quote, K-line and search endpoints. Prices only: the app is a watchlist and an add control, not a place to read a
coin's profile. No accounts, trading or trading keys: the only credential the app holds is an
optional Cloudflare R2 token for syncing the watchlist between devices.

The framework is the sibling checkout `../rune` (upstream `dev`), someone else's code updated
continuously upstream; this app must stay in sync with it. Treat its source and examples as the
documentation for this app and never modify it (see **Rune framework is read-only** below).
`README.md` says what the app does; keep it in sync with the code.

## Commands

```sh
cargo run --offline
cargo check --all-targets --offline
cargo test --offline
cargo run --offline -- --list-scenes
cargo run --offline -- --snap tmp/watchlist.png --scene watchlist --settle --scale 2
cargo run --offline -- --snap tmp/watchlist-light.png --scene watchlist --settle --scale 2 --theme light
cargo run --offline -- --tree tmp/tree.json --scene watchlist --settle
cargo test --offline live_apis_answer -- --ignored --nocapture
cargo test --offline live_r2_answers -- --ignored --nocapture   # R2, read-only; needs MARKET_R2_* env
./scripts/install-ios.command                    # iOS build + sign + install on the paired iPhone (macOS)
powershell -NoProfile -File scripts/fetch-coin-icons.ps1   # refill assets/coin-icons
scripts\android-emulator.cmd                      # emulator + APK + install + launch
powershell -NoProfile -File scripts/android-emulator.ps1 --build-only
```

`--offline` is deliberate: the machine may not reach the crates.io index. The lockfile and the
local registry cache carry the build. A new crate that is not already cached will fail here.

Headless runs skip `on_ready`, so scenes never touch the network. The live smoke test is
`#[ignore]`; run it by hand after touching an adapter or the HTTP layer. `--tree` is the ground
truth for keys, roles, labels and rects; `--theme light` renders the light palette (the default is
dark).

## When the app is open

- `market.exe` locks `target\debug\market.exe`, so a rebuild after a source change fails with
  `failed to remove file ... (os error 5)`. If the app is running and you need to build, run or
  snapshot, close it yourself — `Stop-Process -Name market -Force` — without asking the user.
  `cargo check` and `cargo test` link other binaries and can run beside it, but close it before
  `cargo build` / `cargo run` anyway.
- `run.cmd` hands a launch to the running exe instead of rebuilding, so never use it to pick up a
  rebuild while an old window is open.
- If the app was open before you started, start `target\debug\market.exe` again when the work is
  done, so the window shows the new build.
- Delete snapshots, strips, `--tree` dumps and scratch dirs you produced unless a doc links to
  them.

## Shape

```text
src/app.rs       State, Screen, SearchPhase, FeedState, tick, Latest jobs and lifecycle;
                 src/app/ holds the domain actions (chart, r2, search, settings, watchlist)
src/view.rs      root column, desktop titlebar, chart/clear layers
src/ui/          kit (type/cards/buttons), chrome (titlebar/tabs/footer), watchlist,
                 chart (K-line modal), search, settings
src/model.rs     Pair/Watched/Quote, price and percent formatting, query normalization
src/exchanges/   Registry + Binance/OKX/Tencent adapters, process-wide instrument caches
src/prefs.rs     prefs.json and quotes.json
src/secret.rs    the platform's credential store: the R2 token, and Android's Keystore seal
src/sync/        the R2 sync: r2.json, the object format, SigV4 signing, upload ledger
src/store.rs     data dir and atomic write
src/i18n.rs      two-column catalog; t!/tf! check keys in const
src/coins.rs     ticker -> bundled logo bytes, ImageCache decode, monogram fallback
src/icon.rs      the app icon: window, taskbar and Alt+Tab
src/scenes/      deterministic offline fixtures
src/tests/       headless tests by area, with shared runtime helpers in support.rs
android/         AndroidManifest, adaptive launcher icon, MarketActivity; host from ../rune
ios/             Info.plist, privacy manifest, app icon set, Provision.xcodeproj (signing stub)
scripts/install-ios.command  builds, signs and installs the iOS app on the paired iPhone
build.rs         scans assets/coin-icons into the bundled icon table, embeds the Windows icon
assets/coin-icons/<ticker>.svg|png plus SOURCES.md
assets/*.ttf, NotoSansCJKsc-Regular.otf  bundled UI fonts (Inter + Noto Sans SC)
assets/app-icon/ the app icon master, its PNG set and the Windows .ico
```

## Rules

- Any UI feature starts by searching the local framework under `../rune` (`rune` and
  `rune-kit`): if it already exposes an API — an `El` builder, a handler, a kit control — call
  that API instead of hand-rolling the behaviour, gesture, timer or widget here.
- `view` is pure: no file I/O, clock reads, network, locks, sleeps or logging. Handlers call
  `State` methods; background work returns through `rune::Latest` and `poll`.
- The watchlist is the only page with a feed, so the refresh loop runs only while that tab is
  visible, no chart is open and the list is non-empty. A hidden tab arms no feed timer, and
  Search and Settings arm none. The one app-wide wake is the R2 sync below: it is not a feed, so
  it keeps its own deadline on every page.
- The watchlist is the only thing R2 holds. A change (add, remove, clear, reorder) uploads the
  whole list at once with a fresh random revision; the periodic read compares the object's
  revision with the one in `r2.json` and downloads over the local list when they differ, so the
  last writer wins. Nothing else is synced: no prefs, no quotes, no chart state.
- The bucket is a constant (`sync::BUCKET`), not a setting: one build points every device at one
  place. The form asks for the account and the two S3 keys only.
- Connecting is a real round trip, not a shape check: the app makes the bucket and the object
  exist (a 404 creates them, 409 means the bucket was already there) and only keeps the token
  when it succeeds and the credential store took it. A failed check leaves the form and the
  previous token alone. The delete control drops this device's entry and `r2.json` and nothing on
  R2 — another device may still be reading it.
- The token never reaches a file. `r2.json` in the data dir carries the account, the revision and
  the dirty flag; the two S3 keys live in the platform's credential store (`src/secret.rs`):
  Credential Manager on Windows (a per-user, DPAPI-encrypted vault), the Keychain on macOS and
  iOS, the Secret Service (GNOME Keyring, KWallet) on Linux, and on Android a Keystore-sealed file
  in the app's sandbox (`android/src/.../MarketSecrets.kt` plus `src/secret/android.rs`), because
  Rune's `Credentials` has no Android backend. The store is read once, at startup before the
  window; a write (`sync::run`) and the delete (a worker spawned by `forget_r2`) never block the
  frame path. A headless process gets Rune's in-memory store, and a test gets
  `Credentials::memory`. The card shows the bucket and the account, not the secret, and no token
  reaches a log or a label. Scenes and tests never reach the network or the store: `is_scene`
  stops the sync timer, the connect form and the delete.
- An upload that a newer change superseded must not write: `sync::claim_push` hands each upload
  a sequence and the writer skips when a newer one is queued, so an older body can never land
  after a newer one.
- Adding is always an explicit add control on the row, never the row itself; the search page
  stays open after an add so several pairs can be added in a row.
- The watchlist's control bar is its fixed header: the drag-mode and batch-delete toggles on
  the left, search on the right. The bar belongs to the list, so an empty watchlist has none
  (its empty state carries the way into search); one mode at a time, and the button pressed
  again returns to the plain list. It keeps the 12 pt unit above and beside its 30 pt buttons
  and none below: the first row's own height is the space under it. A
  press on the watchlist's bottom-bar slot is the page's own gesture once that tab is already
  on screen: the list returns to its first row and the feed refreshes now. The settings tab
  does the same: the page returns to its first card, and nothing refreshes because it has no
  feed. From another tab the same press only switches.
- A phone draws edge to edge under the status bar. `prefs.phone_top_pad` is an absolute inset
  from the window top (20-200 pt, default 50): a page without a header carries it inside its
  scroll as its first padding with a scroll edge fade, so rows slide under the clock, and a
  page with a fixed header (watchlist, search) takes it on the page itself; never add the
  platform safe area on any edge. The bottom bar sits flush with the bottom edge and is placed
  by `bottom_bar_h` / `bottom_content_y` alone.
- Search is a page of its own, opened by the watchlist bar and closed by the close button
  beside the field, a tab press or Esc — never a layer over the list and never a bottom-bar
  slot of its own. Its field is the page's fixed header (it takes the phone top inset through
  the page, not a scroll), and entering the page puts the caret in it; the field's own trailing
  control clears the query, the one beside the field closes the page.
- The plain list has no row gesture beyond the tap: no sideways swipe, no press-and-hold
  reorder, no right-click menu. A press that travels is a drag, and a drag never lands as the
  row's tap, so swiping a row opens nothing. Reordering is only the drag mode, and it is the
  kit's sortable list: the pressed row lifts into a raised card that follows the finger, the
  rows around it spring aside to open the landing slot, and the data order changes only on
  release (a cancelled drag changes nothing). The mode cannot pan. A row held near the list's
  top or bottom edge auto-scrolls it with the kit's 48 pt / 60–600 pt/s ramp, and the lifted
  row keeps up with the scroll (a host-level copy keeps it visible once its own row scrolls
  out). Keyboard and assistive technology use the kit's Space/Enter lift, arrows, Home/End and
  Alt+Arrow direct moves in the drag mode; `Ctrl+↑/↓` on a focused row is the plain list's
  path. The batch-delete mode puts a delete button where each row's quote was, and the drag
  mode puts a grip badge there, so a row says how it can be moved before it moves. An edit
  mode owns the row, so pressing it opens no modal; the mode ends when the list is emptied or
  the watchlist is left.
- A crypto pair whose base is not BTC (Binance/OKX) also offers a `vs BTC` switch in the K-line modal header. It replaces the stats with two stacked candle-and-volume panels, BTC first and the pair second, aligned slot-for-slot by K-line open time against BTC/USDT from the same exchange. One request fetches both series; a missing BTC bar is an empty slot; pointer, drag and arrows move one shared slot and the shared date row, and no candle prices or turnover figures are shown. Under the date row the view shows objective figures only: `逆势上涨` counts shared slots where the pair's close is above its open while BTC's close is below its open, and `逆势下跌` the opposite (pair below open, BTC above); `上涨成交额倍数` / `下跌成交额倍数` are each direction's mean turnover divided by the median turnover of all shared slots (`—` when there are no such bars or no turnover); `相对BTC` is the pair's window return minus BTC's over the first and last shared slots (`—` when prices are unusable). Bar direction compares the exact raw decimal strings like the candle colours, and a missing BTC slot is never counted. Never add a probability, score or “main force” label: OHLCV cannot support one. The switch is hidden on BTC pairs, shares and indices; closing and reopening starts on the single chart.
- Tapping a row opens the K-line modal for that row's own exchange and pair. Its header shows
  open/high/low/close and one row with turnover in the quote asset and volume in the base
  asset, each label on the same line as its figure. The body is a candle plot with one date
  row under it; the fields and the date read the candle under the pointer, the newest one when
  the pointer is off the plot. The date sits under the plot with its text centred on the
  pointed candle's vertical line (leaning a little into the panel's padding at the series
  ends, never past it). The plot draws no gridlines and carries no price box or readout. A
  volume histogram under the candles shares their slots, colours and locator line; it charts
  the base volume, while the turnover is a number only. The pointer reads the same candle over
  either card. Day/week/month pick one 60-bar series at a time; a year is requested as UTC
  monthly bars (`1M` / `1Mutc`) and folded by `year_candles` into one candle per calendar
  year. Every price comes from the exchange's raw decimal string like every other price.
- Prices are displayed from the exchange's raw decimal string. Never route a price through
  `f64`; only the 24h change may be `f64`. A source that sends a scaled integer carries its
  own decimal places, and `shift_decimal` restores the string exactly.
- A row is either a pair or a listed share. A share's symbol is Tencent's own instrument id
  (`usAAPL.OQ`, `sh600000`, `usNDX`), its quote half is the currency it trades in, and its row
  reads the code (`AAPL`, `600000`) above the venue's name for it (`苹果`, `浦发银行`) — no
  invented ticker, no reconstructed id, no English name the source does not have. Its K-lines
  come from Tencent's `newfqkline/get` endpoint without an adjust suffix: unadjusted for
  shares and full history for US indices. A-share volume arrives in lots, so the adapter
  shifts it to shares before it becomes a candle; US volume is already shares. The lot unit
  follows the symbol's market prefix (`sh`/`sz`/`bj` are lots, `us` is shares), not the source
  it came from. Turnover is the K-line's own turnover column: A-share shares and indices
  report it in 万元 and the adapter shifts it to yuan, US shares report dollars; a US index's
  column is the volume multiplied by the index level, not a traded amount, so its candle's
  turnover stays empty (shown as `—`). An index is the same kind of
  row with its halves swapped — its name is the title and its code the line under it, since
  nobody knows an index by `000300` — and its quote half is `PTS`, not a currency. Search keeps
  a result only in the class the source asked for (A-share shares, US shares, or indices with
  type `ZS`).
- The app icon is one master (`assets/app-icon/app-icon.svg`): `build.rs` embeds
  `app-icon.ico` as the Windows executable's icon resource, id 1 (Explorer's file icon), and
  `src/icon.rs` hands each window its icon — that resource on Windows, else the bundled 256 px
  PNG — so no desktop target reads a file at launch. Android's launcher icon is the adaptive
  icon in `android/res` (background, foreground and monochrome vector layers composed by
  `mipmap-anydpi-v26/ic_launcher.xml`, no mipmap PNGs), iOS from the bundle. The desktop PNGs
  come from `scripts/make-app-icon.ps1`; do not add a second icon path or an icon URL.
- A row's logo is bundled art keyed by the row's badge (`Watched::badge`: the base ticker for
  a pair, the source's name for a share) through `assets/coin-icons`, `build.rs` and
  `src/coins.rs`: no image URL, no asset path read at run time, no network. A badge without art
  is a monogram, never a blank slot; keep the slot's size the same either way. Scenes wait for
  their icons (`CoinIcons::settle`) so a snapshot is deterministic.
- One row is one `(exchange, native symbol)` pair. Do not deduplicate the same pair across
  exchanges.
- Search hits are grouped by exchange, the indices' group first, and ranked exact > prefix >
  contains, with stablecoins before cross pairs. Metadata lists are cached in memory for the
  life of the process.
- Every source is always on: there is no per-source switch, so a feed and a search ask all of
  them and a row is never dimmed for its venue.
- Every user-facing string goes through `crate::t!` / `crate::tf!`. Adding a language means a
  third column in `TEXTS`, not a second lookup path.
- No explanatory copy on screens. Labels, errors and real warnings only.
- Every screen/sub-state gets a scene that runs without network, keys or the clock. Look at the
  `--scale 2` PNG after UI changes; a clipped row passes `cargo check`.
- The desktop window keeps the phone's 390 pt width and a user-resizable height (480 pt floor, band included): maximizing adds rows, never a scaled page. A window-manager snap/tile that bypasses the min/max hints is pulled back to 390 pt in `view`. A tablet keeps the same centred column with the screen's height. The desktop window remembers its last frame in `prefs.json` (`window_placement`, from `App::on_placement`) and reopens there; a launch with no saved frame opens centred, and Rune drops a saved position that is no longer on a connected display.
- Keep `Cargo.toml`'s `[patch.crates-io]` entries identical to `../rune/Cargo.toml`.

## Finding Rune answers

Rune is a path dependency on the sibling checkout `../rune` (`D:\web\rune` on this machine;
upstream `dev`, fast-forwarded every five hours by `files\scripts\refresh-rune.ps1`). That
working tree **is** the framework this code compiles against — read it, not the website or memory
(which may describe a different HEAD). Resolve it once per shell:

```sh
R=../rune
```

Then go straight to the file that answers the question:

| Question | Read |
|---|---|
| How the framework works: lifecycle, key routing, headless flags | `$R/crates/rune/README.md` |
| A component's options and variants | `$R/crates/rune-kit/README.md`, then `$R/crates/rune-kit/src/<area>/` |
| A builder method on `El`/`Cx`/`Tx` | `rg -n "pub fn <name>" $R/crates/rune/src/el` |
| What an element does to layout or paint | `$R/crates/rune/src/el/` — `layout/`, `visuals/`, `text/`, `scroll.rs`, `anchor.rs`, `sticky.rs` |
| `Runtime`'s test API | `$R/crates/rune/src/runtime/api/*.rs` and `runtime/input/api.rs` |
| A working example of a feature | `rg -n "\.<method>\(" $R/examples` |
| CLI and headless-run flags | `$R/crates/rune/src/tooling/args.rs` |
| Frame pipeline, commits, state ownership | `$R/ARCHITECTURE.md` |
| Why a decision was made | `$R/research/` |
| What a newer rev changed | `$R/CHANGELOG.md` and `$R/changelog/` |

What makes a lookup fast:

- Grep the implementation, not prose. `rg -n "fn <name>" <crate>/src` lands on the behaviour and
  its doc comment, which is the contract. README prose lags the tree.
- A builder's default is the field initializer in the same module: `rg -n "<field>: " <file>`.
- Behaviour tests are the best examples: `rg -n "<thing>" $R/crates/rune/src --glob '*_tests.rs'`
  and `$R/crates/rune/src/**/tests/`.
- For anything about **this** app's tree, ask the binary:
  `cargo run --offline -- --tree tmp/t.json --scene NAME --settle` is ground truth for keys,
  roles, labels and rects.
- `$R/scripts/app-audit .` scans this repo for startup and frame-budget pitfalls (heuristics;
  `--strict` exits 1 on a finding). Run it before claiming a perf win, and after a refresh.

## Rune framework is read-only

`../rune` belongs to upstream (someone else's framework, updated continuously) and this app
must stay in sync with it. Never modify it for app work: no local commits, branches, patches,
forks, vendored copies or app code in the checkout, and never leave it dirty — the refresh job
only fast-forwards and skips a dirty tree. Never edit `~/.cargo/git/checkouts/` (a Cargo cache;
a rev bump deletes it).

When the framework looks wrong — a bug, a missing API, or a documented behaviour the code does
not have — first bring `../rune` to the current upstream head (`git -C ../rune pull --ff-only`)
and rerun the failing case; the five-hourly refresh may already carry the fix, so check
`git -C ../rune log --oneline -5` before digging in.

If the current upstream still reproduces it, solve it in this app's own code first: a workaround,
feature gate or app-side implementation beats a framework edit, because any edit drifts from
upstream and blocks the sync. Report the evidence (file, test, failing case) and the workaround
to the user, and discuss whether to give feedback upstream. Rune does not take pull requests:
at most, with the user's agreement, open an issue with the reproduction, the proposed API and
the trade-offs, and give the user the link.

## Languages

- Rust is the only language for code that ships: `src/`, `build.rs`, and any tool that outgrows
  a shell script.
- Everything else is a platform script — `*.cmd`, `*.ps1`, `*.sh` — driving the Rust toolchain.
- Nothing else: no Python, Node, Ruby or other interpreter, not as a repo file and not as an
  inline `python -c` / `node -e` in a script. A file in another language is a defect to port,
  not a precedent.

## Platforms

- Five targets are first-class: Windows, Linux, macOS, iOS and Android. Design every feature for
  all five before writing it; desktop is not the default assumption.
- Platform APIs sit behind a trait/`#[cfg(..)]` seam and the shared path compiles on every
  target; no target's code leaks into the common path.
- `src/app.rs`, `src/model.rs`, `src/view.rs` and `src/ui/` are the shared core: they must
  build for desktop and the phone targets alike.
- Assume platform differences: path separators and case sensitivity, line endings, locale,
  DPI/scale, safe-area insets and text input. Hover and right-click are not mobile gestures;
  touch uses tap, pan and the explicit edit modes, never a hidden swipe or long-press.
- A target with no implementation yet is a gap to wire, not a reason to exclude it. Keep it
  compiling and fall back by capability; never claim a behaviour that is not wired.

## Views

- Every testable or animated element has a stable `.key("...")`, scoped `"parent/child"`; never
  use a list index as a key.
- Interactive elements declare `.role(..)`, `.label(..)` (icon-only controls too),
  `.focusable(true)`, and `checked`/`expanded`/`value` state where they have one.
- Handlers (`.on_press`, `.on_drag`, `.on_key`) mutate state; work belongs there, not in `view`.
- Colours, type styles and motion come from `theme` / `ui` (`HEADING`, `CAPTION`, `PRICE`,
  `motion::SNAPPY`); no raw colours or durations at call sites. Shared spacing and heights live in
  `theme::metrics`; one-off point values are fine for a single row, but two places that must
  agree belong in `metrics`.

## State

- One enum per mode; no clusters of `bool`/`Option`/`Instant`.
- `poll` returns `true` only when visible state changed.
- Timers use `tx.wake_at(..)`; handle the wake in `poll` (see `State::tick`).
- Startup work (network, caches) goes in `on_ready`; land it with `tx.instant()`.
- Off-thread work returns through `Latest<T>` (and `task::spawn`/`task::serve`); high-frequency
  values use `Live<T>` + `Tx::live_only()`. Never mutate `State` from a worker.
- The locale is a process-wide atomic (`i18n::set_locale`), not thread-local: a test that asserts
  copy can race with another test switching it. Pin the locale right before the frame that reads
  the text.
- The Android activity reads exactly one preference back out of `prefs.json`: `appearance`
  (`system` / `light` / `dark`), to tint the system bar icons. Renaming that field or its values
  means updating `android/src/dev/market/MarketActivity.kt` in the same change.

## Layout

- One spacing unit: every page keeps 12 pt on all four sides (`metrics::PAD`), spaces its
  blocks 12 pt apart and pads a card 12 pt. The search field keeps that unit above and below
  it, and the results start one unit under it (the body adds no top padding of its own).
- Flexbox/Grid defaults; `.grow` inside an auto-height column collapses a `.scroll` to 0 — bound
  the ancestor height and add `.min_h(0.0)` on intermediate columns.
- **Text never wraps by itself.** A sentence/paragraph needs `.w_full().wrap()`; an unbroken
  string (symbol, address, hash) needs `.w_full().wrap_anywhere()`; a one-line row/label needs
  `.truncate()` or `.max_lines(n)`. A wrapping child inside a `row()` also needs `.min_w(0.0)`
  (or `.shrink()`): flex `min-width:auto` otherwise keeps it at max-content width and it
  overflows with no error and no ellipsis.
- Builder names are not CSS names: `.px/.py/.pt/.pb` (no `.padding_top`), `.shadow(y, blur,
  color)` (3 args), `.radius(r)` only (no per-corner radius), `.align(Align::Center)` for text
  (there is no `.center_text` or `.line_height`; line height lives on `TextStyle::lh`).
- Long lists use `El::virtual_rows` (needs `.growth(GrowthSpec)` and a `.scroll` viewport);
  stable subtrees use `memo`.
- Borders paint inside the box and take **no layout width**; `.border_layout()` opts into a
  device-pixel-snapped border that does. A padding calculation that adds the border is off by it.
- `.truncate_middle()`, `.truncate_head()` and `.truncate_fade()` pair with `.truncate()`; all
  four set `flex-shrink: 1` and zero an automatic `min-width`, and a text input ignores them.
- `.sticky_top/.sticky_bottom/.sticky_left` pin during paint and hit testing without re-laying out.
- Popovers use `.anchored*`, not `absolute`. A full-screen layer you own (search sheet, scrim,
  dialog) is `.absolute(0.0, 0.0).w_full().h_full()` as a sibling of the screen — a bare `el()`
  root stacks children at the origin. On desktop the layer hangs off the window root, so a modal
  scrim dims the titlebar band too; a tablet and a phone attach it to the 390 pt column, so a
  dialog sizes to the column and not to the slab.
- A `row()` of grown cards needs `.items_start()` and `.min_w(0.0)` on each card, or flex sizing
  lets them overlap.

## Motion

- Springs only: `.motion(..)`, `El::transition_motion`, `El::frame_motion`, `El::press_motion`,
  `Transition`. No hand-stepped animation loops.
- Frame 1 never animates: entrances start on the first commit. `Tx::instant()` lands an update
  without motion; a geometry test steps `frame(dt)` or calls `settle_all()` first.
- Reduce Motion is automatic; don't special-case it.

## Performance

- Idle = zero work: no always-on frame loop, no unconditional `poll` returning `true`.
- No file I/O / `stat` / `sync` / rename in `view`, `poll`, input or animation.
- Every cache is bounded in entries and bytes (count decoded pixels, metadata lists).
- Run `scripts/app-audit` from the Rune checkout before claiming a perf win.

## Accessibility

`.label(..)` on icon-only controls, `.role(..)` on custom widgets, `.checked`/`.expanded`,
`.focusable(true)`, and a keyboard path for every pointer action. A canvas icon inside a labelled
control is `.a11y_hidden().role("presentation")`, so the control is what a reader announces.

## rune-kit notes

- `TextInput::new(&s.field)` copies the `TextEdit`; `.on_edit(|s: &mut S| &mut s.field)` supplies
  the write path. A view only has `&S`, so a field helper needs both the `&TextEdit` to draw and
  the write closure to edit. Call `.key(..)` on the `El` returned by `.build(&k)`, or the editor
  is unreachable from tests and a11y.
- `TextInput::label` / `TextArea::label` are accessibility-only and draw nothing.
- `SegmentedControl::new(&labels, selected)` is 232 pt wide by default and truncates longer
  labels; use `.fit()` or `.width(Some(w)/None)`.
- Overlay builders (`Select`, menus) take `.build(&k, &mut layer)` and return their trigger;
  attach the collected `layer` at the root after the screen (see `view.rs`).
- A card that stacks children is a `col()`.
- `Shape::new().stroke(points, width, color)` is the 3-argument open polyline with round caps;
  `stroke_with(points, closed, width, cap, color)` is the 5-argument form.
- `SwipeRow::build(&k)` fills its content with `Kit.c.bg_base` by default; pass
  `.surface_fill(page_bg)` when the row sits directly on the page (the watchlist does), or the
  row paints a card behind flat content.
- Build controls from `theme::kit(dark)` (a `Kit::from_palette`); don't hand-roll control colours.

## Tests

- `Runtime` drives frames, pointer, keys, IME and a11y without a window:
  `Runtime::new(state, view, (w, h), Env { system_dark, scale })`, then `rt.frame(dt)`,
  `rt.find(key)`, `rt.presented(key)`, `rt.pointer_down/up`, `rt.key(..)`, `rt.paste(..)`.
- If the app's timers live in `poll`, set `rt.poll = Some(poll);` — `Runtime::new` does not take
  it, and without it the clock advances but timers never fire.
- After a direct `rt.state` write call `rt.invalidate()` before `rt.frame(..)`, or assert on a
  stale tree.
- `rt.paste("...")` needs focus and one frame: tap the field key, paste, then
  `rt.frame(1.0/60.0)` before reading the `TextEdit`.
- Guard any process-wide global (instrument caches, locale) with a `Mutex` in tests, or pin it
  immediately before use.
- `rt.find(key)` is the layout centre and treats an exiting element as gone; `presented(key)` is
  the drawn `[x, y, w, h]` plus effective opacity and still resolves it (`--tree` follows
  `find`). Aim pointers with `find`, assert geometry with `presented`.
- `rt.set_viewport((w, h), scale)` resizes without rebuilding: a responsive assertion is a
  second frame, not a second runtime.
- One test per behaviour: input → state change → presented geometry. Step frames; never `sleep`.
  `rt.settle_all()` before asserting final layout and before `rt.find(key)` when the screen just
  changed.
- Every screen has a scene and a headless snapshot that was actually viewed. Crop it and scan for
  text reaching or crossing the right edge; unwrapped text passes `cargo check` and tests.
- A coarse `rt.frame(60.0)` polls at every timer deadline inside that step, so a background
  result can land in an extra poll. Advance to exactly the deadline and assert before the next
  frame.
- Testing must not leave junk behind: delete the snapshots, strips, `--tree` dumps, logs and
  scratch dirs you produced.

## Compatibility

This app is pre-release and personal: no build has been used by anyone else. A code change must
not keep earlier development data working. Change the `prefs.json` / `quotes.json` shape and
delete the old path and its tests; do not add a migration, a legacy decoder, a `serde(default)`
for a newly required preference, or a second format. Old development data is expected to fail
and be reset.

- **`rune-kit` gates sortable behind a feature now.** `SortableState`, `SortableList`,
  `SortableItem`/`SortableLabel`/`SortableMove`/`SortableKeyboardMode` and
  `watch_scroll_viewport` are `rune_kit_core::sortable` re-exports behind `sortable`, and
  `rune-kit`'s default features are only `syntax`/`studio` — the dependency carries
  `features = ["sortable"]`, which also restores the `rune_kit::sortable` module path.
- **`El::key` takes `IntoMemoKey`, not `Into<String>`.** A helper with an
  `impl Into<String>` key parameter must bind `let key: String = key.into();` before
  `.key(key)`.
- **`DialogMetrics` is a plain literal, so new fields break it.** `fill`, `border_width`,
  `border_color` and `close_button_size` were added; `theme::kit` names all of them
  (`None`/`0.0`) to keep the panel borderless. Verified at upstream `65c9bae`.

## Pins

- `rune` and `rune-kit` are path dependencies on the sibling checkout `../rune` (`D:\web\rune`
  here), the patched crates under `vendor/`. No `rev`, no `version` requirement, never two
  sources for one Rune crate.
- The relative path is the whole pin and it is not reproducible: `Cargo.lock` records a path
  package without a source. Quote `git -C ../rune rev-parse --short HEAD` when recording what a
  result was tested against.
- Keep the `[patch.crates-io]` entries identical to `../rune/Cargo.toml`'s own list; Cargo does
  not inherit a dependency's patches.
- Never hand-edit `Cargo.lock`; a path change updates the Rune entries on the next cargo run.
- A suspected framework bug is checked against the current `../rune` head first, then solved in
  app code and discussed with the user per **Rune framework is read-only** — never by editing
  `../rune`. Never add private patches for Rune's forks.
- `.github/workflows/ci.yml` checks out this repo beside `anomalyco/rune` (`dev`) and runs
  `cargo check --locked --all-targets` and `cargo test --locked` on Linux, macOS and Windows.
  Local builds still run from this checkout with `../rune` in place; after the checkout moves
  run `cargo test --offline` and `cargo check --all-targets --offline`.

## Git

- Commit every finished code change to the local repository (`git add -A && git commit`); do not
  leave work uncommitted.
- Don't commit `target/`, snapshots, videos or logs unless a doc links to them.
- Don't commit secrets, machine paths, session IDs or private links.

## Don't

- Don't modify `../rune` in any way (commits, branches, patches, forks, vendored copies or app
  code), leave `../rune` dirty (the refresh job skips a dirty tree), or patch Rune crates inside
  this repo. A framework issue follows **Rune framework is read-only**: solve it in app code
  first, report it, and discuss upstream feedback with the user.
- Don't render a state the code cannot reach: "updated", "synced" or "ready" must come from the
  real state machine; a scene is a fixture, not proof.
- Don't claim a capability the code does not have (exchange, target, feature); a target with no
  implementation is a gap to wire, not a line in the UI.

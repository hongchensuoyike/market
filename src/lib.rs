#![deny(unsafe_code)]

mod app;
mod coins;
mod exchanges;
mod i18n;
mod icon;
mod model;
mod prefs;
mod scenes;
mod secret;
mod store;
mod sync;
mod theme;
mod ui;
mod view;

#[cfg(test)]
mod tests;

use app::State;
use rune::{App, AppSpec, Tx, WindowOptions};
use scenes::SCENES;
use theme::metrics;

/// Inter for Latin and figures, Noto Sans CJK SC for Chinese, so every target (the iPhone
/// included) draws the same UI instead of depending on system CJK fallbacks.
const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/Inter-Regular.ttf"),
    include_bytes!("../assets/Inter-Medium.ttf"),
    include_bytes!("../assets/Inter-SemiBold.ttf"),
    include_bytes!("../assets/NotoSansCJKsc-Regular.otf"),
];

fn poll(state: &mut State, clock: f64, tx: &mut Tx) -> bool {
    state.tick(clock, tx)
}

fn on_placement(state: &mut State, placement: rune::WindowPlacement, _tx: &mut Tx) -> bool {
    state.remember_placement(placement);
    false
}

pub fn start() {
    // The window, taskbar, Alt+Tab and app-switcher icon, before any window opens.
    icon::install();

    // The window opens at the phone's 390 x 844 plus the 32-point band the app draws itself,
    // and the height then belongs to the user: the width stays pinned at 390 (see `view`).
    // Headless snapshots use the same opening size unless `--size` says otherwise.
    let size = (metrics::PHONE_W, metrics::PHONE_H + metrics::TITLEBAR_H);
    let spec = AppSpec::<State> {
        fonts: FONTS,
        scenes: SCENES,
        poll: Some(poll),
        setup: Some(|state: &mut State, waker: rune::Waker| state.set_wakers(waker)),
        ..AppSpec::new("Market", size, State::default, view::view)
    };

    let saved = prefs::load().window_placement;
    let mut app = App::new(spec)
        .titlebar(rune::Titlebar::new(metrics::TITLEBAR_H).controls(false))
        // The phone's width stays fixed, the window height belongs to the user: the same
        // min/max width pins ordinary dragging, and `view` re-asserts the width after a
        // window-manager snap/tile that bypasses the hint. The height spans from a usable
        // floor to effectively no cap, so the maximize button only ever adds rows.
        .window_options(
            WindowOptions::default()
                .resizable(true)
                .min_size((metrics::PHONE_W, metrics::WINDOW_H_MIN))
                .max_size((metrics::PHONE_W, metrics::WINDOW_H_MAX)),
        )
        .on_placement(on_placement)
        .on_close(|state: &mut State, _tx: &mut Tx| state.close());
    app = match saved {
        Some(frame) => app.window_placement(frame.placement()),
        None => app.centered(),
    };

    let handle = app.handle();
    app.on_ready(move |_| {
        handle.update(|state: &mut State, tx: &mut Tx| {
            state.begin(tx);
            tx.instant();
        });
    })
    .run();
}

// The desktop binary calls `start` from `main`; on Android Rune's Kotlin host loads this crate
// as a `cdylib` and calls it from `JNI_OnLoad` (see `android/AndroidManifest.xml`). The app
// exports that symbol itself instead of `rune::android_main!` so the load also hands the Java VM
// to the credential store, which seals the R2 token with an Android Keystore key. Rune then
// installs its own frame and lifecycle handlers exactly as the macro would have.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android_entry {
    use std::ffi::c_void;

    #[unsafe(no_mangle)]
    pub unsafe extern "system" fn JNI_OnLoad(vm: *mut c_void, _reserved: *mut c_void) -> i32 {
        crate::secret::android_on_load(vm);
        // SAFETY: ART passes a valid `JavaVM*` when it loads this library.
        unsafe { rune::__android::jni_on_load(vm, crate::start) }
    }
}
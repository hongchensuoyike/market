#![deny(unsafe_code)]

mod app;
mod coins;
mod exchanges;
mod i18n;
mod icon;
mod model;
mod prefs;
mod scenes;
mod store;
mod theme;
mod ui;
mod view;

#[cfg(test)]
mod tests;

use app::State;
use rune::{App, AppSpec, Tx, WindowOptions};
use scenes::SCENES;
use theme::metrics;

fn poll(state: &mut State, clock: f64, tx: &mut Tx) -> bool {
    state.tick(clock, tx)
}

pub fn start() {
    // The window, taskbar, Alt+Tab and app-switcher icon, before any window opens.
    icon::install();

    // The window opens at the phone's 390 x 844 plus the 32-point band the app draws itself,
    // and the height then belongs to the user: the width stays pinned at 390 (see `view`).
    // Headless snapshots use the same opening size unless `--size` says otherwise.
    let size = (metrics::PHONE_W, metrics::PHONE_H + metrics::TITLEBAR_H);
    let spec = AppSpec::<State> {
        scenes: SCENES,
        poll: Some(poll),
        setup: Some(|state: &mut State, waker: rune::Waker| state.set_wakers(waker)),
        ..AppSpec::new("Market", size, State::default, view::view)
    };

    let app = App::new(spec)
        .centered()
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
        .on_close(|state: &mut State, _tx: &mut Tx| state.close());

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
// as a `cdylib` and calls it from `JNI_OnLoad`. The macro expands to nothing on every other
// target, so one entry point serves both (see `android/AndroidManifest.xml`).
rune::android_main!(start);
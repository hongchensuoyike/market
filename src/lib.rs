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

fn poll(state: &mut State, clock: f64, tx: &mut Tx) -> bool {
    state.tick(clock, tx)
}

pub fn start() {
    // The window, taskbar, Alt+Tab and app-switcher icon, before any window opens.
    icon::install();

    // The desktop window is the 390 x 844 phone plus the 32-point band the app draws itself.
    // Headless snapshots use the same size, so the band is not clipped above a shorter viewport.
    let size = (390.0, 844.0 + 32.0);
    let spec = AppSpec::<State> {
        scenes: SCENES,
        poll: Some(poll),
        setup: Some(|state: &mut State, waker: rune::Waker| state.set_wakers(waker)),
        ..AppSpec::new("Market", size, State::default, view::view)
    };

    let app = App::new(spec)
        .centered()
        .fit_content_height()
        .titlebar(rune::Titlebar::new(32.0).controls(false))
        .window_options(
            WindowOptions::default()
                .min_size((390.0, 844.0 + 32.0))
                .resizable(false),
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
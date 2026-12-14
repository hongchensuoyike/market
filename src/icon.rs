//! The app's own icon on the desktop targets: the window's title bar, the taskbar, Alt+Tab and
//! the app switcher.
//!
//! The art is bundled in the binary (`assets/app-icon/`), so nothing is read from disk at run
//! time; `scripts/make-app-icon.ps1` regenerates it from `app-icon.svg`. Windows builds embed the
//! same art as the executable's icon resource (`build.rs`), which Explorer shows for the file and
//! which the window loads without decoding a PNG. Android's launcher icon is the adaptive icon in
//! `android/res` (background, foreground and monochrome vector layers), iOS's comes from the app
//! bundle.

/// Points the app at its icon. Call it before `run`; a headless run sets nothing.
#[cfg(any(
    target_os = "windows",
    target_os = "macos",
    all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android")))
))]
pub fn install() {
    #[cfg(all(windows, app_icon_resource))]
    rune::set_app_icon_resource(1);

    #[cfg(not(all(windows, app_icon_resource)))]
    {
        // The 256 px render is the size Windows and Linux ask for, the Dock's 128 pt slot at 2x.
        let _ = rune::set_app_icon(include_bytes!("../assets/app-icon/app-icon-256.png").to_vec());
    }
}

/// Phone targets (and any future one) carry the icon in their own bundle: the launcher or app
/// icon is not the window's business.
#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android")))
)))]
pub fn install() {}

//! Preferences: locale, appearance, refresh, row geometry and async saving of `prefs.json`.

use super::*;

impl State {
    pub fn locale_choice(&self) -> usize {
        if self.prefs.locale.is_empty() {
            0
        } else {
            i18n::find_locale(&self.prefs.locale).map_or(0, |index| index + 1)
        }
    }

    pub fn set_locale_choice(&mut self, choice: usize) {
        match choice {
            0 => {
                self.prefs.locale.clear();
                i18n::set_locale(i18n::system_locale());
            }
            1 => {
                self.prefs.locale = "en".into();
                i18n::set_locale(0);
            }
            _ => {
                self.prefs.locale = "zh-CN".into();
                i18n::set_locale(1);
            }
        }
        self.persist();
    }

    pub fn set_appearance(&mut self, index: usize) {
        self.prefs.appearance = Appearance::from_index(index);
        self.persist();
    }

    pub fn set_up_down(&mut self, index: usize) {
        self.prefs.up_down = UpDown::from_index(index);
        self.persist();
    }

    pub fn set_refresh(&mut self, index: usize) {
        self.prefs.refresh_secs = REFRESH_CHOICES
            .get(index)
            .copied()
            .unwrap_or(10);
        self.next_refresh = 0.0;
        self.persist();
    }

    /// Bar and row geometry is plain UI preference: no secret, saved with the rest.
    /// Values are clamped here as well as on load.
    pub fn row_h(&self) -> f32 {
        self.prefs.row_h as f32
    }

    pub fn bottom_bar_h(&self) -> f32 {
        self.prefs.bottom_bar_h as f32
    }

    pub fn bottom_content_y(&self) -> f32 {
        self.prefs.bottom_content_y as f32
    }

    pub fn phone_top_inset(&self) -> f32 {
        self.prefs.phone_top_pad as f32
    }

    pub fn set_row_h(&mut self, px: i32) {
        self.prefs.row_h = px.clamp(prefs::ROW_H_MIN, prefs::ROW_H_MAX);
        self.persist();
    }

    pub fn set_bottom_bar_h(&mut self, px: i32) {
        self.prefs.bottom_bar_h = px.clamp(prefs::BOTTOM_BAR_H_MIN, prefs::BOTTOM_BAR_H_MAX);
        self.persist();
    }

    pub fn set_bottom_content_y(&mut self, px: i32) {
        self.prefs.bottom_content_y =
            px.clamp(prefs::BOTTOM_CONTENT_Y_MIN, prefs::BOTTOM_CONTENT_Y_MAX);
        self.persist();
    }

    pub fn set_phone_top_pad(&mut self, px: i32) {
        self.prefs.phone_top_pad = px.clamp(prefs::PHONE_TOP_PAD_MIN, prefs::PHONE_TOP_PAD_MAX);
        self.persist();
    }

    /// Remember the desktop window's last frame so the next launch reopens there.
    pub fn remember_placement(&mut self, placement: rune::WindowPlacement) {
        self.prefs.window_placement = Some(prefs::WindowFrame::from_placement(placement));
        self.persist();
    }

    pub fn is_dark(&self, system_dark: bool) -> bool {
        self.prefs.appearance.dark(system_dark)
    }

    pub fn up_color(&self) -> bool {
        matches!(self.prefs.up_down, UpDown::RedUp)
    }

    pub(super) fn persist(&mut self) {
        self.prefs.watched = self.watched.clone();
        if self.is_scene {
            return;
        }
        // Rapid toggles queue several small writes; only the newest one may land.
        static LATEST: AtomicU64 = AtomicU64::new(0);
        let seq = LATEST.fetch_add(1, Ordering::Relaxed) + 1;
        let prefs = self.prefs.clone();
        let _ = rune::task::spawn("market-prefs", move || {
            if LATEST.load(Ordering::Relaxed) == seq {
                let _ = prefs::save(&prefs);
            }
        });
    }

    pub(super) fn persist_now(&mut self) {
        self.prefs.watched = self.watched.clone();
        if self.is_scene {
            return;
        }
        let _ = prefs::save(&self.prefs);
    }
}

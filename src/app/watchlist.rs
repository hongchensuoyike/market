//! Watchlist rows: add, remove, clear and reorder. Every mutation persists and uploads.

use super::*;

impl State {
    /// Add a search hit. The sheet stays open so several pairs can be added in a row; the
    /// row flips to "added" from the watchlist itself.
    pub fn add_hit(&mut self, hit: SearchHit) {
        self.add(hit.watched());
    }

    /// Add a row. The new row goes to the end of the watchlist.
    pub fn add(&mut self, row: Watched) {
        let key = row.key();
        if self.watched.iter().any(|watched| watched.key() == key) {
            return;
        }
        self.watched.push(row);
        self.persist();
        self.watchlist_changed();
    }

    pub fn is_watched(&self, key: &str) -> bool {
        self.watched.iter().any(|row| row.key() == key)
    }

    pub fn is_added(&self, hit: &SearchHit) -> bool {
        self.is_watched(&hit.key())
    }

    /// Move the row at `from` into slot `to` (the destination index after the row has been
    /// taken out), saving the new order. This is the one path the pointer drag, the keyboard
    /// reorder and the Ctrl+arrow path all use.
    pub fn move_watched(&mut self, from: usize, to: usize) -> bool {
        let len = self.watched.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        let row = self.watched.remove(from);
        self.watched.insert(to, row);
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.persist();
        self.watchlist_changed();
        true
    }

    /// Move one row one slot up or down. The keyboard and assistive-technology path for the
    /// plain list.
    pub fn move_row(&mut self, key: &str, delta: isize) -> bool {
        let Some(index) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        let len = self.watched.len();
        let target = (index as isize + delta).clamp(0, len as isize - 1) as usize;
        self.move_watched(index, target)
    }

    /// Move a row straight to the top of the watchlist.
    pub fn move_row_to_top(&mut self, key: &str) -> bool {
        let Some(index) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        self.move_watched(index, 0)
    }

    /// Move a row straight to the bottom of the watchlist.
    pub fn move_row_to_bottom(&mut self, key: &str) -> bool {
        let Some(index) = self.watched.iter().position(|row| row.key() == key) else {
            return false;
        };
        let last = self.watched.len().saturating_sub(1);
        self.move_watched(index, last)
    }

    pub fn remove(&mut self, key: &str) {
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.watched.retain(|row| row.key() != key);
        self.quotes.remove(key);
        if self.watched.is_empty() {
            self.feed = FeedState::Idle;
            // Nothing left to edit: a mode with no rows would offer dead buttons.
            self.mode = ListMode::None;
        }
        self.next_refresh = 0.0;
        self.persist();
        self.watchlist_changed();
    }

    pub fn clear_watchlist(&mut self) {
        self.mode = ListMode::None;
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.watched.clear();
        self.quotes.clear();
        self.feed = FeedState::Idle;
        self.clear_confirm = false;
        self.next_refresh = 0.0;
        self.persist();
        self.watchlist_changed();
    }
}

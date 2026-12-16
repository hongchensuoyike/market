//! The search page's state: typing starts a query, the answer fills the hits.

use super::*;

impl State {
    /// Seed a scene's query; the scene sets its own phase and hits, so no search starts.
    pub fn set_scene_query(&mut self, text: &str) {
        self.query = TextEdit::new(text);
    }

    pub fn query_changed(&mut self) {
        let query = self.query.text.trim().to_string();
        if query.is_empty() {
            self.hits.clear();
            self.search_errors.clear();
            self.search_phase = SearchPhase::Idle;
            return;
        }
        self.search_phase = SearchPhase::Loading;
        // A scene may still be driven by a real window (`--scene`); it must stay offline.
        if self.is_scene {
            return;
        }
        let registry = self.registry.clone();
        self.search_job
            .request(query, move |query| registry.search(&query));
    }

    pub(super) fn apply_search(&mut self, outcome: SearchOutcome) {
        if self.query.text.trim().is_empty() {
            return;
        }
        self.hits = outcome.hits;
        self.search_errors = outcome.errors;
        self.search_phase = if self.hits.is_empty() && !self.search_errors.is_empty() {
            SearchPhase::Failed
        } else {
            SearchPhase::Ready
        };
    }
}

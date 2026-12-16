//! R2 sync state: the connect/forget actions, the periodic check and the answer that lands.
//! See `crate::sync` for who writes, who reads, and which upload wins.

use super::*;

impl State {
    /// Connect the form: check the three fields, then let R2 answer. The token is only kept when
    /// the round trip succeeds and the platform's store takes it, so a wrong key never replaces a
    /// working one and a token this device cannot keep is never shown as saved.
    pub fn connect_r2(&mut self) {
        if matches!(self.sync_phase, SyncPhase::Busy(_)) {
            return;
        }
        let config = R2Config {
            account: self.sync_form.account.text.clone(),
            access_key: self.sync_form.access_key.text.clone(),
            secret: self.sync_form.secret.text.clone(),
            rev: String::new(),
            dirty: false,
        }
        .tidy();
        if !config.is_complete() {
            self.sync_error = Some(R2Error::Fields);
            return;
        }
        self.sync_error = None;
        if self.is_scene {
            return;
        }
        self.start_sync(SyncOp::Connect, config);
    }

    /// Drop the credentials and show the form again. The object stays on R2: other devices
    /// still read it, and refilling the form adopts it back.
    pub fn forget_r2(&mut self) {
        self.sync_job.cancel();
        self.r2 = None;
        self.sync_phase = SyncPhase::Off;
        self.sync_error = None;
        self.sync_dirty = false;
        self.sync_form = R2Form::default();
        if self.is_scene {
            return;
        }
        // The delete takes the newest slot: a save still queued from a change cannot bring the
        // file back after this. The store is a blocking call, so it runs off the UI thread.
        let seq = sync::claim_save();
        let _ = rune::task::spawn("market-r2-forget", move || {
            let _ = sync::forget(seq);
        });
    }

    /// Queue one R2 job. A newer job supersedes the one running, and an upload that has been
    /// superseded does not write, so an old body never lands after a newer one.
    fn start_sync(&mut self, op: SyncOp, config: R2Config) {
        let rows = self.watched.clone();
        let seq = match op {
            SyncOp::Push => sync::claim_push(),
            SyncOp::Connect | SyncOp::Read => 0,
        };
        self.sync_phase = SyncPhase::Busy(op);
        self.sync_job.request(op, move |op| sync::run(op, config, rows, seq));
    }

    /// The periodic check, on the app's clock: a read normally, an upload while one failed.
    pub(super) fn schedule_sync(&mut self, clock: f64, tx: &mut Tx) {
        if self.is_scene || self.r2.is_none() || matches!(self.sync_phase, SyncPhase::Busy(_)) {
            return;
        }
        if clock < self.sync_next {
            tx.wake_at(self.sync_next);
            return;
        }
        let Some(config) = self.r2.clone() else {
            return;
        };
        let op = if self.sync_dirty {
            SyncOp::Push
        } else {
            SyncOp::Read
        };
        self.start_sync(op, config);
    }

    /// Land an R2 answer: on a success the credentials are saved and the remote revision wins;
    /// on a failure the card keeps its place and the next tick tries again.
    pub(super) fn apply_sync(&mut self, outcome: SyncOutcome, clock: f64, tx: &mut Tx) -> bool {
        let configured = self.r2.is_some();
        self.sync_phase = if configured {
            SyncPhase::Idle
        } else {
            SyncPhase::Off
        };
        self.sync_next = clock + sync::PERIOD;
        match outcome.result {
            // Superseded by a newer upload: nothing was written, so nothing changes here.
            Ok(None) => false,
            Ok(Some(remote)) => {
                let mut config = outcome.config;
                // An upload is this device's own list; a read — the periodic one, or the one a
                // connect starts — that found another revision is the other device's, and it
                // replaces the local one.
                if matches!(outcome.op, SyncOp::Read | SyncOp::Connect)
                    && self.r2.as_ref().map(|saved| saved.rev.as_str())
                        != Some(remote.rev.as_str())
                {
                    self.adopt_remote(remote.rows);
                }
                config.rev = remote.rev;
                config.dirty = false;
                self.sync_error = None;
                self.sync_dirty = false;
                self.r2 = Some(config);
                // A connect began with nothing saved, so it set the phase to Off; something is
                // saved now, and the card is idle until the next check.
                self.sync_phase = SyncPhase::Idle;
                // The token is in the platform's store now; the form must not keep a second copy
                // of the secret.
                self.sync_form = R2Form::default();
                self.save_r2();
                tx.instant();
                true
            }
            Err(error) => {
                self.sync_error = Some(error);
                true
            }
        }
    }

    /// Replace the local list with the one R2 holds. The revision already matched the object
    /// when this runs, so no upload follows: this device has nothing to say yet.
    pub fn adopt_remote(&mut self, mut rows: Vec<Watched>) {
        prefs::sanitize_watched(&mut rows);
        if rows == self.watched {
            return;
        }
        self.watched = rows;
        self.prefs.watched = self.watched.clone();
        self.quotes
            .retain(|key, _| self.watched.iter().any(|row| row.key() == *key));
        // An edit mode or a lifted row belongs to the list that is gone.
        self.mode = ListMode::None;
        self.sortable = SortableState::default();
        self.sortable_version = self.sortable_version.wrapping_add(1);
        self.next_refresh = 0.0;
        self.persist();
    }

    /// A local list change is uploaded at once when a token is saved. Without one it only
    /// waits in the prefs file: there is nowhere to send it.
    pub(super) fn watchlist_changed(&mut self) {
        let Some(mut config) = self.r2.clone() else {
            return;
        };
        // The flag goes to disk with the token: an upload that fails, or an app that closes
        // mid-change, is retried before the next run's first read.
        self.sync_dirty = true;
        config.dirty = true;
        self.r2 = Some(config.clone());
        self.save_r2();
        if self.is_scene {
            return;
        }
        self.start_sync(SyncOp::Push, config);
    }

    /// Write `r2.json` off the UI thread. A burst of changes queues several small writes;
    /// only the newest one may land.
    fn save_r2(&mut self) {
        if self.is_scene {
            return;
        }
        let Some(config) = self.r2.clone() else {
            return;
        };
        let seq = sync::claim_save();
        let _ = rune::task::spawn("market-r2", move || {
            let _ = sync::save(&config, seq);
        });
    }
}

//! The K-line modal's state: opening, switching interval, hovering and landing a request.

use super::*;

impl State {
    /// Open the K-line modal on a row with the last chosen interval.
    pub fn open_chart(&mut self, row: Watched) {
        // An edit mode owns the row: a press is a drag or a delete, never the K-line modal.
        if self.mode != ListMode::None {
            return;
        }
        self.chart = Some(ChartState {
            row,
            interval: self.prefs.chart_interval,
            phase: ChartPhase::Loading,
            candles: Vec::new(),
            hover: None,
            plot_w: 0.0,
        });
        self.start_chart();
    }

    /// Point the header's fields and the date at one candle while the pointer is over the
    /// plot, or back at the newest one when it leaves.
    pub fn hover_chart(&mut self, index: Option<usize>) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        let index = index.filter(|i| *i < chart.candles.len());
        if chart.hover == index {
            return;
        }
        chart.hover = index;
    }

    /// Record the plot's laid-out width. Called by the plot itself, only when it changes.
    pub fn measure_chart(&mut self, width: f32) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        if (chart.plot_w - width).abs() < 0.5 {
            return;
        }
        chart.plot_w = width;
    }

    pub fn close_chart(&mut self) {
        self.chart = None;
        self.chart_job.cancel();
    }

    pub fn set_chart_interval(&mut self, index: usize) {
        let interval = Interval::from_index(index);
        let Some(chart) = &mut self.chart else {
            return;
        };
        if chart.interval == interval {
            return;
        }
        chart.interval = interval;
        chart.candles.clear();
        chart.hover = None;
        chart.phase = ChartPhase::Loading;
        self.prefs.chart_interval = interval;
        self.persist();
        self.start_chart();
    }

    pub fn reload_chart(&mut self) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        chart.phase = ChartPhase::Loading;
        self.start_chart();
    }

    fn start_chart(&mut self) {
        let Some(chart) = &self.chart else {
            return;
        };
        // Scenes draw seeded candles; they never touch the network.
        if self.is_scene {
            return;
        }
        let key = chart.row.key();
        let interval = chart.interval;
        let row = chart.row.clone();
        let registry = self.registry.clone();
        self.chart_job.request((), move |_| ChartOutcome {
            key,
            interval,
            result: registry.candles(row.exchange, &row.symbol, interval, CHART_BARS),
        });
    }

    /// Land a candle request, but only when the modal is still on the pair and interval that
    /// asked for it. Returns whether anything visible changed.
    pub(super) fn apply_chart(&mut self, outcome: ChartOutcome) -> bool {
        let Some(chart) = &mut self.chart else {
            return false;
        };
        if chart.row.key() != outcome.key || chart.interval != outcome.interval {
            return false;
        }
        match outcome.result {
            Ok(candles) if !candles.is_empty() => {
                chart.candles = candles;
                chart.hover = None;
                chart.phase = ChartPhase::Ready;
            }
            Ok(_) => chart.phase = ChartPhase::Failed(FetchError::Parse),
            Err(error) => chart.phase = ChartPhase::Failed(error),
        }
        true
    }
}

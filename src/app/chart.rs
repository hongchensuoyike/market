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
            view: ChartView::Single,
            phase: ChartPhase::Loading,
            candles: Vec::new(),
            benchmark: Vec::new(),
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
        chart.benchmark.clear();
        chart.hover = None;
        chart.phase = ChartPhase::Loading;
        self.prefs.chart_interval = interval;
        self.persist();
        self.start_chart();
    }

    /// Flip the modal between the pair alone and the stacked BTC comparison. The same button
    /// pressed again returns to the single chart. One request fetches both series together so
    /// a compare view never shows half a new interval.
    pub fn toggle_chart_compare(&mut self) {
        let Some(chart) = &mut self.chart else {
            return;
        };
        if !chart.row.can_compare() {
            return;
        }
        chart.view = match chart.view {
            ChartView::Single => ChartView::Compare,
            ChartView::Compare => ChartView::Single,
        };
        chart.candles.clear();
        chart.benchmark.clear();
        chart.hover = None;
        chart.phase = ChartPhase::Loading;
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
        let view = chart.view;
        let row = chart.row.clone();
        let registry = self.registry.clone();
        self.chart_job.request((), move |_| ChartOutcome {
            key,
            interval,
            view,
            result: fetch_chart(&registry, &row, interval, view),
        });
    }

    /// Land a candle request, but only when the modal is still on the pair, interval and view
    /// that asked for it. Returns whether anything visible changed.
    pub(super) fn apply_chart(&mut self, outcome: ChartOutcome) -> bool {
        let Some(chart) = &mut self.chart else {
            return false;
        };
        if chart.row.key() != outcome.key
            || chart.interval != outcome.interval
            || chart.view != outcome.view
        {
            return false;
        }
        match outcome.result {
            Ok(data) if !data.candles.is_empty() => {
                let benchmark = match chart.view {
                    ChartView::Single => Vec::new(),
                    ChartView::Compare => match data.benchmark {
                        Some(btc) if !btc.is_empty() => align_benchmark(&data.candles, &btc),
                        _ => {
                            chart.benchmark.clear();
                            chart.phase = ChartPhase::Failed(FetchError::Parse);
                            return true;
                        }
                    },
                };
                chart.candles = data.candles;
                chart.benchmark = benchmark;
                chart.hover = None;
                chart.phase = ChartPhase::Ready;
            }
            Ok(_) => chart.phase = ChartPhase::Failed(FetchError::Parse),
            Err(error) => chart.phase = ChartPhase::Failed(error),
        }
        true
    }
}

/// One chart request on a worker: the pair's candles, plus BTC/USDT from the same exchange
/// when the compare view asked for both.
fn fetch_chart(
    registry: &Registry,
    row: &Watched,
    interval: Interval,
    view: ChartView,
) -> Result<ChartData, FetchError> {
    let candles = registry.candles(row.exchange, &row.symbol, interval, CHART_BARS)?;
    let benchmark = match (view, row.btc_benchmark()) {
        (ChartView::Compare, Some(btc)) => Some(registry.candles(
            btc.exchange,
            &btc.symbol,
            interval,
            CHART_BARS,
        )?),
        (ChartView::Compare, None) => return Err(FetchError::Parse),
        (ChartView::Single, _) => None,
    };
    Ok(ChartData {
        candles,
        benchmark,
    })
}

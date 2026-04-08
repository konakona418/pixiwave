use crate::config::RuntimeConfig;
use crate::wave::WaveDb;

pub struct App {
    pub db: WaveDb,
    pub config: RuntimeConfig,
    pub selected_signal: usize,
    pub time_start: u64,
    pub time_per_col: u64,
    pub should_quit: bool,
    pub status_message: String,
    pub show_help: bool,
    signal_visible: Vec<bool>,
}

impl App {
    pub fn new(db: WaveDb, status_message: String, config: RuntimeConfig) -> Self {
        let mut config = config;
        if let Some(ticks) = max_ticks_for_100_seconds(&db.timescale) {
            config.max_time_ticks = ticks.max(1);
        }

        let total = db.signals.len();
        Self {
            db,
            show_help: config.show_help_on_start,
            config,
            selected_signal: 0,
            time_start: 0,
            time_per_col: 1,
            should_quit: false,
            status_message,
            signal_visible: vec![true; total],
        }
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    pub fn select_next(&mut self) {
        if self.db.signals.is_empty() {
            return;
        }
        self.selected_signal = (self.selected_signal + 1) % self.db.signals.len();
    }

    pub fn select_previous(&mut self) {
        if self.db.signals.is_empty() {
            return;
        }
        if self.selected_signal == 0 {
            self.selected_signal = self.db.signals.len().saturating_sub(1);
        } else {
            self.selected_signal = self.selected_signal.saturating_sub(1);
        }
    }

    pub fn toggle_selected_visibility(&mut self) {
        if self.db.signals.is_empty() {
            return;
        }

        let selected = self.selected_signal;
        if let Some(v) = self.signal_visible.get_mut(selected) {
            *v = !*v;
            self.status_message = if *v {
                format!("visible: {}", self.selected_signal_name())
            } else {
                format!("hidden: {}", self.selected_signal_name())
            };
        }
    }

    pub fn toggle_all_visibility(&mut self) {
        if self.signal_visible.is_empty() {
            return;
        }

        let all_visible = self.signal_visible.iter().all(|v| *v);
        let next = !all_visible;
        for v in &mut self.signal_visible {
            *v = next;
        }
        self.status_message = if next {
            "all signals visible".to_string()
        } else {
            "all signals hidden".to_string()
        };
    }

    pub fn pan_left(&mut self) {
        let amount = self
            .time_per_col
            .saturating_mul(u64::from(self.config.pan_step_cols));
        self.time_start = self.time_start.saturating_sub(amount);
        self.clamp_time_window();
    }

    pub fn pan_right(&mut self) {
        let amount = self
            .time_per_col
            .saturating_mul(u64::from(self.config.pan_step_cols));
        self.time_start = self.time_start.saturating_add(amount);
        let max_end = self.db.end_time.min(self.config.max_time_ticks);
        let max_start = max_end.saturating_sub(self.time_per_col);
        if self.time_start > max_start {
            self.time_start = max_start;
        }
        self.clamp_time_window();
    }

    pub fn zoom_in(&mut self) {
        self.time_per_col = self.time_per_col.max(1) / 2;
        if self.time_per_col == 0 {
            self.time_per_col = 1;
        }
        self.clamp_time_window();
    }

    pub fn zoom_out(&mut self) {
        self.time_per_col = self
            .time_per_col
            .saturating_mul(self.config.zoom_factor)
            .max(1);
        if self.time_per_col > self.config.max_time_ticks {
            self.time_per_col = self.config.max_time_ticks;
        }
        self.clamp_time_window();
    }

    pub fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    pub fn selected_signal_name(&self) -> &str {
        self.db
            .signals
            .get(self.selected_signal)
            .map(|signal| signal.name.as_str())
            .unwrap_or("<none>")
    }

    pub fn is_signal_visible(&self, index: usize) -> bool {
        self.signal_visible.get(index).copied().unwrap_or(false)
    }

    pub fn visible_signal_indices_window(&self, max_rows: usize) -> Vec<usize> {
        let visible: Vec<usize> = self
            .signal_visible
            .iter()
            .enumerate()
            .filter_map(|(idx, visible)| if *visible { Some(idx) } else { None })
            .collect();

        if visible.is_empty() {
            return Vec::new();
        }

        let rows = max_rows.max(1).min(visible.len());
        let anchor = visible
            .iter()
            .position(|idx| *idx >= self.selected_signal)
            .unwrap_or_else(|| visible.len().saturating_sub(1));

        let half = rows / 2;
        let mut start = anchor.saturating_sub(half);
        if start + rows > visible.len() {
            start = visible.len().saturating_sub(rows);
        }
        visible[start..start + rows].to_vec()
    }

    fn clamp_time_window(&mut self) {
        if self.time_per_col == 0 {
            self.time_per_col = 1;
        }

        if self.time_per_col > self.config.max_time_ticks {
            self.time_per_col = self.config.max_time_ticks;
        }

        let max_end = self.db.end_time.min(self.config.max_time_ticks);
        if self.time_start > max_end {
            self.time_start = max_end;
        }

        let max_start = max_end.saturating_sub(self.time_per_col);
        if self.time_start > max_start {
            self.time_start = max_start;
        }
    }
}

fn max_ticks_for_100_seconds(timescale: &str) -> Option<u64> {
    let seconds_per_tick = seconds_per_tick(timescale)?;
    if seconds_per_tick <= 0.0 || !seconds_per_tick.is_finite() {
        return None;
    }

    let ticks = (100.0 / seconds_per_tick).floor();
    if !ticks.is_finite() || ticks <= 0.0 {
        return Some(1);
    }

    if ticks >= (u64::MAX as f64) {
        return Some(u64::MAX);
    }

    Some(ticks as u64)
}

fn seconds_per_tick(timescale: &str) -> Option<f64> {
    let normalized = timescale.trim().to_ascii_lowercase().replace(' ', "");
    if normalized.is_empty() {
        return None;
    }

    let split_at = normalized
        .find(|ch: char| ch.is_ascii_alphabetic() || ch == 'µ')
        .unwrap_or(normalized.len());
    let (amount_str, unit_str) = normalized.split_at(split_at);

    let amount = if amount_str.is_empty() {
        1.0
    } else {
        amount_str.parse::<f64>().ok()?
    };

    let unit_seconds = match unit_str {
        "fs" => 1e-15,
        "ps" => 1e-12,
        "ns" => 1e-9,
        "us" | "µs" => 1e-6,
        "ms" => 1e-3,
        "s" => 1.0,
        _ => return None,
    };

    Some(amount * unit_seconds)
}

#[cfg(test)]
mod tests {
    use super::App;
    use crate::{config::RuntimeConfig, wave::WaveDb};

    fn db_with_timescale(timescale: &str, end_time: u64) -> WaveDb {
        WaveDb {
            source: "test".to_string(),
            timescale: timescale.to_string(),
            signals: Vec::new(),
            end_time,
        }
    }

    #[test]
    fn derives_max_time_ticks_for_1ms_timescale() {
        let app = App::new(
            db_with_timescale("1ms", 1_000_000_000),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        assert_eq!(app.config.max_time_ticks, 100_000);
    }

    #[test]
    fn derives_max_time_ticks_for_10ns_timescale() {
        let app = App::new(
            db_with_timescale("10ns", 1_000_000_000),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        assert_eq!(app.config.max_time_ticks, 10_000_000_000);
    }

    #[test]
    fn keeps_config_value_when_timescale_invalid() {
        let mut cfg = RuntimeConfig::default();
        cfg.max_time_ticks = 123_456;
        let app = App::new(
            db_with_timescale("weird", 1_000_000_000),
            "test".to_string(),
            cfg,
        );

        assert_eq!(app.config.max_time_ticks, 123_456);
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub poll_ms: u64,
    pub pan_step_cols: u16,
    pub zoom_factor: u64,
    pub max_time_ticks: u64,
    pub show_help_on_start: bool,
    pub ui: UiConfig,
}

#[derive(Debug, Clone)]
pub struct UiConfig {
    pub status_height: u16,
    pub left_panel_width: u16,
    pub ruler_height: u16,
    pub value_col_width: u16,
    pub name_col_min: u16,
    pub name_col_max: u16,
    pub wave_col_min: u16,
    pub per_signal_rows: usize,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            poll_ms: 80,
            pan_step_cols: 10,
            zoom_factor: 2,
            max_time_ticks: 1_000_000_000_000,
            show_help_on_start: false,
            ui: UiConfig::default(),
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            status_height: 3,
            left_panel_width: 36,
            ruler_height: 2,
            value_col_width: 12,
            name_col_min: 10,
            name_col_max: 28,
            wave_col_min: 8,
            per_signal_rows: 2,
        }
    }
}

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::config::RuntimeConfig;
use crate::wave::WaveDb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneFocus {
    Signals,
    Waveform,
}

#[derive(Debug, Clone)]
pub struct SignalTreeEntry {
    pub node_index: usize,
    pub depth: usize,
    pub label: String,
    pub is_scope: bool,
    pub expanded: bool,
    pub signal_index: Option<usize>,
}

#[derive(Debug, Clone)]
struct SignalTreeNode {
    label: String,
    children: Vec<usize>,
    signal_index: Option<usize>,
}

pub struct App {
    pub db: WaveDb,
    pub config: RuntimeConfig,
    pub selected_signal: usize,
    pub time_start: u64,
    pub time_per_col: u64,
    pub should_quit: bool,
    pub status_message: String,
    pub show_help: bool,
    pub focus: PaneFocus,
    signal_visible: Vec<bool>,
    tree_nodes: Vec<SignalTreeNode>,
    collapsed_scopes: HashSet<usize>,
    left_selected_row: usize,
    left_scroll: usize,
    right_scroll: usize,
}

impl App {
    pub fn new(db: WaveDb, status_message: String, config: RuntimeConfig) -> Self {
        let mut config = config;
        if let Some(ticks) = max_ticks_for_100_seconds(&db.timescale) {
            config.max_time_ticks = ticks.max(1);
        }

        let tree_nodes = build_signal_tree(&db);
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
            focus: PaneFocus::Signals,
            signal_visible: vec![true; total],
            tree_nodes,
            collapsed_scopes: HashSet::new(),
            left_selected_row: 0,
            left_scroll: 0,
            right_scroll: 0,
        }
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            PaneFocus::Signals => PaneFocus::Waveform,
            PaneFocus::Waveform => PaneFocus::Signals,
        };
        self.status_message = match self.focus {
            PaneFocus::Signals => "focus: signals tree".to_string(),
            PaneFocus::Waveform => "focus: waveform pane".to_string(),
        };
    }

    pub fn move_up(&mut self) {
        match self.focus {
            PaneFocus::Signals => self.move_tree_up(),
            PaneFocus::Waveform => self.move_wave_up(),
        }
    }

    pub fn move_down(&mut self) {
        match self.focus {
            PaneFocus::Signals => self.move_tree_down(),
            PaneFocus::Waveform => self.move_wave_down(),
        }
    }

    pub fn action_left(&mut self) {
        self.pan_left();
    }

    pub fn action_right(&mut self) {
        self.pan_right();
    }

    pub fn enter_action(&mut self) {
        if self.focus != PaneFocus::Signals {
            return;
        }

        let entries = self.flatten_tree_entries();
        if entries.is_empty() {
            return;
        }

        let current = &entries[self.left_selected_row.min(entries.len().saturating_sub(1))];
        if !current.is_scope {
            return;
        }

        if current.expanded {
            self.collapsed_scopes.insert(current.node_index);
            self.status_message = format!("collapsed: {}", current.label);
        } else {
            self.collapsed_scopes.remove(&current.node_index);
            self.status_message = format!("expanded: {}", current.label);
        }
    }

    pub fn toggle_selected_visibility(&mut self) {
        if self.db.signals.is_empty() {
            return;
        }

        if self.focus == PaneFocus::Signals {
            let entries = self.flatten_tree_entries();
            if entries.is_empty() {
                return;
            }

            let current = &entries[self.left_selected_row.min(entries.len().saturating_sub(1))];
            if current.is_scope {
                let mut group_signals = Vec::new();
                self.collect_descendant_signal_indices(current.node_index, &mut group_signals);
                if group_signals.is_empty() {
                    return;
                }

                let has_any_visible = group_signals
                    .iter()
                    .any(|idx| self.signal_visible.get(*idx).copied().unwrap_or(false));
                let next_visible = !has_any_visible;

                for idx in group_signals {
                    if let Some(v) = self.signal_visible.get_mut(idx) {
                        *v = next_visible;
                    }
                }

                self.status_message = if next_visible {
                    format!("group visible: {}", current.label)
                } else {
                    format!("group hidden: {}", current.label)
                };
                return;
            }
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

    pub fn signal_tree_window(&mut self, max_rows: usize) -> (Vec<SignalTreeEntry>, Option<usize>) {
        let entries = self.flatten_tree_entries();
        if entries.is_empty() {
            self.left_selected_row = 0;
            self.left_scroll = 0;
            return (Vec::new(), None);
        }

        self.left_selected_row = self.left_selected_row.min(entries.len().saturating_sub(1));
        if self.focus == PaneFocus::Signals {
            self.select_signal_from_tree_entry(&entries[self.left_selected_row]);
        }

        let rows = max_rows.max(1).min(entries.len());
        self.left_scroll = self.left_scroll.min(entries.len().saturating_sub(rows));
        if self.left_selected_row < self.left_scroll {
            self.left_scroll = self.left_selected_row;
        }
        if self.left_selected_row >= self.left_scroll + rows {
            self.left_scroll = self.left_selected_row + 1 - rows;
        }

        let window = entries[self.left_scroll..self.left_scroll + rows].to_vec();
        (window, Some(self.left_selected_row - self.left_scroll))
    }

    pub fn waveform_window(&mut self, max_rows: usize) -> Vec<usize> {
        let visible = self.visible_signal_indices_all();
        if visible.is_empty() {
            self.right_scroll = 0;
            return Vec::new();
        }

        let rows = max_rows.max(1).min(visible.len());
        let anchor_pos = visible
            .iter()
            .position(|idx| *idx == self.selected_signal)
            .or_else(|| visible.iter().position(|idx| *idx >= self.selected_signal))
            .unwrap_or_else(|| visible.len().saturating_sub(1));

        self.right_scroll = self.right_scroll.min(visible.len().saturating_sub(rows));
        if anchor_pos < self.right_scroll {
            self.right_scroll = anchor_pos;
        }
        if anchor_pos >= self.right_scroll + rows {
            self.right_scroll = anchor_pos + 1 - rows;
        }

        visible[self.right_scroll..self.right_scroll + rows].to_vec()
    }

    fn move_tree_up(&mut self) {
        let entries = self.flatten_tree_entries();
        if entries.is_empty() {
            return;
        }
        self.left_selected_row = self.left_selected_row.saturating_sub(1);
        self.select_signal_from_tree_entry(&entries[self.left_selected_row]);
    }

    fn move_tree_down(&mut self) {
        let entries = self.flatten_tree_entries();
        if entries.is_empty() {
            return;
        }
        self.left_selected_row = (self.left_selected_row + 1).min(entries.len().saturating_sub(1));
        self.select_signal_from_tree_entry(&entries[self.left_selected_row]);
    }

    fn move_wave_up(&mut self) {
        let visible = self.visible_signal_indices_all();
        if visible.is_empty() {
            return;
        }

        if let Some(pos) = visible.iter().position(|idx| *idx == self.selected_signal) {
            if pos > 0 {
                self.selected_signal = visible[pos - 1];
            }
        } else {
            self.selected_signal = visible[0];
        }
    }

    fn move_wave_down(&mut self) {
        let visible = self.visible_signal_indices_all();
        if visible.is_empty() {
            return;
        }

        if let Some(pos) = visible.iter().position(|idx| *idx == self.selected_signal) {
            if pos + 1 < visible.len() {
                self.selected_signal = visible[pos + 1];
            }
        } else {
            self.selected_signal = visible[0];
        }
    }

    fn flatten_tree_entries(&self) -> Vec<SignalTreeEntry> {
        let mut entries = Vec::new();
        for child in &self.tree_nodes[0].children {
            self.flatten_node(*child, 0, &mut entries);
        }
        entries
    }

    fn flatten_node(&self, node_index: usize, depth: usize, out: &mut Vec<SignalTreeEntry>) {
        let node = &self.tree_nodes[node_index];
        let is_scope = !node.children.is_empty();
        let expanded = is_scope && !self.collapsed_scopes.contains(&node_index);

        out.push(SignalTreeEntry {
            node_index,
            depth,
            label: node.label.clone(),
            is_scope,
            expanded,
            signal_index: node.signal_index,
        });

        if expanded {
            for child in &node.children {
                self.flatten_node(*child, depth + 1, out);
            }
        }
    }

    fn collect_descendant_signal_indices(&self, node_index: usize, out: &mut Vec<usize>) {
        let node = &self.tree_nodes[node_index];
        if let Some(signal_index) = node.signal_index {
            out.push(signal_index);
        }
        for child in &node.children {
            self.collect_descendant_signal_indices(*child, out);
        }
    }

    fn select_signal_from_tree_entry(&mut self, entry: &SignalTreeEntry) {
        if let Some(signal_index) = entry.signal_index {
            self.selected_signal = signal_index;
        }
    }

    fn visible_signal_indices_all(&self) -> Vec<usize> {
        let mut ordered = Vec::new();
        for child in &self.tree_nodes[0].children {
            self.collect_leaf_signal_indices(*child, &mut ordered);
        }

        ordered
            .into_iter()
            .filter(|idx| self.signal_visible.get(*idx).copied().unwrap_or(false))
            .collect()
    }

    fn collect_leaf_signal_indices(&self, node_index: usize, out: &mut Vec<usize>) {
        let node = &self.tree_nodes[node_index];
        if let Some(signal_index) = node.signal_index {
            out.push(signal_index);
        }
        for child in &node.children {
            self.collect_leaf_signal_indices(*child, out);
        }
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

fn build_signal_tree(db: &WaveDb) -> Vec<SignalTreeNode> {
    let mut nodes = vec![SignalTreeNode {
        label: String::new(),
        children: Vec::new(),
        signal_index: None,
    }];
    let mut child_lookup: HashMap<(usize, String), usize> = HashMap::new();

    for (signal_index, signal) in db.signals.iter().enumerate() {
        let mut parent = 0;
        let parts: Vec<&str> = signal.name.split('.').collect();
        for (part_index, part) in parts.iter().enumerate() {
            let key = (parent, (*part).to_string());
            let node_index = if let Some(existing) = child_lookup.get(&key) {
                *existing
            } else {
                let next = nodes.len();
                nodes.push(SignalTreeNode {
                    label: (*part).to_string(),
                    children: Vec::new(),
                    signal_index: None,
                });
                nodes[parent].children.push(next);
                child_lookup.insert(key, next);
                next
            };

            if part_index + 1 == parts.len() {
                nodes[node_index].signal_index = Some(signal_index);
            }
            parent = node_index;
        }
    }

    sort_tree_children(0, &mut nodes);
    nodes
}

fn sort_tree_children(node_index: usize, nodes: &mut [SignalTreeNode]) {
    let sorted_children = {
        let mut mapped: BTreeMap<String, usize> = BTreeMap::new();
        for child in nodes[node_index].children.iter().copied() {
            mapped.insert(nodes[child].label.clone(), child);
        }
        mapped.into_values().collect::<Vec<_>>()
    };
    nodes[node_index].children = sorted_children;

    let children = nodes[node_index].children.clone();
    for child in children {
        sort_tree_children(child, nodes);
    }
}

#[cfg(test)]
mod tests {
    use super::{App, PaneFocus};
    use crate::{
        config::RuntimeConfig,
        wave::{SignalWave, WaveDb},
    };

    fn db_with_timescale(timescale: &str, end_time: u64, names: &[&str]) -> WaveDb {
        WaveDb {
            source: "test".to_string(),
            timescale: timescale.to_string(),
            signals: names
                .iter()
                .map(|name| SignalWave {
                    name: (*name).to_string(),
                    width: 1,
                    changes: Vec::new(),
                })
                .collect(),
            end_time,
        }
    }

    #[test]
    fn derives_max_time_ticks_for_1ms_timescale() {
        let app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.a"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        assert_eq!(app.config.max_time_ticks, 100_000);
    }

    #[test]
    fn derives_max_time_ticks_for_10ns_timescale() {
        let app = App::new(
            db_with_timescale("10ns", 1_000_000_000, &["top.a"]),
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
            db_with_timescale("weird", 1_000_000_000, &["top.a"]),
            "test".to_string(),
            cfg,
        );

        assert_eq!(app.config.max_time_ticks, 123_456);
    }

    #[test]
    fn tree_entries_are_hierarchical() {
        let mut app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.x.y", "top.x.z", "top.u"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );
        let (entries, _) = app.signal_tree_window(20);
        let labels: Vec<String> = entries.into_iter().map(|entry| entry.label).collect();
        assert!(labels.contains(&"top".to_string()));
        assert!(labels.contains(&"x".to_string()));
        assert!(labels.contains(&"y".to_string()));
    }

    #[test]
    fn tab_switches_focus() {
        let mut app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.a"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );
        assert_eq!(app.focus, PaneFocus::Signals);
        app.toggle_focus();
        assert_eq!(app.focus, PaneFocus::Waveform);
    }

    #[test]
    fn waveform_move_not_overwritten_by_tree_when_waveform_focused() {
        let mut app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.a", "top.b", "top.c"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        let _ = app.signal_tree_window(20);
        app.move_down();
        let _ = app.signal_tree_window(20);

        app.toggle_focus();
        let before_wave_move = app.selected_signal;
        app.move_down();
        let selected_after_wave_move = app.selected_signal;
        let _ = app.signal_tree_window(20);

        assert_ne!(selected_after_wave_move, before_wave_move);
        assert_eq!(app.selected_signal, selected_after_wave_move);
    }

    #[test]
    fn v_on_scope_hides_group_when_any_visible() {
        let mut app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.x.y", "top.x.z"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        let _ = app.signal_tree_window(20);
        app.move_down();
        app.toggle_selected_visibility();

        assert!(!app.is_signal_visible(0));
        assert!(!app.is_signal_visible(1));
    }

    #[test]
    fn v_on_scope_shows_group_when_all_hidden() {
        let mut app = App::new(
            db_with_timescale("1ms", 1_000_000_000, &["top.x.y", "top.x.z"]),
            "test".to_string(),
            RuntimeConfig::default(),
        );

        let _ = app.signal_tree_window(20);
        app.move_down();
        app.toggle_selected_visibility();
        app.toggle_selected_visibility();

        assert!(app.is_signal_visible(0));
        assert!(app.is_signal_visible(1));
    }
}

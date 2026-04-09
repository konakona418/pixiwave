use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Row, Table},
};
use unicode_width::UnicodeWidthStr;

use crate::app::{App, PaneFocus};

pub fn render(frame: &mut Frame, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(app.config.ui.status_height.max(1)),
        ])
        .split(frame.area());

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(app.config.ui.left_panel_width.max(10)),
            Constraint::Min(20),
        ])
        .split(root[0]);

    render_signal_list(frame, app, body[0]);
    render_wave_tabular(frame, app, body[1]);
    render_footer(frame, app, root[1], body[1].width);
}

fn render_signal_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let inner_height = area.height.saturating_sub(2);
    let (entries, selected_row) = app.signal_tree_window(usize::from(inner_height.max(1)));

    let items: Vec<ListItem> = entries
        .into_iter()
        .map(|entry| {
            let indent = "  ".repeat(entry.depth);
            let icon = if entry.is_scope {
                if entry.expanded { "▾" } else { "▸" }
            } else {
                "•"
            };

            let mark = entry
                .signal_index
                .map(|idx| {
                    if app.is_signal_visible(idx) {
                        "[x]"
                    } else {
                        "[ ]"
                    }
                })
                .unwrap_or(" ");

            let style = if entry
                .signal_index
                .is_some_and(|idx| app.is_signal_visible(idx))
            {
                Style::default().fg(Color::Rgb(170, 210, 255))
            } else {
                Style::default().fg(Color::DarkGray)
            };

            ListItem::new(Line::from(Span::styled(
                format!("{}{}{}{}", indent, icon, mark, entry.label),
                style,
            )))
        })
        .collect();

    let style = if app.focus == PaneFocus::Signals {
        Style::default().bold()
    } else {
        Style::default()
    };

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Line::from("Signals").style(style)),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
                .bg(Color::Rgb(26, 34, 52)),
        )
        .highlight_symbol("▶ ");

    let mut state = ListState::default();
    state.select(selected_row);
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_wave_tabular(frame: &mut Frame, app: &mut App, area: Rect) {
    let style = if app.focus == PaneFocus::Waveform {
        Style::default().bold()
    } else {
        Style::default()
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(Line::from("Waveform").style(style));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width < 12 || inner.height < 3 {
        return;
    }

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(app.config.ui.ruler_height.max(1)),
            Constraint::Min(1),
        ])
        .split(inner);
    let ruler_area = vertical[0];
    let table_area = vertical[1];

    let value_col_width = app.config.ui.value_col_width.max(4);
    let per_signal_rows = app.config.ui.per_signal_rows.max(1);
    let max_signals = (usize::from(table_area.height) / per_signal_rows).max(1);
    let visible_indices = app.waveform_window(max_signals);

    let max_name_width = visible_indices
        .iter()
        .map(|idx| app.db.signals[*idx].name.as_str())
        .map(UnicodeWidthStr::width)
        .max()
        .unwrap_or(8);
    let name_col_width = (max_name_width as u16 + 1).clamp(
        app.config.ui.name_col_min.max(4),
        app.config.ui.name_col_max.max(4),
    );

    let wave_col_width = table_area
        .width
        .saturating_sub(name_col_width)
        .saturating_sub(value_col_width)
        .saturating_sub(2)
        .max(app.config.ui.wave_col_min.max(4));

    let ruler_prefix_width = usize::from(name_col_width)
        .saturating_add(usize::from(value_col_width))
        .saturating_add(2);
    let (ruler_labels, ruler_ticks) = crate::render_engine::render_ruler_rows(
        app.time_start,
        app.time_per_col,
        usize::from(wave_col_width),
        &app.db.timescale,
    );
    let ruler = Paragraph::new(vec![
        Line::from(format!(
            "{}{}",
            " ".repeat(ruler_prefix_width),
            fit_to_width(&ruler_labels, usize::from(wave_col_width))
        )),
        Line::from(format!(
            "{}{}",
            " ".repeat(ruler_prefix_width),
            fit_to_width(&ruler_ticks, usize::from(wave_col_width))
        )),
    ]);

    if !visible_indices.is_empty() {
        frame.render_widget(ruler, ruler_area);
    }

    if visible_indices.is_empty() {
        let empty = Paragraph::new("No visible signals. Press v to toggle selected or a for all.");
        frame.render_widget(empty, table_area);
        return;
    }

    let mut rows = Vec::new();
    rows.push(Row::new(vec![
        Line::from(" "),
        Line::from(" "),
        Line::from(Span::styled(
            "·".repeat(usize::from(wave_col_width)),
            Style::default().fg(Color::Rgb(45, 58, 80)),
        )),
    ]));

    for idx in visible_indices {
        let signal = &app.db.signals[idx];
        let selected = idx == app.selected_signal && app.focus == PaneFocus::Waveform;
        let name = truncate_with_width(&signal.name, usize::from(name_col_width));
        let value_text = if signal.width > 1 {
            crate::render_engine::format_value(signal.value_at(app.time_start))
        } else {
            String::new()
        };

        let wave_text = crate::render_engine::render_wave_row(
            signal,
            app.time_start,
            app.time_per_col,
            usize::from(wave_col_width),
        );

        let base_style = if selected {
            Style::default().bg(Color::Rgb(26, 34, 52))
        } else {
            Style::default()
        };

        rows.push(
            Row::new(vec![
                Line::from(Span::styled(
                    name,
                    base_style
                        .fg(Color::Rgb(164, 186, 220))
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    align_right(&value_text, usize::from(value_col_width)),
                    base_style.fg(Color::Rgb(255, 200, 120)),
                )),
                Line::from(Span::styled(
                    wave_text,
                    base_style
                        .fg(if signal.width > 1 {
                            Color::Rgb(120, 240, 170)
                        } else {
                            Color::Rgb(110, 210, 255)
                        })
                        .add_modifier(Modifier::BOLD),
                )),
            ])
            .style(base_style),
        );

        rows.push(Row::new(vec![
            Line::from(" "),
            Line::from(" "),
            Line::from(Span::styled(
                "·".repeat(usize::from(wave_col_width)),
                Style::default().fg(Color::Rgb(45, 58, 80)),
            )),
        ]));
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(name_col_width),
            Constraint::Length(value_col_width),
            Constraint::Length(wave_col_width),
        ],
    )
    .column_spacing(1);

    frame.render_widget(table, table_area);
}

fn align_right(input: &str, width: usize) -> String {
    let content_width = UnicodeWidthStr::width(input);
    if content_width >= width {
        return truncate_with_width(input, width);
    }
    format!("{}{}", " ".repeat(width - content_width), input)
}

fn fit_to_width(input: &str, width: usize) -> String {
    let text = truncate_with_width(input, width);
    let used = UnicodeWidthStr::width(text.as_str());
    if used >= width {
        text
    } else {
        format!("{}{}", text, " ".repeat(width - used))
    }
}

fn truncate_with_width(input: &str, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    let input_width = UnicodeWidthStr::width(input);
    if input_width <= max_width {
        return input.to_string();
    }

    let ellipsis = "…";
    let target = max_width.saturating_sub(UnicodeWidthStr::width(ellipsis));
    let mut result = String::new();
    let mut width = 0;
    for ch in input.chars() {
        let w = UnicodeWidthStr::width(ch.encode_utf8(&mut [0; 4]));
        if width + w > target {
            break;
        }
        result.push(ch);
        width += w;
    }
    result.push('…');
    result
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect, wave_columns: u16) {
    let visible_end = app
        .time_start
        .saturating_add(app.time_per_col.saturating_mul(u64::from(wave_columns)));
    let start_text = crate::render_engine::format_time_with_unit(app.time_start, &app.db.timescale);
    let end_text = crate::render_engine::format_time_with_unit(visible_end, &app.db.timescale);
    let step_text =
        crate::render_engine::format_time_with_unit(app.time_per_col, &app.db.timescale);

    let line = if app.show_help {
        Line::from(vec![
            Span::styled(
                "q",
                Style::default()
                    .fg(Color::Rgb(255, 220, 120))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" quit  "),
            Span::styled(
                "←/→",
                Style::default()
                    .fg(Color::Rgb(120, 220, 255))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" pan  "),
            Span::styled(
                "Enter",
                Style::default()
                    .fg(Color::Rgb(190, 255, 170))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" fold/unfold  "),
            Span::styled(
                "+/-",
                Style::default()
                    .fg(Color::Rgb(120, 255, 180))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" zoom  "),
            Span::styled(
                "↑/↓",
                Style::default()
                    .fg(Color::Rgb(180, 180, 255))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" scroll  "),
            Span::styled(
                "Tab",
                Style::default()
                    .fg(Color::Rgb(250, 220, 140))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" focus  "),
            Span::styled(
                "v",
                Style::default()
                    .fg(Color::Rgb(255, 170, 210))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" toggle  "),
            Span::styled(
                "a",
                Style::default()
                    .fg(Color::Rgb(200, 255, 130))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" all/none  "),
            Span::styled(
                "h",
                Style::default()
                    .fg(Color::Rgb(255, 140, 140))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" hide help"),
        ])
    } else {
        Line::from(vec![
            Span::styled(
                "src:",
                Style::default()
                    .fg(Color::Rgb(255, 200, 120))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}  ", app.db.source),
                Style::default().fg(Color::Rgb(220, 230, 255)),
            ),
            Span::styled(
                "sig:",
                Style::default()
                    .fg(Color::Rgb(130, 220, 255))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}  ", app.selected_signal_name()),
                Style::default().fg(Color::Rgb(210, 245, 255)),
            ),
            Span::styled(
                "focus:",
                Style::default()
                    .fg(Color::Rgb(250, 220, 140))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "{}  ",
                    match app.focus {
                        PaneFocus::Signals => "signals",
                        PaneFocus::Waveform => "waveform",
                    }
                ),
                Style::default().fg(Color::Rgb(250, 240, 180)),
            ),
            Span::styled(
                "t:",
                Style::default()
                    .fg(Color::Rgb(160, 255, 170))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("[{}..{}]  ", start_text, end_text),
                Style::default().fg(Color::Rgb(190, 255, 210)),
            ),
            Span::styled(
                "step:",
                Style::default()
                    .fg(Color::Rgb(255, 170, 220))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}  ", step_text),
                Style::default().fg(Color::Rgb(255, 210, 235)),
            ),
            Span::styled(
                "h:",
                Style::default()
                    .fg(Color::Rgb(255, 140, 140))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("help  "),
            Span::styled(
                format!("{}", app.status_message),
                Style::default()
                    .fg(Color::Rgb(255, 235, 170))
                    .add_modifier(Modifier::ITALIC),
            ),
        ])
    };

    let footer =
        Paragraph::new(vec![line]).block(Block::default().borders(Borders::ALL).title("Status"));
    frame.render_widget(footer, area);
}

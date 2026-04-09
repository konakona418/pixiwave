mod app;
mod config;
mod render_engine;
mod sample_data;
mod ui;
mod vcd_loader;
mod wave;

use std::{
    io::{self, Stdout},
    path::Path,
    time::Duration,
};

use app::App;
use argparse::{ArgumentParser, Store, StoreTrue};
use config::RuntimeConfig;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};

fn main() -> io::Result<()> {
    let cli = parse_cli_args();
    let (db, status_message) = load_wave_db_from_args(cli.input.as_deref());
    let mut terminal = setup_terminal()?;
    let mut app = App::new(db, status_message, cli.config);
    let run_result = run_app(&mut terminal, &mut app);
    let restore_result = restore_terminal(&mut terminal);

    run_result?;
    restore_result
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<Stdout>>, app: &mut App) -> io::Result<()> {
    while !app.should_quit {
        terminal.draw(|frame| ui::render(frame, app))?;

        if event::poll(Duration::from_millis(app.config.poll_ms))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            handle_key(app, key.code);
        }
    }

    Ok(())
}

fn handle_key(app: &mut App, key: KeyCode) {
    match key {
        KeyCode::Char('q') | KeyCode::Esc => app.quit(),
        KeyCode::Tab => app.toggle_focus(),
        KeyCode::Enter => app.enter_action(),
        KeyCode::Left => app.action_left(),
        KeyCode::Right => app.action_right(),
        KeyCode::Char('+') | KeyCode::Char('=') => app.zoom_in(),
        KeyCode::Char('-') => app.zoom_out(),
        KeyCode::Char('v') => app.toggle_selected_visibility(),
        KeyCode::Char('a') => app.toggle_all_visibility(),
        KeyCode::Char('h') => app.toggle_help(),
        KeyCode::Up => app.move_up(),
        KeyCode::Down => app.move_down(),
        _ => {}
    }
}

fn load_wave_db_from_args(path: Option<&str>) -> (wave::WaveDb, String) {
    match path {
        Some(path) => {
            let path_ref = Path::new(path);
            match vcd_loader::load_from_path(path_ref) {
                Ok(db) => (db, "loaded VCD file".to_string()),
                Err(err) => {
                    let mut db = sample_data::demo_wave_db();
                    db.source = format!("demo-fallback({path})");
                    (db, format!("load failed: {err}"))
                }
            }
        }
        None => (
            sample_data::demo_wave_db(),
            "demo mode (no VCD path)".to_string(),
        ),
    }
}

struct CliArgs {
    input: Option<String>,
    config: RuntimeConfig,
}

fn parse_cli_args() -> CliArgs {
    let mut config = RuntimeConfig::default();
    let mut input = String::new();

    {
        let mut parser = ArgumentParser::new();
        parser.set_description("pixiwave - terminal VCD waveform viewer");
        parser
            .refer(&mut input)
            .add_argument("input", Store, "Path to input VCD file");
        parser.refer(&mut config.poll_ms).add_option(
            &["--poll-ms"],
            Store,
            "UI poll interval in milliseconds",
        );
        parser.refer(&mut config.pan_step_cols).add_option(
            &["--pan-step-cols"],
            Store,
            "Timeline pan step in columns",
        );
        parser.refer(&mut config.zoom_factor).add_option(
            &["--zoom-factor"],
            Store,
            "Zoom multiplier (>1)",
        );
        parser.refer(&mut config.max_time_ticks).add_option(
            &["--max-time-ticks"],
            Store,
            "Maximum timeline tick clamp",
        );
        parser.refer(&mut config.show_help_on_start).add_option(
            &["--show-help"],
            StoreTrue,
            "Show key help row on startup",
        );
        parser.refer(&mut config.ui.status_height).add_option(
            &["--ui-status-height"],
            Store,
            "Status panel height",
        );
        parser.refer(&mut config.ui.left_panel_width).add_option(
            &["--ui-left-panel-width"],
            Store,
            "Signals panel width",
        );
        parser.refer(&mut config.ui.ruler_height).add_option(
            &["--ui-ruler-height"],
            Store,
            "Ruler row height",
        );
        parser.refer(&mut config.ui.value_col_width).add_option(
            &["--ui-value-col-width"],
            Store,
            "Value column width",
        );
        parser.refer(&mut config.ui.name_col_min).add_option(
            &["--ui-name-col-min"],
            Store,
            "Signal name minimum width",
        );
        parser.refer(&mut config.ui.name_col_max).add_option(
            &["--ui-name-col-max"],
            Store,
            "Signal name maximum width",
        );
        parser.refer(&mut config.ui.wave_col_min).add_option(
            &["--ui-wave-col-min"],
            Store,
            "Waveform minimum width",
        );
        parser.refer(&mut config.ui.per_signal_rows).add_option(
            &["--ui-per-signal-rows"],
            Store,
            "Rows per signal in waveform table",
        );
        parser.parse_args_or_exit();
    }

    config.zoom_factor = config.zoom_factor.max(2);
    config.max_time_ticks = config.max_time_ticks.max(1);

    if config.ui.name_col_min > config.ui.name_col_max {
        std::mem::swap(&mut config.ui.name_col_min, &mut config.ui.name_col_max);
    }
    config.ui.wave_col_min = config.ui.wave_col_min.max(4);
    config.ui.per_signal_rows = config.ui.per_signal_rows.max(1);

    CliArgs {
        input: if input.is_empty() { None } else { Some(input) },
        config,
    }
}

# pixiwave

> This project used GPT-5.3-Codex for development.

Terminal-first VCD waveform viewer prototype built with `ratatui` and the `vcd` crate.

## Run

### Demo mode

```bash
cargo run
```

### Load a VCD file

```bash
cargo run -- ./path/to/wave.vcd
```

### Configure by CLI args

```bash
cargo run -- ./path/to/wave.vcd --poll-ms 60 --pan-step-cols 12 --zoom-factor 2
```

Common options:

- `--poll-ms <u64>`: UI event poll interval.
- `--pan-step-cols <u16>`: pan step in columns.
- `--zoom-factor <u64>`: zoom-out multiplier.
- `--max-time-ticks <u64>`: global max timeline clamp.
- `--show-help`: show key-help row at startup.
- `--ui-status-height <u16>`: status panel height.
- `--ui-left-panel-width <u16>`: signal panel width.
- `--ui-ruler-height <u16>`: ruler area height.
- `--ui-value-col-width <u16>`: value column width.
- `--ui-name-col-min <u16>` / `--ui-name-col-max <u16>`: signal name width bounds.
- `--ui-wave-col-min <u16>`: minimum waveform column width.
- `--ui-per-signal-rows <usize>`: rows per signal entry.

## Keys

- `q` / `Esc`: quit
- `Tab`: switch focus between signal tree and waveform pane
- `↑` / `↓`: scroll current focused pane
- `Enter`: fold/unfold selected signal tree node (when focus is signal tree)
- `←` / `→`: pan timeline
- `+` / `-`: zoom in / out (time per column)
- `v`: toggle selected signal visible/hidden
- `a`: toggle all visible / all hidden
- `h`: toggle help row in status bar

## Demo

![demo](./img/demo.png)

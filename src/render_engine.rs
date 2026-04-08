use crate::wave::{LogicValue, SignalWave};

const TIME_UNITS: [&str; 6] = ["fs", "ps", "ns", "us", "ms", "s"];

pub fn render_wave_row(
    signal: &SignalWave,
    time_start: u64,
    time_per_col: u64,
    width: usize,
) -> String {
    if width == 0 {
        return String::new();
    }

    let mut glyphs = vec![' '; width];
    let mut values: Vec<Option<String>> = vec![None; width];
    let mut previous = None;

    for column in 0..width {
        let time = time_start.saturating_add((column as u64).saturating_mul(time_per_col));
        let value = signal.value_at(time);

        let mut glyph = value_glyph(value);
        if column > 0 && previous != value {
            glyph = if signal.width > 1 { '╫' } else { '┼' };
        }

        glyphs[column] = glyph;
        if signal.width > 1 {
            values[column] = Some(format_value(value));
        }
        previous = value;
    }

    if signal.width > 1 {
        overlay_bus_value_labels(&mut glyphs, &values);
    }

    glyphs.into_iter().collect()
}

pub fn value_glyph(value: Option<&LogicValue>) -> char {
    match value {
        Some(LogicValue::Zero) => '─',
        Some(LogicValue::One) => '━',
        Some(LogicValue::X) => '╳',
        Some(LogicValue::Z) => '·',
        Some(LogicValue::Vector(_)) => '═',
        None => ' ',
    }
}

pub fn render_ruler_rows(
    time_start: u64,
    time_per_col: u64,
    width: usize,
    timescale: &str,
) -> (String, String) {
    if width == 0 {
        return (String::new(), String::new());
    }

    let mut ticks = vec!['─'; width];
    let mut labels = vec![' '; width];

    let major = estimate_major_step(time_per_col, width);
    let visible_span = (width as u64).saturating_mul(time_per_col.max(1));
    let end_time = time_start.saturating_add(visible_span);
    let mut time = (time_start / major) * major;

    while time <= end_time.saturating_add(major) {
        let offset = time.saturating_sub(time_start);
        let pos = (offset / time_per_col.max(1)) as usize;
        if pos < width {
            ticks[pos] = '┬';
            let text = format_time_with_unit(time, timescale);
            overlay_text(&mut labels, pos, &text);
        }

        let next = time.saturating_add(major);
        if next <= time {
            break;
        }
        time = next;
    }

    (labels.into_iter().collect(), ticks.into_iter().collect())
}

fn estimate_major_step(time_per_col: u64, width: usize) -> u64 {
    let target_cols = (width / 6).max(8) as u64;
    let raw = time_per_col.saturating_mul(target_cols).max(1);
    let mut base = 1_u64;
    while base.saturating_mul(10) <= raw {
        base = base.saturating_mul(10);
    }

    for multiplier in [1_u64, 2, 5, 10] {
        let candidate = base.saturating_mul(multiplier);
        if candidate >= raw {
            return candidate;
        }
    }

    raw
}

fn overlay_text(buffer: &mut [char], center: usize, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }

    let width = buffer.len();
    let start = center.saturating_sub(chars.len() / 2);
    if start >= width {
        return;
    }

    for (index, ch) in chars.into_iter().enumerate() {
        let pos = start + index;
        if pos >= width {
            break;
        }
        buffer[pos] = ch;
    }
}

pub fn format_value(value: Option<&LogicValue>) -> String {
    match value {
        Some(LogicValue::Zero) => "0".to_string(),
        Some(LogicValue::One) => "1".to_string(),
        Some(LogicValue::X) => "x".to_string(),
        Some(LogicValue::Z) => "z".to_string(),
        Some(LogicValue::Vector(bits)) => format_vector_value(bits),
        None => "-".to_string(),
    }
}

pub fn format_time_with_unit(ticks: u64, timescale: &str) -> String {
    let Some((amount, mut unit_index)) = parse_timescale(timescale) else {
        return format!("{}{}", ticks, timescale);
    };

    let mut value = (ticks as f64) * amount;
    while value >= 1000.0 && unit_index + 1 < TIME_UNITS.len() {
        value /= 1000.0;
        unit_index += 1;
    }

    format!("{}{}", trim_float(value), TIME_UNITS[unit_index])
}

fn parse_timescale(timescale: &str) -> Option<(f64, usize)> {
    let normalized = timescale.trim().to_ascii_lowercase().replace(' ', "");
    if normalized.is_empty() {
        return None;
    }

    let split_index = normalized
        .find(|ch: char| ch.is_ascii_alphabetic() || ch == 'µ')
        .unwrap_or(normalized.len());
    let (amount_str, unit_str) = normalized.split_at(split_index);

    let amount = if amount_str.is_empty() {
        1.0
    } else {
        amount_str.parse::<f64>().ok()?
    };

    let unit = match unit_str {
        "µs" => "us",
        other => other,
    };
    let unit_index = TIME_UNITS.iter().position(|candidate| *candidate == unit)?;

    Some((amount, unit_index))
}

fn trim_float(value: f64) -> String {
    let mut text = format!("{value:.3}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn overlay_bus_value_labels(glyphs: &mut [char], values: &[Option<String>]) {
    let width = glyphs.len();
    let mut index = 0;

    while index < width {
        if glyphs[index] != '═' {
            index += 1;
            continue;
        }

        let start = index;
        let value = values[index].clone();
        while index < width && glyphs[index] == '═' && values[index] == value {
            index += 1;
        }
        let end = index;

        let Some(text) = value else {
            continue;
        };

        let text_chars: Vec<char> = text.chars().collect();
        if text_chars.len() + 2 > end.saturating_sub(start) {
            continue;
        }

        let offset = start + ((end - start - text_chars.len()) / 2);
        for (i, ch) in text_chars.into_iter().enumerate() {
            glyphs[offset + i] = ch;
        }
    }
}

fn format_vector_value(bits: &str) -> String {
    if bits.is_empty() {
        return "-".to_string();
    }
    if bits.chars().all(|c| matches!(c, '0' | '1')) {
        if bits.len() <= 64 {
            if let Ok(value) = u64::from_str_radix(bits, 2) {
                return format!("0x{:X}", value);
            }
        }
        return format!("b{}", bits);
    }
    bits.to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{format_time_with_unit, format_value, render_ruler_rows, render_wave_row};
    use crate::wave::{LogicValue, SignalWave, ValueChange};

    #[test]
    fn formats_binary_vector_as_hex() {
        assert_eq!(
            format_value(Some(&LogicValue::Vector("1010".to_string()))),
            "0xA"
        );
    }

    #[test]
    fn embeds_bus_value_when_segment_is_wide_enough() {
        let signal = SignalWave {
            name: "top.data".to_string(),
            width: 8,
            changes: vec![ValueChange {
                time: 0,
                value: LogicValue::Vector("10101010".to_string()),
            }],
        };

        let line = render_wave_row(&signal, 0, 1, 24);
        assert!(line.contains("0xAA"));
    }

    #[test]
    fn auto_scales_time_unit_by_thousand() {
        assert_eq!(format_time_with_unit(999, "1ns"), "999ns");
        assert_eq!(format_time_with_unit(1_000, "1ns"), "1us");
        assert_eq!(format_time_with_unit(12_500, "1ns"), "12.5us");
        assert_eq!(format_time_with_unit(100, "10ns"), "1us");
    }

    #[test]
    fn ruler_has_multiple_ticks_with_plain_strategy() {
        let (_labels, ticks) = render_ruler_rows(0, 5_001, 200, "1ns");
        let count = ticks.chars().filter(|ch| *ch == '┬').count();
        assert!(count > 1);
    }
}

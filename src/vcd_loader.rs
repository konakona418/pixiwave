use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufRead, BufReader, ErrorKind},
    path::Path,
};

use vcd::{Command, Header, IdCode, ScopeItem, Value};

use crate::wave::{LogicValue, SignalWave, WaveDb};

pub fn load_from_path(path: &Path) -> io::Result<WaveDb> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let label = path.display().to_string();
    load_from_reader(reader, label)
}

pub fn load_from_reader<R: BufRead>(reader: R, source: impl Into<String>) -> io::Result<WaveDb> {
    let mut parser = vcd::Parser::new(reader);
    let header = parser.parse_header()?;

    let mut defs = Vec::new();
    collect_signal_defs(&header, &mut defs, String::new());

    let mut signals = Vec::with_capacity(defs.len());
    let mut index_map = HashMap::new();

    for (idx, (code, name, width)) in defs.into_iter().enumerate() {
        signals.push(SignalWave {
            name,
            width,
            changes: Vec::new(),
        });
        index_map.insert(code, idx);
    }

    let mut current_time = 0_u64;
    let mut end_time = 1_u64;

    while let Some(command) = parser.next().transpose()? {
        match command {
            Command::Timestamp(time) => {
                current_time = time;
                end_time = end_time.max(time);
            }
            Command::ChangeScalar(code, value) => {
                if let Some(signal_index) = index_map.get(&code) {
                    signals[*signal_index].push_change(current_time, map_scalar(value));
                }
            }
            Command::ChangeVector(code, vector) => {
                if let Some(signal_index) = index_map.get(&code) {
                    let width = signals[*signal_index].width;
                    let mapped = if width == 1 {
                        map_vector_to_scalar_or_vector(vector.to_string())
                    } else {
                        LogicValue::Vector(vector.to_string())
                    };
                    signals[*signal_index].push_change(current_time, mapped);
                }
            }
            _ => {}
        }
    }

    if signals.is_empty() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "VCD parsed successfully but no signals were discovered",
        ));
    }

    let timescale = header
        .timescale
        .map(|(amount, unit)| format!("{}{}", amount, unit))
        .unwrap_or_else(|| "1ns".to_string());

    Ok(WaveDb {
        source: source.into(),
        timescale,
        signals,
        end_time,
    })
}

fn collect_signal_defs(header: &Header, defs: &mut Vec<(IdCode, String, u32)>, scope: String) {
    collect_items(&header.items, defs, scope);
}

fn collect_items(items: &[ScopeItem], defs: &mut Vec<(IdCode, String, u32)>, scope: String) {
    for item in items {
        match item {
            ScopeItem::Scope(child) => {
                let next_scope = if scope.is_empty() {
                    child.identifier.clone()
                } else {
                    format!("{}.{}", scope, child.identifier)
                };
                collect_items(&child.items, defs, next_scope);
            }
            ScopeItem::Var(var) => {
                let full_name = if scope.is_empty() {
                    var.reference.clone()
                } else {
                    format!("{}.{}", scope, var.reference)
                };
                defs.push((var.code, full_name, var.size));
            }
            ScopeItem::Comment(_) => {}
            _ => {}
        }
    }
}

fn map_scalar(value: Value) -> LogicValue {
    match value {
        Value::V0 => LogicValue::Zero,
        Value::V1 => LogicValue::One,
        Value::X => LogicValue::X,
        Value::Z => LogicValue::Z,
    }
}

fn map_vector_to_scalar_or_vector(value: String) -> LogicValue {
    match value.as_str() {
        "0" => LogicValue::Zero,
        "1" => LogicValue::One,
        "x" | "X" => LogicValue::X,
        "z" | "Z" => LogicValue::Z,
        _ => LogicValue::Vector(value),
    }
}

#[cfg(test)]
mod tests {
    use super::load_from_reader;
    use crate::wave::LogicValue;

    #[test]
    fn parses_minimal_scalar_vcd() {
        let text = b"$timescale 1 ns $end\n\
            $scope module top $end\n\
            $var wire 1 ! clk $end\n\
            $upscope $end\n\
            $enddefinitions $end\n\
            #0\n\
            0!\n\
            #5\n\
            1!\n\
            #10\n\
            0!\n";

        let db = load_from_reader(&text[..], "mem").expect("must parse");
        assert_eq!(db.signals.len(), 1);
        assert_eq!(db.signals[0].name, "top.clk");
        assert_eq!(db.signals[0].value_at(7), Some(&LogicValue::One));
    }
}

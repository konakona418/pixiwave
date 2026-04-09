use crate::wave::{LogicValue, SignalWave, WaveDb};

pub fn demo_wave_db() -> WaveDb {
    let mut signals = Vec::new();

    signals.push(make_scalar_toggle("top.clk", 1, 0, 2_000));
    signals.push(make_scalar_pattern("top.rst_n", &[0, 80], &[LogicValue::Zero, LogicValue::One]));
    signals.push(make_scalar_pattern(
        "top.enable",
        &[0, 120, 420, 760, 1_200],
        &[
            LogicValue::Zero,
            LogicValue::One,
            LogicValue::Zero,
            LogicValue::One,
            LogicValue::Zero,
        ],
    ));
    signals.push(make_bus_sequence(
        "top.ctrl.mode[3:0]",
        4,
        &[0, 150, 300, 450, 600, 900],
        &["0000", "0001", "0010", "0011", "1010", "1111"],
    ));

    for group in 0..14 {
        for sub in 0..4 {
            for lane in 0..5 {
                let base_name = format!("top.grp{group:02}.sub{sub}.sig{lane}");
                let period = 4 + ((group + sub + lane) % 9) as u64;
                let phase = (group * 13 + sub * 7 + lane * 3) as u64;
                let end_time = 2_000 + (group as u64 * 40);
                signals.push(make_scalar_toggle(&base_name, period, phase, end_time));
            }

            let bus_name = format!("top.grp{group:02}.sub{sub}.data[7:0]");
            let mut bus_times = Vec::new();
            let mut bus_values = Vec::new();
            for step in 0..10 {
                bus_times.push((step * 120 + group * 17 + sub * 31) as u64);
                let value = ((group * 29 + sub * 11 + step * 7) & 0xFF) as u8;
                bus_values.push(format!("{value:08b}"));
            }
            signals.push(make_bus_sequence_owned(&bus_name, 8, &bus_times, &bus_values));
        }
    }

    WaveDb {
        source: "demo".to_string(),
        timescale: "1ns".to_string(),
        signals,
        end_time: 3_000,
    }
}

fn make_scalar_toggle(name: &str, period: u64, phase: u64, end_time: u64) -> SignalWave {
    let mut signal = SignalWave {
        name: name.to_string(),
        width: 1,
        changes: Vec::new(),
    };

    let mut value = if (phase / period.max(1)) % 2 == 0 {
        LogicValue::Zero
    } else {
        LogicValue::One
    };
    let mut time = phase;

    if time > 0 {
        signal.push_change(0, value.clone());
    }

    while time <= end_time {
        signal.push_change(time, value.clone());
        value = match value {
            LogicValue::Zero => LogicValue::One,
            _ => LogicValue::Zero,
        };
        time = time.saturating_add(period.max(1));
    }

    signal
}

fn make_scalar_pattern(name: &str, times: &[u64], values: &[LogicValue]) -> SignalWave {
    let mut signal = SignalWave {
        name: name.to_string(),
        width: 1,
        changes: Vec::new(),
    };

    for (index, time) in times.iter().enumerate() {
        if let Some(value) = values.get(index) {
            signal.push_change(*time, value.clone());
        }
    }

    signal
}

fn make_bus_sequence(name: &str, width: u32, times: &[u64], values: &[&str]) -> SignalWave {
    let owned: Vec<String> = values.iter().map(|value| (*value).to_string()).collect();
    make_bus_sequence_owned(name, width, times, &owned)
}

fn make_bus_sequence_owned(name: &str, width: u32, times: &[u64], values: &[String]) -> SignalWave {
    let mut signal = SignalWave {
        name: name.to_string(),
        width,
        changes: Vec::new(),
    };

    for (index, time) in times.iter().enumerate() {
        if let Some(value) = values.get(index) {
            signal.push_change(*time, LogicValue::Vector(value.clone()));
        }
    }

    signal
}

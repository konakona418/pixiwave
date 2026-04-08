use crate::wave::{LogicValue, SignalWave, WaveDb};

pub fn demo_wave_db() -> WaveDb {
    let mut clk = SignalWave {
        name: "top.clk".to_string(),
        width: 1,
        changes: Vec::new(),
    };
    let mut rst_n = SignalWave {
        name: "top.rst_n".to_string(),
        width: 1,
        changes: Vec::new(),
    };
    let mut enable = SignalWave {
        name: "top.enable".to_string(),
        width: 1,
        changes: Vec::new(),
    };
    let mut data = SignalWave {
        name: "top.data[3:0]".to_string(),
        width: 4,
        changes: Vec::new(),
    };

    for cycle in 0..40 {
        let time = cycle * 5;
        clk.push_change(
            time,
            if cycle % 2 == 0 {
                LogicValue::Zero
            } else {
                LogicValue::One
            },
        );
    }

    rst_n.push_change(0, LogicValue::Zero);
    rst_n.push_change(20, LogicValue::One);

    enable.push_change(0, LogicValue::Zero);
    enable.push_change(35, LogicValue::One);
    enable.push_change(85, LogicValue::Zero);

    data.push_change(0, LogicValue::Vector("0000".to_string()));
    data.push_change(25, LogicValue::Vector("0011".to_string()));
    data.push_change(50, LogicValue::Vector("1010".to_string()));
    data.push_change(75, LogicValue::Vector("zzzz".to_string()));
    data.push_change(100, LogicValue::Vector("1111".to_string()));

    WaveDb {
        source: "demo-wave".to_string(),
        timescale: "1ns".to_string(),
        signals: vec![clk, rst_n, enable, data],
        end_time: 200,
    }
}

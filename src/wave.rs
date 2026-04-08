#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicValue {
    Zero,
    One,
    X,
    Z,
    Vector(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueChange {
    pub time: u64,
    pub value: LogicValue,
}

#[derive(Debug, Clone)]
pub struct SignalWave {
    pub name: String,
    pub width: u32,
    pub changes: Vec<ValueChange>,
}

impl SignalWave {
    pub fn value_at(&self, time: u64) -> Option<&LogicValue> {
        if self.changes.is_empty() {
            return None;
        }

        let index = self.changes.partition_point(|entry| entry.time <= time);
        if index == 0 {
            None
        } else {
            self.changes.get(index - 1).map(|entry| &entry.value)
        }
    }

    pub fn push_change(&mut self, time: u64, value: LogicValue) {
        if self
            .changes
            .last()
            .is_some_and(|last| last.time == time && last.value == value)
        {
            return;
        }

        self.changes.push(ValueChange { time, value });
    }
}

#[derive(Debug, Clone)]
pub struct WaveDb {
    pub source: String,
    pub timescale: String,
    pub signals: Vec<SignalWave>,
    pub end_time: u64,
}

#[cfg(test)]
mod tests {
    use super::{LogicValue, SignalWave, ValueChange};

    #[test]
    fn finds_latest_value_at_time() {
        let signal = SignalWave {
            name: "top.clk".to_string(),
            width: 1,
            changes: vec![
                ValueChange {
                    time: 0,
                    value: LogicValue::Zero,
                },
                ValueChange {
                    time: 10,
                    value: LogicValue::One,
                },
                ValueChange {
                    time: 30,
                    value: LogicValue::Zero,
                },
            ],
        };

        assert_eq!(signal.value_at(0), Some(&LogicValue::Zero));
        assert_eq!(signal.value_at(15), Some(&LogicValue::One));
        assert_eq!(signal.value_at(999), Some(&LogicValue::Zero));
    }
}

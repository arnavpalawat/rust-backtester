use std::collections::{HashMap, VecDeque};

use chrono::{Datelike, Timelike};

use crate::data::Bar;

pub struct EvalContext<'a> {
    pub bar: &'a Bar,
    pub history: &'a VecDeque<Bar>,
    pub bar_index: usize,
    pub params: &'a HashMap<String, f64>,
    pub indicator_values: &'a HashMap<String, f64>,
    pub prev_indicator_values: &'a HashMap<String, f64>,
    pub state: &'a HashMap<String, f64>,
    pub equity: f64,
}

impl<'a> EvalContext<'a> {
    pub fn get_field(&self, field: &str) -> Option<f64> {
        match field {
            "open" => Some(self.bar.open),
            "high" => Some(self.bar.high),
            "low" => Some(self.bar.low),
            "close" => Some(self.bar.close),
            "volume" => Some(self.bar.volume),
            "equity" => Some(self.equity),
            "hour" => Some(self.bar.timestamp.hour() as f64),
            "minute" => Some(self.bar.timestamp.minute() as f64),
            "day_of_week" => Some(self.bar.timestamp.weekday().num_days_from_monday() as f64),
            _ => None,
        }
    }

    /// Return the bar `offset` positions before the current bar.
    /// With a bounded VecDeque, we index from the back: the most recent
    /// bar in history is at `history.len() - 1`, which corresponds to
    /// offset 1 (the previous bar).
    pub fn prev_bar(&self, offset: usize) -> Option<&Bar> {
        if offset == 0 || self.history.len() < offset {
            return None;
        }
        self.history.get(self.history.len() - offset)
    }
}

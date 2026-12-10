use std::collections::{HashMap, VecDeque};

use crate::data::Bar;
use super::error::AlphaError;

pub trait IndicatorState: Send {
    fn update(&mut self, bar: &Bar) -> f64;
    fn current(&self) -> f64;
    /// Returns true once the indicator has received enough data to produce meaningful values.
    fn ready(&self) -> bool;
}

pub struct SmaState {
    period: usize,
    source: String,
    buffer: VecDeque<f64>,
    sum: f64,
    current: f64,
}

impl SmaState {
    pub fn new(period: usize, source: String) -> Self {
        Self {
            period,
            source,
            buffer: VecDeque::with_capacity(period),
            sum: 0.0,
            current: 0.0,
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for SmaState {
    fn update(&mut self, bar: &Bar) -> f64 {
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        self.sum += val;
        if self.buffer.len() > self.period {
            self.sum -= self.buffer.pop_front().unwrap();
        }
        self.current = self.sum / self.buffer.len() as f64;
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.buffer.len() >= self.period
    }
}

pub struct EmaState {
    period: usize,
    source: String,
    multiplier: f64,
    current: f64,
    initialized: bool,
    warmup_buffer: VecDeque<f64>,
}

impl EmaState {
    pub fn new(period: usize, source: String) -> Self {
        let multiplier = 2.0 / (period as f64 + 1.0);
        Self {
            period,
            source,
            multiplier,
            current: 0.0,
            initialized: false,
            warmup_buffer: VecDeque::with_capacity(period),
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for EmaState {
    fn update(&mut self, bar: &Bar) -> f64 {
        let val = self.get_source(bar);
        if !self.initialized {
            self.warmup_buffer.push_back(val);
            if self.warmup_buffer.len() >= self.period {
                self.current = self.warmup_buffer.iter().sum::<f64>() / self.period as f64;
                self.initialized = true;
            } else {
                self.current = self.warmup_buffer.iter().sum::<f64>() / self.warmup_buffer.len() as f64;
            }
        } else {
            self.current = (val - self.current) * self.multiplier + self.current;
        }
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.initialized
    }
}

pub struct RsiState {
    period: usize,
    source: String,
    avg_gain: f64,
    avg_loss: f64,
    prev_val: Option<f64>,
    count: usize,
    current: f64,
}

impl RsiState {
    pub fn new(period: usize, source: String) -> Self {
        Self {
            period,
            source,
            avg_gain: 0.0,
            avg_loss: 0.0,
            prev_val: None,
            count: 0,
            current: f64::NAN,
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for RsiState {
    fn update(&mut self, bar: &Bar) -> f64 {
        let val = self.get_source(bar);
        if let Some(prev) = self.prev_val {
            let change = val - prev;
            let gain = change.max(0.0);
            let loss = (-change).max(0.0);
            self.count += 1;

            if self.count <= self.period {
                self.avg_gain += gain / self.period as f64;
                self.avg_loss += loss / self.period as f64;
            } else {
                let p = self.period as f64;
                self.avg_gain = (self.avg_gain * (p - 1.0) + gain) / p;
                self.avg_loss = (self.avg_loss * (p - 1.0) + loss) / p;
            }

            if self.count >= self.period {
                if self.avg_loss == 0.0 {
                    self.current = 100.0;
                } else {
                    let rs = self.avg_gain / self.avg_loss;
                    self.current = 100.0 - (100.0 / (1.0 + rs));
                }
            }
        }
        self.prev_val = Some(val);
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        // RSI needs period changes, which requires period+1 bars
        self.count >= self.period
    }
}

pub struct AtrState {
    period: usize,
    buffer: VecDeque<f64>,
    prev_close: Option<f64>,
    current: f64,
}

impl AtrState {
    pub fn new(period: usize) -> Self {
        Self {
            period,
            buffer: VecDeque::with_capacity(period),
            prev_close: None,
            current: 0.0,
        }
    }
}

impl IndicatorState for AtrState {
    fn update(&mut self, bar: &Bar) -> f64 {
        let tr = if let Some(pc) = self.prev_close {
            let hl = bar.high - bar.low;
            let hc = (bar.high - pc).abs();
            let lc = (bar.low - pc).abs();
            hl.max(hc).max(lc)
        } else {
            bar.high - bar.low
        };
        self.prev_close = Some(bar.close);

        self.buffer.push_back(tr);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        self.current = self.buffer.iter().sum::<f64>() / self.buffer.len() as f64;
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.buffer.len() >= self.period
    }
}

pub struct StdDevState {
    period: usize,
    source: String,
    buffer: VecDeque<f64>,
    current: f64,
}

impl StdDevState {
    pub fn new(period: usize, source: String) -> Self {
        Self {
            period,
            source,
            buffer: VecDeque::with_capacity(period),
            current: 0.0,
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for StdDevState {
    fn update(&mut self, bar: &Bar) -> f64 {
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        let n = self.buffer.len() as f64;
        let mean = self.buffer.iter().sum::<f64>() / n;
        // Sample standard deviation (Bessel's correction: N-1 divisor)
        let denom = if n > 1.0 { n - 1.0 } else { n };
        let variance = self.buffer.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / denom;
        self.current = variance.sqrt();
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.buffer.len() >= self.period
    }
}

pub struct RollingMinState {
    period: usize,
    source: String,
    buffer: VecDeque<f64>,
    current: f64,
}

impl RollingMinState {
    pub fn new(period: usize, source: String) -> Self {
        Self {
            period,
            source,
            buffer: VecDeque::with_capacity(period),
            current: f64::NAN,
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for RollingMinState {
    fn update(&mut self, bar: &Bar) -> f64 {
        // Return the min of the PREVIOUS window (excluding current bar)
        // so that signals can detect sweeps below prior swing lows.
        // The current bar is added after computing the output.
        if !self.buffer.is_empty() {
            self.current = self.buffer.iter().copied().fold(f64::INFINITY, f64::min);
        }
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.buffer.len() >= self.period
    }
}

pub struct RollingMaxState {
    period: usize,
    source: String,
    buffer: VecDeque<f64>,
    current: f64,
}

impl RollingMaxState {
    pub fn new(period: usize, source: String) -> Self {
        Self {
            period,
            source,
            buffer: VecDeque::with_capacity(period),
            current: f64::NAN,
        }
    }

    fn get_source(&self, bar: &Bar) -> f64 {
        match self.source.as_str() {
            "open" => bar.open,
            "high" => bar.high,
            "low" => bar.low,
            "volume" => bar.volume,
            _ => bar.close,
        }
    }
}

impl IndicatorState for RollingMaxState {
    fn update(&mut self, bar: &Bar) -> f64 {
        // Return the max of the PREVIOUS window (excluding current bar)
        // so that signals can detect sweeps above prior swing highs.
        if !self.buffer.is_empty() {
            self.current = self.buffer.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        }
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.buffer.len() >= self.period
    }
}

pub struct FvgState {
    bars: [Option<Bar>; 3],
    current: f64,
}

impl FvgState {
    pub fn new() -> Self {
        Self {
            bars: [None, None, None],
            current: 0.0,
        }
    }
}

impl IndicatorState for FvgState {
    fn update(&mut self, bar: &Bar) -> f64 {
        // Shift window: [0] = oldest, [2] = newest
        self.bars[0] = self.bars[1].take();
        self.bars[1] = self.bars[2].take();
        self.bars[2] = Some(bar.clone());

        if let (Some(ref b0), Some(ref b2)) = (&self.bars[0], &self.bars[2]) {
            if b0.high < b2.low {
                // Bullish FVG: gap between bar[0].high and bar[2].low
                self.current = b2.low - b0.high;
            } else if b0.low > b2.high {
                // Bearish FVG: gap between bar[0].low and bar[2].high
                self.current = -(b0.low - b2.high);
            } else {
                self.current = 0.0;
            }
        } else {
            self.current = 0.0;
        }
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        // FVG needs 3 bars to detect a gap
        self.bars[0].is_some()
    }
}

pub struct SwingBreakState {
    period: usize,
    highs: VecDeque<f64>,
    lows: VecDeque<f64>,
    current: f64,
}

impl SwingBreakState {
    pub fn new(period: usize) -> Self {
        Self {
            period,
            highs: VecDeque::with_capacity(period),
            lows: VecDeque::with_capacity(period),
            current: 0.0,
        }
    }
}

impl IndicatorState for SwingBreakState {
    fn update(&mut self, bar: &Bar) -> f64 {
        // Store the prior swing levels before updating
        let old_swing_high = if self.highs.len() >= self.period {
            self.highs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        } else {
            f64::NEG_INFINITY
        };
        let old_swing_low = if self.lows.len() >= self.period {
            self.lows.iter().copied().fold(f64::INFINITY, f64::min)
        } else {
            f64::INFINITY
        };

        // Update rolling windows
        self.highs.push_back(bar.high);
        self.lows.push_back(bar.low);
        if self.highs.len() > self.period {
            self.highs.pop_front();
        }
        if self.lows.len() > self.period {
            self.lows.pop_front();
        }

        // Detect breaks using prior swing levels
        if bar.close > old_swing_high && old_swing_high > f64::NEG_INFINITY {
            self.current = 1.0; // Bullish BOS
        } else if bar.close < old_swing_low && old_swing_low < f64::INFINITY {
            self.current = -1.0; // Bearish BOS
        } else {
            self.current = 0.0;
        }
        self.current
    }

    fn current(&self) -> f64 {
        self.current
    }

    fn ready(&self) -> bool {
        self.highs.len() >= self.period
    }
}

pub struct IndicatorEngine {
    indicators: Vec<(String, Box<dyn IndicatorState>)>,
}

impl IndicatorEngine {
    pub fn new() -> Self {
        Self {
            indicators: Vec::new(),
        }
    }

    pub fn add(&mut self, name: String, state: Box<dyn IndicatorState>) {
        self.indicators.push((name, state));
    }

    pub fn update_all(&mut self, bar: &Bar) -> HashMap<String, f64> {
        let mut values = HashMap::new();
        for (name, state) in &mut self.indicators {
            state.update(bar);
            // Return NaN for indicators that haven't completed their warmup period.
            // Signal resolution handles NaN gracefully via InsufficientHistory skipping.
            let val = if state.ready() { state.current() } else { f64::NAN };
            values.insert(name.clone(), val);
        }
        values
    }

    pub fn build_indicator(
        func: &str,
        args: &[f64],
        source: &str,
    ) -> Result<Box<dyn IndicatorState>, AlphaError> {
        match func {
            "SMA" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "SMA".into(),
                        expected: 1,
                        got: args.len(),
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(SmaState::new(period, source.into())))
            }
            "EMA" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "EMA".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(EmaState::new(period, source.into())))
            }
            "RSI" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "RSI".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(RsiState::new(period, source.into())))
            }
            "ATR" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "ATR".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(AtrState::new(period)))
            }
            "StdDev" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "StdDev".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(StdDevState::new(period, source.into())))
            }
            "RollingMin" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "RollingMin".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(RollingMinState::new(period, source.into())))
            }
            "RollingMax" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "RollingMax".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(RollingMaxState::new(period, source.into())))
            }
            "FVG" => {
                Ok(Box::new(FvgState::new()))
            }
            "SwingBreak" => {
                if args.is_empty() {
                    return Err(AlphaError::IndicatorArgCount {
                        name: "SwingBreak".into(),
                        expected: 1,
                        got: 0,
                    });
                }
                let period = args[0] as usize;
                Ok(Box::new(SwingBreakState::new(period)))
            }
            other => Err(AlphaError::UnknownIndicatorFunc(other.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;

    fn make_bar(open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            timestamp: NaiveDateTime::parse_from_str("2024-01-01 03:00:00", "%Y-%m-%d %H:%M:%S")
                .unwrap(),
            open,
            high,
            low,
            close,
            volume: 1000.0,
        }
    }

    #[test]
    fn test_rolling_min_lagged() {
        let mut ind = RollingMinState::new(3, "low".into());
        // Feed bars with lows: 10, 8, 12, 7, 11
        // Lagged behavior: returns min of PREVIOUS window, then adds current bar
        let vals = [
            (10.0, 12.0, 10.0, 11.0),
            (8.0, 10.0, 8.0, 9.0),
            (12.0, 14.0, 12.0, 13.0),
            (7.0, 9.0, 7.0, 8.0),
            (11.0, 13.0, 11.0, 12.0),
        ];
        let mut results = Vec::new();
        for (o, h, l, c) in &vals {
            results.push(ind.update(&make_bar(*o, *h, *l, *c)));
        }
        // After bar 0: buffer was empty → NaN, then [10] in buffer
        assert!(results[0].is_nan());
        // After bar 1: prev window [10] → min=10, then [10,8] in buffer
        assert!((results[1] - 10.0).abs() < 1e-10);
        // After bar 2: prev window [10,8] → min=8, then [10,8,12] in buffer
        assert!((results[2] - 8.0).abs() < 1e-10);
        // After bar 3: prev window [10,8,12] → min=8, then drops 10, [8,12,7] in buffer
        assert!((results[3] - 8.0).abs() < 1e-10);
        // After bar 4: prev window [8,12,7] → min=7, then drops 8, [12,7,11] in buffer
        assert!((results[4] - 7.0).abs() < 1e-10);
    }

    #[test]
    fn test_rolling_max_lagged() {
        let mut ind = RollingMaxState::new(3, "high".into());
        let vals = [
            (10.0, 15.0, 9.0, 11.0),
            (8.0, 20.0, 7.0, 9.0),
            (12.0, 13.0, 11.0, 12.5),
            (7.0, 18.0, 6.0, 8.0),
            (11.0, 14.0, 10.0, 12.0),
        ];
        let mut results = Vec::new();
        for (o, h, l, c) in &vals {
            results.push(ind.update(&make_bar(*o, *h, *l, *c)));
        }
        // After bar 0: buffer was empty → NaN
        assert!(results[0].is_nan());
        // After bar 1: prev window [15] → max=15
        assert!((results[1] - 15.0).abs() < 1e-10);
        // After bar 2: prev window [15,20] → max=20
        assert!((results[2] - 20.0).abs() < 1e-10);
        // After bar 3: prev window [15,20,13] → max=20
        assert!((results[3] - 20.0).abs() < 1e-10);
        // After bar 4: prev window [20,13,18] → max=20
        assert!((results[4] - 20.0).abs() < 1e-10);
    }

    #[test]
    fn test_fvg_bullish() {
        let mut ind = FvgState::new();
        // Bar 0: high=10
        ind.update(&make_bar(9.0, 10.0, 8.0, 9.5));
        // Bar 1 (middle): ignored for gap calc
        ind.update(&make_bar(10.0, 11.0, 9.5, 10.5));
        // Bar 2: low=11 — gap between bar[0].high=10 and bar[2].low=11
        let val = ind.update(&make_bar(11.5, 12.0, 11.0, 11.8));
        assert!((val - 1.0).abs() < 1e-10, "expected bullish FVG of 1.0, got {val}");
    }

    #[test]
    fn test_fvg_bearish() {
        let mut ind = FvgState::new();
        ind.update(&make_bar(11.0, 12.0, 10.0, 10.5));
        ind.update(&make_bar(10.0, 10.5, 9.0, 9.5));
        // Bar 2: high=8 — gap between bar[0].low=10 and bar[2].high=8
        let val = ind.update(&make_bar(8.5, 8.0, 7.0, 7.5));
        assert!((val - (-2.0)).abs() < 1e-10, "expected bearish FVG of -2.0, got {val}");
    }

    #[test]
    fn test_swing_break_bullish() {
        let mut ind = SwingBreakState::new(3);
        ind.update(&make_bar(8.0, 10.0, 7.0, 9.0));
        ind.update(&make_bar(8.0, 9.0, 7.0, 8.5));
        ind.update(&make_bar(8.0, 8.5, 7.0, 8.0));
        // Now bar 4 closes above the prior swing high of 10
        let val = ind.update(&make_bar(9.0, 11.0, 8.5, 10.5));
        assert!((val - 1.0).abs() < 1e-10, "expected bullish BOS, got {val}");
    }

    #[test]
    fn test_swing_break_bearish() {
        let mut ind = SwingBreakState::new(3);
        ind.update(&make_bar(6.0, 8.0, 5.0, 6.5));
        ind.update(&make_bar(6.0, 8.0, 6.0, 7.0));
        ind.update(&make_bar(6.5, 8.0, 6.0, 7.5));
        // Now bar 4 closes below the prior swing low of 5
        let val = ind.update(&make_bar(5.5, 6.0, 4.0, 4.5));
        assert!((val - (-1.0)).abs() < 1e-10, "expected bearish BOS, got {val}");
    }

    #[test]
    fn test_build_new_indicators() {
        let _ind = IndicatorEngine::build_indicator("RollingMin", &[5.0], "low").unwrap();
        let _ind = IndicatorEngine::build_indicator("RollingMax", &[5.0], "high").unwrap();
        let ind = IndicatorEngine::build_indicator("FVG", &[], "close").unwrap();
        assert!((ind.current() - 0.0).abs() < 1e-10);
        let ind = IndicatorEngine::build_indicator("SwingBreak", &[10.0], "close").unwrap();
        assert!((ind.current() - 0.0).abs() < 1e-10);
    }
}

use std::collections::{HashMap, VecDeque};

use crate::data::Bar;
use super::error::AlphaError;

pub trait IndicatorState: Send {
    fn update(&mut self, bar: &Bar) -> f64;
    fn current(&self) -> f64;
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
        let denom = if n > 1.0 { n - 1.0 } else { n }; // Bessel's correction
        let variance = self.buffer.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / denom;
        self.current = variance.sqrt();
        self.current
    }

    fn current(&self) -> f64 {
        self.current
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
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        self.current = self.buffer.iter().copied().fold(f64::INFINITY, f64::min);
        self.current
    }

    fn current(&self) -> f64 {
        self.current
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
        let val = self.get_source(bar);
        self.buffer.push_back(val);
        if self.buffer.len() > self.period {
            self.buffer.pop_front();
        }
        self.current = self.buffer.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        self.current
    }

    fn current(&self) -> f64 {
        self.current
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
            let val = state.update(bar);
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

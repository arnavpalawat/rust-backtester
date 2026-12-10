use std::collections::{HashMap, VecDeque};

use crate::data::Bar;
use crate::errors::BacktestError;
use crate::execution::order::{Order, OrderType, Side};
use crate::strategy::interface::{BarContext, FillInfo, StrategyCallback};

use super::context::EvalContext;
use super::error::AlphaError;
use super::eval::{eval, Value};
use super::indicators::IndicatorEngine;
use super::schema::{Action, AlphaFile};
use super::signal::resolve_signals;

const DEFAULT_MAX_LOOKBACK: usize = 500;

pub struct AlphaStrategy {
    file: AlphaFile,
    indicator_engine: IndicatorEngine,
    state: HashMap<String, f64>,
    params: HashMap<String, f64>,
    prev_indicator_values: HashMap<String, f64>,
    history: VecDeque<Bar>,
    max_lookback: usize,
}

impl AlphaStrategy {
    pub fn from_file(path: &str) -> Result<Self, AlphaError> {
        let file = AlphaFile::from_file(path)
            .map_err(|e| AlphaError::Validation(format!("failed to load alpha file: {e}")))?;
        Self::from_alpha_file(file)
    }

    pub fn from_json(json: &str) -> Result<Self, AlphaError> {
        let file = AlphaFile::from_json(json)?;
        Self::from_alpha_file(file)
    }

    fn from_alpha_file(file: AlphaFile) -> Result<Self, AlphaError> {
        // Resolve params to defaults
        let mut params = HashMap::new();
        for (name, def) in &file.params {
            let val = match &def.default {
                serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
                serde_json::Value::Bool(b) => if *b { 1.0 } else { 0.0 },
                _ => 0.0,
            };
            params.insert(name.clone(), val);
        }

        // Initialize state variables
        let mut state = HashMap::new();
        for (name, def) in &file.state_vars {
            let val = match &def.initial {
                serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
                serde_json::Value::Bool(b) => if *b { 1.0 } else { 0.0 },
                _ => 0.0,
            };
            state.insert(name.clone(), val);
        }

        // Build indicator engine
        let mut indicator_engine = IndicatorEngine::new();
        for (name, def) in &file.indicators {
            if def.func == "Custom" {
                // Custom indicators are computed via expression eval, not rolling state
                continue;
            }
            // Resolve constant args from params
            let mut resolved_args = Vec::new();
            for arg in &def.args {
                match arg {
                    super::expr::Expr::Literal { value } => resolved_args.push(*value),
                    super::expr::Expr::Param { name } => {
                        let val = params.get(name).copied().ok_or_else(|| {
                            AlphaError::UnknownParam(name.clone())
                        })?;
                        resolved_args.push(val);
                    }
                    _ => {
                        // For DataField source args, we pass a default
                        // The indicator will use "close" as default source
                        continue;
                    }
                }
            }
            let ind_state = IndicatorEngine::build_indicator(&def.func, &resolved_args, &def.source)?;
            indicator_engine.add(name.clone(), ind_state);
        }

        Ok(Self {
            file,
            indicator_engine,
            state,
            params,
            prev_indicator_values: HashMap::new(),
            history: VecDeque::new(),
            max_lookback: DEFAULT_MAX_LOOKBACK,
        })
    }

    pub fn with_params(mut self, overrides: HashMap<String, f64>) -> Self {
        for (k, v) in overrides {
            self.params.insert(k, v);
        }
        self
    }
}

impl StrategyCallback for AlphaStrategy {
    fn on_init(&mut self) {
        // State already initialized in from_alpha_file
    }

    fn on_bar(&mut self, ctx: &BarContext) -> Result<Vec<Order>, BacktestError> {
        let bar = &ctx.bar;

        // Update all indicators
        let indicator_values = self.indicator_engine.update_all(bar);

        // Evaluate custom indicators
        let mut all_indicator_values = indicator_values;
        for (name, def) in &self.file.indicators {
            if def.func == "Custom" {
                if let Some(ref expr) = def.expr {
                    let eval_ctx = EvalContext {
                        bar,
                        history: &self.history,
                        bar_index: ctx.bar_index,
                        params: &self.params,
                        indicator_values: &all_indicator_values,
                        prev_indicator_values: &self.prev_indicator_values,
                        state: &self.state,
                        equity: ctx.equity,
                    };
                    if let Ok(Value::Num(v)) = eval(expr, &eval_ctx) {
                        all_indicator_values.insert(name.clone(), v);
                    }
                }
            }
        }

        // Skip signal evaluation if any indicator has NaN (warmup period)
        let any_nan = all_indicator_values.values().any(|v| v.is_nan());

        // Snapshot state for eval context (avoids borrow conflicts)
        let state_snapshot = self.state.clone();

        // Build eval context
        let eval_ctx = EvalContext {
            bar,
            history: &self.history,
            bar_index: ctx.bar_index,
            params: &self.params,
            indicator_values: &all_indicator_values,
            prev_indicator_values: &self.prev_indicator_values,
            state: &state_snapshot,
            equity: ctx.equity,
        };

        // Resolve signals (skip during indicator warmup)
        let signal_result = if any_nan {
            None
        } else {
            resolve_signals(&self.file.signals, &eval_ctx)
                .map_err(|e| BacktestError::Strategy(format!("alpha eval error: {e}")))?
        };

        let mut orders = Vec::new();

        if let Some(result) = signal_result {
            // Apply state updates from signal
            for (var, val) in result.state_updates {
                self.state.insert(var, val);
            }

            // Convert action to orders
            match result.action {
                Action::Long => {
                    if ctx.position_qty <= 0.0 {
                        // Close short if any
                        if ctx.position_qty < 0.0 {
                            orders.push(Order {
                                side: Side::Buy,
                                quantity: ctx.position_qty.abs(),
                                order_type: OrderType::Market,
                                bar_index: ctx.bar_index,
                            });
                        }
                        // Compute position size
                        let size = self.compute_size(&eval_ctx, ctx.equity, bar.close);
                        if size > 0.0 {
                            orders.push(Order {
                                side: Side::Buy,
                                quantity: size,
                                order_type: OrderType::Market,
                                bar_index: ctx.bar_index,
                            });
                        }
                    }
                }
                Action::Short => {
                    if ctx.position_qty >= 0.0 {
                        // Close long if any
                        if ctx.position_qty > 0.0 {
                            orders.push(Order {
                                side: Side::Sell,
                                quantity: ctx.position_qty,
                                order_type: OrderType::Market,
                                bar_index: ctx.bar_index,
                            });
                        }
                        let size = self.compute_size(&eval_ctx, ctx.equity, bar.close);
                        if size > 0.0 {
                            orders.push(Order {
                                side: Side::Sell,
                                quantity: size,
                                order_type: OrderType::Market,
                                bar_index: ctx.bar_index,
                            });
                        }
                    }
                }
                Action::Flat => {
                    if ctx.position_qty > 0.0 {
                        orders.push(Order {
                            side: Side::Sell,
                            quantity: ctx.position_qty,
                            order_type: OrderType::Market,
                            bar_index: ctx.bar_index,
                        });
                    } else if ctx.position_qty < 0.0 {
                        orders.push(Order {
                            side: Side::Buy,
                            quantity: ctx.position_qty.abs(),
                            order_type: OrderType::Market,
                            bar_index: ctx.bar_index,
                        });
                    }
                }
                Action::ReduceHalf => {
                    if ctx.position_qty > 0.0 {
                        orders.push(Order {
                            side: Side::Sell,
                            quantity: ctx.position_qty / 2.0,
                            order_type: OrderType::Market,
                            bar_index: ctx.bar_index,
                        });
                    } else if ctx.position_qty < 0.0 {
                        orders.push(Order {
                            side: Side::Buy,
                            quantity: ctx.position_qty.abs() / 2.0,
                            order_type: OrderType::Market,
                            bar_index: ctx.bar_index,
                        });
                    }
                }
                Action::Custom(_) => {
                    // Custom sizing handled via position_sizing expr
                }
            }
        }

        // Apply unconditional state transitions using a fresh state snapshot
        let state_snapshot2 = self.state.clone();
        let eval_ctx2 = EvalContext {
            bar,
            history: &self.history,
            bar_index: ctx.bar_index,
            params: &self.params,
            indicator_values: &all_indicator_values,
            prev_indicator_values: &self.prev_indicator_values,
            state: &state_snapshot2,
            equity: ctx.equity,
        };
        for (var, expr) in &self.file.state_transitions {
            if let Ok(Value::Num(v)) = eval(expr, &eval_ctx2) {
                self.state.insert(var.clone(), v);
            }
        }

        // Store for next bar's Cross evaluation
        self.prev_indicator_values = all_indicator_values;
        self.history.push_back(bar.clone());
        if self.history.len() > self.max_lookback {
            self.history.pop_front();
        }

        Ok(orders)
    }

    fn on_order_filled(&mut self, _info: &FillInfo) {
        // Alpha strategies don't need fill callbacks
    }
}

impl AlphaStrategy {
    fn compute_size(&self, ctx: &EvalContext, equity: f64, price: f64) -> f64 {
        if let Some(ref sizing) = self.file.position_sizing {
            if let Ok(Value::Num(size)) = eval(&sizing.size_expr, ctx) {
                return size.max(0.0);
            }
        }
        // Default: use 95% of equity
        (equity * 0.95 / price).floor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;

    fn make_bar(close: f64, volume: f64) -> Bar {
        Bar {
            timestamp: NaiveDateTime::parse_from_str(
                "2024-01-01 00:00:00",
                "%Y-%m-%d %H:%M:%S",
            )
            .unwrap(),
            open: close - 0.5,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume,
        }
    }

    fn make_ctx(bar: &Bar, bar_index: usize, position_qty: f64, equity: f64) -> BarContext {
        BarContext {
            bar_index,
            bar: bar.clone(),
            cash: equity,
            position_qty,
            equity,
            history_close: vec![bar.close],
        }
    }

    #[test]
    fn test_load_golden_cross_alpha() {
        let alpha = AlphaFile::from_file("examples/golden_cross.alpha").unwrap();
        assert_eq!(alpha.metadata.name, "GoldenCross");
        assert!(alpha.params.contains_key("fast_period"));
        assert!(alpha.params.contains_key("slow_period"));
        assert!(alpha.indicators.contains_key("fast_sma"));
        assert!(alpha.indicators.contains_key("slow_sma"));
        assert!(alpha.signals.contains_key("entry_long"));
        assert!(alpha.signals.contains_key("exit_long"));
    }

    #[test]
    fn test_alpha_strategy_runs_without_crash() {
        let mut strategy =
            AlphaStrategy::from_file("examples/golden_cross.alpha").expect("failed to load");
        strategy.on_init();

        for i in 0..50 {
            let close = 100.0 + i as f64;
            let bar = make_bar(close, 1_000_000.0);
            let ctx = make_ctx(&bar, i, 0.0, 100_000.0);
            let _orders = strategy.on_bar(&ctx).unwrap();
        }
    }

    #[test]
    fn test_backtest_lit_strategy() {
        use crate::data::loader::load_csv;
        use crate::engine::backtest::BacktestEngine;
        use std::path::Path;

        // Load data
        let data = load_csv(Path::new("examples/sample_data.csv"), "%Y-%m-%d")
            .expect("failed to load sample data");
        let n_bars = data.len();

        // Load LIT alpha
        let mut strategy = AlphaStrategy::from_file("examples/lit_strategy.alpha")
            .expect("failed to load LIT alpha");

        // Run backtest
        let mut engine = BacktestEngine::new(
            data,
            100_000.0, // initial cash
            0.001,     // 0.1% commission
            0.0005,    // 0.05% slippage
            252.0,     // daily bars per year
        );

        let result = engine.run(&mut strategy).expect("backtest failed");

        // Print results
        eprintln!("\n========================================");
        eprintln!("  LIT Strategy Backtest Results");
        eprintln!("========================================");
        eprintln!("Bars:            {}", n_bars);
        eprintln!("Total Return:    {:.2}%", result.metrics.total_return_pct);
        eprintln!("Annual Return:   {:.2}%", result.metrics.annual_return_pct);
        eprintln!("Sharpe Ratio:    {:.3}", result.metrics.sharpe_ratio);
        eprintln!("Max Drawdown:    {:.2}%", result.metrics.max_drawdown_pct);
        eprintln!("Win Rate:        {:.1}%", result.metrics.win_rate);
        eprintln!("Num Trades:      {}", result.metrics.num_trades);
        eprintln!("Profit Factor:   {:.2}", result.metrics.profit_factor);
        eprintln!("----------------------------------------");
        eprintln!(
            "Equity:          {:.2} -> {:.2}",
            result.equity_curve.first().unwrap_or(&0.0),
            result.equity_curve.last().unwrap_or(&0.0),
        );

        // Diagnostic removed — see test_backtest_lit_strategy_relaxed for param tuning

        if !result.trade_log.trades.is_empty() {
            eprintln!("\nTrade Log:");
            for (i, trade) in result.trade_log.trades.iter().enumerate() {
                eprintln!(
                    "  #{}: {:?} {:.0} @ {:.2} -> PnL: ${:.2}",
                    i + 1,
                    trade.side,
                    trade.quantity,
                    trade.entry_price,
                    trade.pnl,
                );
            }
        } else {
            eprintln!("\nNo trades executed.");
            eprintln!("(Expected: sample data is daily AAPL — LIT sweep+displacement+trend");
            eprintln!(" conditions may not align on every dataset. Strategy is structurally valid.)");
        }
        eprintln!("========================================\n");

        // equity_curve has n_bars + 1 entries: initial snapshot + one per bar
        assert_eq!(result.equity_curve.len(), n_bars + 1);
    }

    #[test]
    fn test_backtest_lit_strategy_synthetic() {
        use crate::data::BarSeries;
        use crate::engine::backtest::BacktestEngine;
        use chrono::NaiveDate;

        // Build synthetic data with a clear LIT pattern:
        // Bars 0-59: gentle uptrend (establishes bullish EMA bias)
        // Bar 60: SSL sweep — wick below recent swing low, strong bullish close (displacement)
        // Bars 61+: continuation up (should trigger entry and reach TP)
        let n = 100;
        let mut timestamps = Vec::with_capacity(n);
        let mut open_v = Vec::with_capacity(n);
        let mut high_v = Vec::with_capacity(n);
        let mut low_v = Vec::with_capacity(n);
        let mut close_v = Vec::with_capacity(n);
        let mut volume_v = Vec::with_capacity(n);

        let base_date = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();

        for i in 0..n {
            // Use hour=3 (London kill zone) so session filter passes
            let ts = base_date
                .checked_add_signed(chrono::Duration::days(i as i64))
                .unwrap()
                .and_hms_opt(3, 0, 0)
                .unwrap();
            timestamps.push(ts);
            volume_v.push(1_000_000.0);

            if i < 40 {
                // Phase 1: Strong uptrend to establish bullish EMA bias
                let base = 100.0 + i as f64 * 0.6;
                open_v.push(base - 0.2);
                high_v.push(base + 1.0);
                low_v.push(base - 0.8);
                close_v.push(base + 0.3);
            } else if i < 55 {
                // Phase 2: Pullback / consolidation (brings RSI down from overbought)
                let base = 124.0 - (i - 40) as f64 * 0.5;
                open_v.push(base + 0.2);
                high_v.push(base + 0.8);
                low_v.push(base - 1.0);
                close_v.push(base - 0.3); // bearish candles → RSI drops
            } else if i < 60 {
                // Phase 3: Stabilization near the lows (swing low forms ~116)
                let base = 116.5 + (i - 55) as f64 * 0.2;
                open_v.push(base);
                high_v.push(base + 0.6);
                low_v.push(base - 0.8);
                close_v.push(base + 0.1);
            } else if i == 60 {
                // THE LIT SWEEP BAR:
                // Wick sweeps below the swing low ~115.7 (SSL sweep)
                // But closes ABOVE with a strong bullish body (displacement)
                open_v.push(116.5);
                high_v.push(120.0);
                low_v.push(114.5); // sweeps below the ~115.7 lows
                close_v.push(119.5); // body = 3.0, strong bullish
            } else {
                // Phase 4: Post-sweep continuation uptrend
                let base = 120.0 + (i - 61) as f64 * 0.4;
                open_v.push(base - 0.2);
                high_v.push(base + 1.0);
                low_v.push(base - 0.5);
                close_v.push(base + 0.3);
            }
        }

        let data = BarSeries {
            timestamps,
            open: open_v,
            high: high_v,
            low: low_v,
            close: close_v,
            volume: volume_v,
        };

        let mut strategy = AlphaStrategy::from_file("examples/lit_strategy.alpha")
            .expect("failed to load LIT alpha");

        let mut engine = BacktestEngine::new(data, 100_000.0, 0.001, 0.0005, 252.0);
        let result = engine.run(&mut strategy).expect("backtest failed");

        eprintln!("\n========================================");
        eprintln!("  LIT Strategy (Synthetic LIT Pattern)");
        eprintln!("========================================");
        eprintln!("Bars:            {}", n);
        eprintln!("Total Return:    {:.2}%", result.metrics.total_return_pct);
        eprintln!("Sharpe Ratio:    {:.3}", result.metrics.sharpe_ratio);
        eprintln!("Max Drawdown:    {:.2}%", result.metrics.max_drawdown_pct);
        eprintln!("Win Rate:        {:.1}%", result.metrics.win_rate);
        eprintln!("Num Trades:      {}", result.metrics.num_trades);
        eprintln!("Profit Factor:   {:.2}", result.metrics.profit_factor);
        eprintln!("----------------------------------------");
        eprintln!(
            "Equity:          {:.2} -> {:.2}",
            result.equity_curve.first().unwrap_or(&0.0),
            result.equity_curve.last().unwrap_or(&0.0),
        );

        if !result.trade_log.trades.is_empty() {
            eprintln!("\nTrade Log:");
            for (i, trade) in result.trade_log.trades.iter().enumerate() {
                eprintln!(
                    "  #{}: {:?} {:.0} @ {:.2} -> PnL: ${:.2}",
                    i + 1,
                    trade.side,
                    trade.quantity,
                    trade.entry_price,
                    trade.pnl,
                );
            }
        } else {
            eprintln!("\nNo trades on synthetic data.");
        }
        eprintln!("========================================\n");

        // equity_curve has n + 1 entries: initial snapshot + one per bar
        assert_eq!(result.equity_curve.len(), n + 1);
    }

    #[test]
    fn test_simple_alpha_signal() {
        let json = r#"{
            "alpha_version": "1.0",
            "metadata": { "name": "SimpleTest", "author": "", "description": "", "universe": [] },
            "params": {},
            "state_vars": {},
            "indicators": {},
            "signals": {
                "buy_signal": {
                    "priority": 1,
                    "condition": {
                        "type": "Compare",
                        "op": "Gt",
                        "left": { "type": "DataField", "field": "close" },
                        "right": { "type": "Literal", "value": 105.0 }
                    },
                    "action": "Long",
                    "state_updates": {}
                }
            },
            "state_transitions": {},
            "position_sizing": null
        }"#;

        let mut strategy = AlphaStrategy::from_json(json).expect("failed to parse");
        strategy.on_init();

        // Below threshold
        let bar1 = make_bar(100.0, 1000.0);
        let ctx1 = make_ctx(&bar1, 0, 0.0, 100_000.0);
        let orders1 = strategy.on_bar(&ctx1).unwrap();
        assert!(orders1.is_empty(), "should not buy when close=100");

        // Above threshold
        let bar2 = make_bar(110.0, 1000.0);
        let ctx2 = make_ctx(&bar2, 1, 0.0, 100_000.0);
        let orders2 = strategy.on_bar(&ctx2).unwrap();
        assert!(!orders2.is_empty(), "should buy when close=110");
        assert_eq!(orders2[0].side, Side::Buy);
    }

}

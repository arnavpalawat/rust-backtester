use std::collections::HashMap;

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

pub struct AlphaStrategy {
    file: AlphaFile,
    indicator_engine: IndicatorEngine,
    state: HashMap<String, f64>,
    params: HashMap<String, f64>,
    prev_indicator_values: HashMap<String, f64>,
    history: Vec<Bar>,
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
            let ind_state = IndicatorEngine::build_indicator(&def.func, &resolved_args)?;
            indicator_engine.add(name.clone(), ind_state);
        }

        Ok(Self {
            file,
            indicator_engine,
            state,
            params,
            prev_indicator_values: HashMap::new(),
            history: Vec::new(),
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

        // Resolve signals
        let signal_result = resolve_signals(&self.file.signals, &eval_ctx)
            .map_err(|e| BacktestError::Strategy(format!("alpha eval error: {e}")))?;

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
        self.history.push(bar.clone());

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

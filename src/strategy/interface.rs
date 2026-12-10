use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::data::Bar;
use crate::errors::BacktestError;
use crate::execution::order::{Order, OrderType, Side};

#[derive(Debug, Clone)]
pub struct BarContext {
    pub bar_index: usize,
    pub bar: Bar,
    pub cash: f64,
    pub position_qty: f64,
    pub equity: f64,
    pub history_close: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct FillInfo {
    pub side: String,
    pub quantity: f64,
    pub price: f64,
    pub commission: f64,
}

pub trait StrategyCallback {
    fn on_init(&mut self) {}
    fn on_bar(&mut self, ctx: &BarContext) -> Result<Vec<Order>, BacktestError>;
    fn on_order_filled(&mut self, _info: &FillInfo) {}
    /// Maximum number of historical bars to retain. Override to increase if
    /// your strategy needs deeper lookback.
    fn max_lookback(&self) -> usize {
        500
    }
}

pub struct PyStrategy {
    py_obj: PyObject,
}

impl PyStrategy {
    pub fn new(py_obj: PyObject) -> Self {
        Self { py_obj }
    }
}

impl StrategyCallback for PyStrategy {
    fn on_init(&mut self) {
        Python::with_gil(|py| {
            if let Err(e) = self.py_obj.call_method0(py, "on_init") {
                eprintln!("Warning: on_init failed: {e}");
            }
        });
    }

    fn on_bar(&mut self, ctx: &BarContext) -> Result<Vec<Order>, BacktestError> {
        Python::with_gil(|py| {
            let ctx_dict = PyDict::new(py);
            ctx_dict.set_item("bar_index", ctx.bar_index).unwrap();
            ctx_dict
                .set_item("timestamp", ctx.bar.timestamp.to_string())
                .unwrap();
            ctx_dict.set_item("open", ctx.bar.open).unwrap();
            ctx_dict.set_item("high", ctx.bar.high).unwrap();
            ctx_dict.set_item("low", ctx.bar.low).unwrap();
            ctx_dict.set_item("close", ctx.bar.close).unwrap();
            ctx_dict.set_item("volume", ctx.bar.volume).unwrap();
            ctx_dict.set_item("cash", ctx.cash).unwrap();
            ctx_dict.set_item("position_qty", ctx.position_qty).unwrap();
            ctx_dict.set_item("equity", ctx.equity).unwrap();
            ctx_dict
                .set_item("history_close", &ctx.history_close)
                .unwrap();

            let result = self
                .py_obj
                .call_method1(py, "on_bar", (ctx_dict,))
                .map_err(|e| BacktestError::Strategy(format!("on_bar failed: {e}")))?;

            let orders_list: Vec<Bound<'_, PyDict>> = result
                .extract(py)
                .map_err(|e| BacktestError::Strategy(format!("on_bar must return list of dicts: {e}")))?;

            let mut orders = Vec::new();
            for order_dict in &orders_list {
                let side_str: String = order_dict
                    .get_item("side")
                    .map_err(|e| BacktestError::Strategy(format!("missing 'side': {e}")))?
                    .ok_or_else(|| BacktestError::Strategy("missing 'side' key".into()))?
                    .extract()
                    .map_err(|e| BacktestError::Strategy(format!("invalid 'side': {e}")))?;

                let side = match side_str.as_str() {
                    "buy" => Side::Buy,
                    "sell" => Side::Sell,
                    other => {
                        return Err(BacktestError::Strategy(format!(
                            "invalid side '{other}', expected 'buy' or 'sell'"
                        )))
                    }
                };

                let quantity: f64 = order_dict
                    .get_item("quantity")
                    .map_err(|e| BacktestError::Strategy(format!("missing 'quantity': {e}")))?
                    .ok_or_else(|| BacktestError::Strategy("missing 'quantity' key".into()))?
                    .extract()
                    .map_err(|e| BacktestError::Strategy(format!("invalid 'quantity': {e}")))?;

                let order_type_str: String = order_dict
                    .get_item("type")
                    .unwrap_or(None)
                    .map(|v| v.extract().unwrap_or_else(|_| "market".to_string()))
                    .unwrap_or_else(|| "market".to_string());

                let order_type = match order_type_str.as_str() {
                    "market" => OrderType::Market,
                    "limit" => {
                        let price: f64 = order_dict
                            .get_item("price")
                            .map_err(|e| BacktestError::Strategy(format!("limit order missing 'price': {e}")))?
                            .ok_or_else(|| {
                                BacktestError::Strategy("limit order missing 'price' key".into())
                            })?
                            .extract()
                            .map_err(|e| BacktestError::Strategy(format!("invalid 'price': {e}")))?;
                        OrderType::Limit { price }
                    }
                    other => {
                        return Err(BacktestError::Strategy(format!(
                            "invalid order type '{other}', expected 'market' or 'limit'"
                        )))
                    }
                };

                orders.push(Order {
                    side,
                    quantity,
                    order_type,
                    bar_index: ctx.bar_index,
                });
            }

            Ok(orders)
        })
    }

    fn on_order_filled(&mut self, info: &FillInfo) {
        Python::with_gil(|py| {
            let fill_dict = PyDict::new(py);
            fill_dict.set_item("side", &info.side).unwrap();
            fill_dict.set_item("quantity", info.quantity).unwrap();
            fill_dict.set_item("price", info.price).unwrap();
            fill_dict.set_item("commission", info.commission).unwrap();

            if let Err(e) = self.py_obj.call_method1(py, "on_order_filled", (fill_dict,)) {
                eprintln!("Warning: on_order_filled failed: {e}");
            }
        });
    }
}

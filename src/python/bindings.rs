use std::path::Path;

use pyo3::prelude::*;
use pyo3::types::PyDict;

use std::collections::HashMap;

use crate::alpha::strategy::AlphaStrategy;
use crate::data::loader::load_csv;
use crate::engine::backtest::{BacktestEngine, BacktestResult};
use crate::stats::trade_log::TradeRecord;
use crate::strategy::interface::PyStrategy;

#[pyclass]
pub struct Backtester {
    csv_path: String,
    initial_cash: f64,
    commission: f64,
    slippage: f64,
    timestamp_format: String,
    bars_per_year: f64,
}

#[pymethods]
impl Backtester {
    #[new]
    #[pyo3(signature = (csv_path, initial_cash=100_000.0, commission=0.001, slippage=0.0005, timestamp_format="%Y-%m-%d", bars_per_year=252.0))]
    fn new(
        csv_path: &str,
        initial_cash: f64,
        commission: f64,
        slippage: f64,
        timestamp_format: &str,
        bars_per_year: f64,
    ) -> Self {
        Self {
            csv_path: csv_path.to_string(),
            initial_cash,
            commission,
            slippage,
            timestamp_format: timestamp_format.to_string(),
            bars_per_year,
        }
    }

    fn run(&self, py: Python, strategy: PyObject) -> PyResult<PyBacktestResult> {
        let data = load_csv(Path::new(&self.csv_path), &self.timestamp_format)?;

        let mut engine = BacktestEngine::new(
            data,
            self.initial_cash,
            self.commission,
            self.slippage,
            self.bars_per_year,
        );

        let mut py_strategy = PyStrategy::new(strategy);
        let result = engine.run(&mut py_strategy)?;

        Ok(PyBacktestResult::from_result(result))
    }

    /// Run a backtest using an alpha file (JSON strategy definition).
    /// The entire strategy runs in Rust with zero Python overhead.
    #[pyo3(signature = (alpha_path, param_overrides=None))]
    fn run_alpha(
        &self,
        alpha_path: &str,
        param_overrides: Option<HashMap<String, f64>>,
    ) -> PyResult<PyBacktestResult> {
        let data = load_csv(Path::new(&self.csv_path), &self.timestamp_format)?;

        let mut engine = BacktestEngine::new(
            data,
            self.initial_cash,
            self.commission,
            self.slippage,
            self.bars_per_year,
        );

        let mut strategy = AlphaStrategy::from_file(alpha_path)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("{e}")))?;

        if let Some(overrides) = param_overrides {
            strategy = strategy.with_params(overrides);
        }

        let result = engine.run(&mut strategy)?;

        Ok(PyBacktestResult::from_result(result))
    }

    /// Run a backtest using an alpha JSON string.
    #[pyo3(signature = (alpha_json, param_overrides=None))]
    fn run_alpha_json(
        &self,
        alpha_json: &str,
        param_overrides: Option<HashMap<String, f64>>,
    ) -> PyResult<PyBacktestResult> {
        let data = load_csv(Path::new(&self.csv_path), &self.timestamp_format)?;

        let mut engine = BacktestEngine::new(
            data,
            self.initial_cash,
            self.commission,
            self.slippage,
            self.bars_per_year,
        );

        let mut strategy = AlphaStrategy::from_json(alpha_json)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("{e}")))?;

        if let Some(overrides) = param_overrides {
            strategy = strategy.with_params(overrides);
        }

        let result = engine.run(&mut strategy)?;

        Ok(PyBacktestResult::from_result(result))
    }
}

#[pyclass]
pub struct PyBacktestResult {
    #[pyo3(get)]
    pub total_return_pct: f64,
    #[pyo3(get)]
    pub annual_return_pct: f64,
    #[pyo3(get)]
    pub sharpe_ratio: f64,
    #[pyo3(get)]
    pub max_drawdown_pct: f64,
    #[pyo3(get)]
    pub win_rate: f64,
    #[pyo3(get)]
    pub num_trades: usize,
    #[pyo3(get)]
    pub profit_factor: f64,
    equity_curve_data: Vec<f64>,
    trade_records: Vec<TradeRecord>,
}

impl PyBacktestResult {
    fn from_result(result: BacktestResult) -> Self {
        Self {
            total_return_pct: result.metrics.total_return_pct,
            annual_return_pct: result.metrics.annual_return_pct,
            sharpe_ratio: result.metrics.sharpe_ratio,
            max_drawdown_pct: result.metrics.max_drawdown_pct,
            win_rate: result.metrics.win_rate,
            num_trades: result.metrics.num_trades,
            profit_factor: result.metrics.profit_factor,
            equity_curve_data: result.equity_curve,
            trade_records: result.trade_log.trades,
        }
    }
}

#[pymethods]
impl PyBacktestResult {
    fn equity_curve(&self) -> Vec<f64> {
        self.equity_curve_data.clone()
    }

    fn trades(&self, py: Python) -> PyResult<PyObject> {
        let list: Vec<Bound<'_, PyDict>> = self
            .trade_records
            .iter()
            .map(|t| {
                let d = PyDict::new(py);
                d.set_item("entry_bar", t.entry_bar).unwrap();
                d.set_item("exit_bar", t.exit_bar).unwrap();
                d.set_item(
                    "side",
                    match t.side {
                        crate::execution::order::Side::Buy => "buy",
                        crate::execution::order::Side::Sell => "sell",
                    },
                )
                .unwrap();
                d.set_item("quantity", t.quantity).unwrap();
                d.set_item("entry_price", t.entry_price).unwrap();
                d.set_item("exit_price", t.exit_price).unwrap();
                d.set_item("pnl", t.pnl).unwrap();
                d.set_item("commission", t.commission).unwrap();
                d
            })
            .collect();
        Ok(list.into_pyobject(py)?.into())
    }

    fn __repr__(&self) -> String {
        format!(
            "BacktestResult(\n  total_return: {:.2}%\n  annual_return: {:.2}%\n  sharpe_ratio: {:.3}\n  max_drawdown: {:.2}%\n  win_rate: {:.1}%\n  trades: {}\n  profit_factor: {:.2}\n)",
            self.total_return_pct,
            self.annual_return_pct,
            self.sharpe_ratio,
            self.max_drawdown_pct,
            self.win_rate,
            self.num_trades,
            self.profit_factor,
        )
    }
}

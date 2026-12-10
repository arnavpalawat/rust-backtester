use std::collections::VecDeque;

use crate::data::BarSeries;
use crate::engine::event::Event;
use crate::errors::BacktestError;
use crate::execution::broker::SimulatedBroker;
use crate::execution::order::Side;
use crate::portfolio::Portfolio;
use crate::stats::metrics::BacktestMetrics;
use crate::stats::trade_log::TradeLog;
use crate::strategy::interface::{BarContext, FillInfo, StrategyCallback};

pub struct BacktestResult {
    pub equity_curve: Vec<f64>,
    pub trade_log: TradeLog,
    pub metrics: BacktestMetrics,
}

pub struct BacktestEngine {
    data: BarSeries,
    broker: SimulatedBroker,
    portfolio: Portfolio,
    trade_log: TradeLog,
    bars_per_year: f64,
}

impl BacktestEngine {
    pub fn new(
        data: BarSeries,
        initial_cash: f64,
        commission_rate: f64,
        slippage_pct: f64,
        bars_per_year: f64,
    ) -> Self {
        Self {
            data,
            broker: SimulatedBroker::new(commission_rate, slippage_pct),
            portfolio: Portfolio::new(initial_cash),
            trade_log: TradeLog::new(),
            bars_per_year,
        }
    }

    pub fn run(
        &mut self,
        strategy: &mut dyn StrategyCallback,
    ) -> Result<BacktestResult, BacktestError> {
        strategy.on_init();

        let max_lookback = strategy.max_lookback();
        let mut event_queue: VecDeque<Event> = VecDeque::new();
        let mut history_close: VecDeque<f64> = VecDeque::with_capacity(max_lookback + 1);

        // Snapshot initial equity before the loop
        self.portfolio.snapshot_equity();

        for i in 0..self.data.len() {
            let bar = self.data.get(i).unwrap();

            // Update portfolio with current market price
            self.portfolio.update_market_value(&bar);

            // Build context for strategy (history_close does NOT include current bar — no look-ahead)
            // Use make_contiguous() to get a slice view — O(max_lookback) instead of O(n)
            let close_slice = history_close.make_contiguous();
            let ctx = BarContext {
                bar_index: i,
                bar: bar.clone(),
                cash: self.portfolio.cash,
                position_qty: self.portfolio.position.quantity,
                equity: self.portfolio.equity(),
                history_close: close_slice.to_vec(),
            };

            // Call strategy
            let orders = strategy.on_bar(&ctx)?;

            // Push current bar's close AFTER strategy sees it (strategy uses bar.close directly)
            history_close.push_back(bar.close);
            if history_close.len() > max_lookback {
                history_close.pop_front();
            }

            // Queue orders
            for order in orders {
                event_queue.push_back(Event::OrderSubmitted(order));
            }

            // Process events
            while let Some(event) = event_queue.pop_front() {
                match event {
                    Event::OrderSubmitted(order) => {
                        if let Some(fill) = self.broker.process_order(&order, &bar) {
                            event_queue.push_back(Event::OrderFilled(fill));
                        }
                    }
                    Event::OrderFilled(fill) => {
                        // Skip fills that would cause insufficient funds/position
                        if let Err(_) = self.portfolio.apply_fill(&fill) {
                            continue;
                        }
                        self.trade_log.record_fill(&fill);

                        let info = FillInfo {
                            side: match fill.side {
                                Side::Buy => "buy".to_string(),
                                Side::Sell => "sell".to_string(),
                            },
                            quantity: fill.fill_quantity,
                            price: fill.fill_price,
                            commission: fill.commission,
                        };
                        strategy.on_order_filled(&info);
                    }
                    Event::MarketData { .. } => {}
                }
            }

            // Snapshot equity after all events processed
            self.portfolio.snapshot_equity();
        }

        let metrics = BacktestMetrics::compute(
            &self.portfolio.equity_curve,
            &self.trade_log,
            self.bars_per_year,
        );

        Ok(BacktestResult {
            equity_curve: self.portfolio.equity_curve.clone(),
            trade_log: self.trade_log.clone(),
            metrics,
        })
    }
}

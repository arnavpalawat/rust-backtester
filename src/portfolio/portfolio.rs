use crate::data::Bar;
use crate::errors::BacktestError;
use crate::execution::order::{Fill, Side};

#[derive(Debug, Clone)]
pub struct Position {
    pub quantity: f64,
    pub avg_entry_price: f64,
    pub realized_pnl: f64,
}

impl Position {
    pub fn new() -> Self {
        Self {
            quantity: 0.0,
            avg_entry_price: 0.0,
            realized_pnl: 0.0,
        }
    }

    pub fn market_value(&self, price: f64) -> f64 {
        self.quantity * price
    }
}

#[derive(Debug, Clone)]
pub struct Portfolio {
    pub cash: f64,
    pub position: Position,
    pub equity_curve: Vec<f64>,
    last_price: f64,
}

impl Portfolio {
    pub fn new(initial_cash: f64) -> Self {
        Self {
            cash: initial_cash,
            position: Position::new(),
            equity_curve: Vec::new(),
            last_price: 0.0,
        }
    }

    pub fn equity(&self) -> f64 {
        self.cash + self.position.market_value(self.last_price)
    }

    pub fn update_market_value(&mut self, bar: &Bar) {
        self.last_price = bar.close;
    }

    pub fn snapshot_equity(&mut self) {
        self.equity_curve.push(self.equity());
    }

    pub fn apply_fill(&mut self, fill: &Fill) -> Result<(), BacktestError> {
        match fill.side {
            Side::Buy => {
                let cost = fill.fill_price * fill.fill_quantity + fill.commission;
                if self.cash < cost {
                    return Err(BacktestError::InsufficientFunds {
                        need: cost,
                        have: self.cash,
                    });
                }
                self.cash -= cost;

                let total_qty = self.position.quantity + fill.fill_quantity;
                if total_qty > 0.0 {
                    self.position.avg_entry_price = (self.position.avg_entry_price
                        * self.position.quantity
                        + fill.fill_price * fill.fill_quantity)
                        / total_qty;
                }
                self.position.quantity = total_qty;
            }
            Side::Sell => {
                if self.position.quantity < fill.fill_quantity - 1e-10 {
                    return Err(BacktestError::InsufficientPosition {
                        need: fill.fill_quantity,
                        have: self.position.quantity,
                    });
                }

                let proceeds = fill.fill_price * fill.fill_quantity - fill.commission;
                self.cash += proceeds;

                // Commission already deducted from proceeds; don't double-count in PnL
                let pnl = (fill.fill_price - self.position.avg_entry_price) * fill.fill_quantity;
                self.position.realized_pnl += pnl;
                self.position.quantity -= fill.fill_quantity;

                if self.position.quantity.abs() < 1e-10 {
                    self.position.quantity = 0.0;
                    self.position.avg_entry_price = 0.0;
                }
            }
        }
        Ok(())
    }
}

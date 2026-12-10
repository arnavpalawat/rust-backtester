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
        // Signed fill quantity: positive for Buy, negative for Sell
        let signed_qty = match fill.side {
            Side::Buy => fill.fill_quantity,
            Side::Sell => -fill.fill_quantity,
        };

        let old_qty = self.position.quantity;
        let new_qty = old_qty + signed_qty;

        // Determine if this fill reduces (closes) or increases (opens) the position,
        // or flips it (does both).
        let same_direction = (old_qty >= 0.0 && signed_qty > 0.0) || (old_qty <= 0.0 && signed_qty < 0.0);

        if old_qty.abs() < 1e-10 || same_direction {
            // ---- Opening / increasing position ----
            // Cash: buying costs money, selling short provides proceeds
            let cash_delta = -(fill.fill_price * fill.fill_quantity) * signed_qty.signum() - fill.commission;
            if self.cash + cash_delta < -1e-10 {
                return Err(BacktestError::InsufficientFunds {
                    need: -(cash_delta),
                    have: self.cash,
                });
            }
            self.cash += cash_delta;

            // Weighted average entry price
            if new_qty.abs() > 1e-10 {
                self.position.avg_entry_price = (self.position.avg_entry_price * old_qty.abs()
                    + fill.fill_price * fill.fill_quantity)
                    / new_qty.abs();
            }
            self.position.quantity = new_qty;
        } else {
            // Position is being reduced, closed, or flipped
            let close_qty = old_qty.abs().min(fill.fill_quantity); // always positive
            let open_qty = fill.fill_quantity - close_qty;         // remainder for flip

            // ---- Close portion ----
            let pnl = if old_qty > 0.0 {
                // Was long, selling to close: PnL = (fill - entry) * qty
                (fill.fill_price - self.position.avg_entry_price) * close_qty
            } else {
                // Was short, buying to close: PnL = (entry - fill) * qty
                (self.position.avg_entry_price - fill.fill_price) * close_qty
            };
            self.position.realized_pnl += pnl;

            // Cash from closing: selling gives proceeds, buying costs money
            let close_cash_delta = match fill.side {
                Side::Buy => -(fill.fill_price * close_qty),
                Side::Sell => fill.fill_price * close_qty,
            };
            self.cash += close_cash_delta;

            // After closing, reduce position toward zero
            let after_close_qty = if old_qty > 0.0 {
                old_qty - close_qty
            } else {
                old_qty + close_qty
            };

            if open_qty > 1e-10 {
                // ---- Flip: open new position in opposite direction ----
                let open_cash_delta = match fill.side {
                    Side::Buy => -(fill.fill_price * open_qty),
                    Side::Sell => fill.fill_price * open_qty,
                };
                self.cash += open_cash_delta;
                self.position.avg_entry_price = fill.fill_price;
                self.position.quantity = if signed_qty > 0.0 { open_qty } else { -open_qty };
            } else {
                // Fully closed or partially reduced
                self.position.quantity = after_close_qty;
                if self.position.quantity.abs() < 1e-10 {
                    self.position.quantity = 0.0;
                    self.position.avg_entry_price = 0.0;
                }
            }

            // Commission always deducted
            self.cash -= fill.commission;
        }

        // Clean up near-zero positions
        if self.position.quantity.abs() < 1e-10 {
            self.position.quantity = 0.0;
            self.position.avg_entry_price = 0.0;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fill(side: Side, price: f64, qty: f64) -> Fill {
        Fill {
            side,
            fill_price: price,
            fill_quantity: qty,
            commission: 0.0,
            bar_index: 0,
        }
    }

    #[test]
    fn test_open_long() {
        let mut p = Portfolio::new(100_000.0);
        p.apply_fill(&make_fill(Side::Buy, 50.0, 100.0)).unwrap();
        assert_eq!(p.position.quantity, 100.0);
        assert!((p.position.avg_entry_price - 50.0).abs() < 1e-10);
        assert!((p.cash - 95_000.0).abs() < 1e-10);
        assert!((p.position.realized_pnl - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_close_long() {
        let mut p = Portfolio::new(100_000.0);
        p.apply_fill(&make_fill(Side::Buy, 50.0, 100.0)).unwrap();
        p.apply_fill(&make_fill(Side::Sell, 60.0, 100.0)).unwrap();
        assert_eq!(p.position.quantity, 0.0);
        // PnL = (60 - 50) * 100 = 1000
        assert!((p.position.realized_pnl - 1000.0).abs() < 1e-10);
        // Cash: 100000 - 5000 + 6000 = 101000
        assert!((p.cash - 101_000.0).abs() < 1e-10);
    }

    #[test]
    fn test_open_short() {
        let mut p = Portfolio::new(100_000.0);
        p.apply_fill(&make_fill(Side::Sell, 50.0, 100.0)).unwrap();
        assert_eq!(p.position.quantity, -100.0);
        assert!((p.position.avg_entry_price - 50.0).abs() < 1e-10);
        // Selling short: cash increases by proceeds
        assert!((p.cash - 105_000.0).abs() < 1e-10);
    }

    #[test]
    fn test_close_short() {
        let mut p = Portfolio::new(100_000.0);
        p.apply_fill(&make_fill(Side::Sell, 50.0, 100.0)).unwrap();
        p.apply_fill(&make_fill(Side::Buy, 40.0, 100.0)).unwrap();
        assert_eq!(p.position.quantity, 0.0);
        // PnL = (50 - 40) * 100 = 1000
        assert!((p.position.realized_pnl - 1000.0).abs() < 1e-10);
        // Cash: 100000 + 5000 - 4000 = 101000
        assert!((p.cash - 101_000.0).abs() < 1e-10);
    }

    #[test]
    fn test_flip_long_to_short() {
        let mut p = Portfolio::new(100_000.0);
        // Open long 100 @ 50
        p.apply_fill(&make_fill(Side::Buy, 50.0, 100.0)).unwrap();
        // Sell 150 @ 60 -> close 100 long + open 50 short
        p.apply_fill(&make_fill(Side::Sell, 60.0, 150.0)).unwrap();
        assert_eq!(p.position.quantity, -50.0);
        assert!((p.position.avg_entry_price - 60.0).abs() < 1e-10);
        // PnL from closing long = (60 - 50) * 100 = 1000
        assert!((p.position.realized_pnl - 1000.0).abs() < 1e-10);
        // Cash: 100000 - 5000 (buy) + 9000 (sell 150 @ 60) = 104000
        // Breakdown: close 100 @ 60 = +6000, open short 50 @ 60 = +3000
        assert!((p.cash - 104_000.0).abs() < 1e-10);
    }

    #[test]
    fn test_flip_short_to_long() {
        let mut p = Portfolio::new(100_000.0);
        // Open short 100 @ 50
        p.apply_fill(&make_fill(Side::Sell, 50.0, 100.0)).unwrap();
        // Buy 150 @ 40 -> close 100 short + open 50 long
        p.apply_fill(&make_fill(Side::Buy, 40.0, 150.0)).unwrap();
        assert_eq!(p.position.quantity, 50.0);
        assert!((p.position.avg_entry_price - 40.0).abs() < 1e-10);
        // PnL from closing short = (50 - 40) * 100 = 1000
        assert!((p.position.realized_pnl - 1000.0).abs() < 1e-10);
        // Cash: 100000 + 5000 (short) - 6000 (buy 150 @ 40) = 99000
        // Breakdown: close 100 @ 40 = -4000, open long 50 @ 40 = -2000
        assert!((p.cash - 99_000.0).abs() < 1e-10);
    }
}

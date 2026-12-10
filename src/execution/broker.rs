use crate::data::Bar;
use crate::execution::order::{Fill, Order, OrderType, Side};

pub struct SimulatedBroker {
    pub commission_rate: f64,
    pub slippage_pct: f64,
}

impl SimulatedBroker {
    pub fn new(commission_rate: f64, slippage_pct: f64) -> Self {
        Self {
            commission_rate,
            slippage_pct,
        }
    }

    pub fn process_order(&self, order: &Order, bar: &Bar) -> Option<Fill> {
        // Reject invalid quantities
        if order.quantity <= 0.0 || !order.quantity.is_finite() {
            return None;
        }

        let (fill_price, filled) = match order.order_type {
            OrderType::Market => {
                let slippage = match order.side {
                    Side::Buy => 1.0 + self.slippage_pct,
                    Side::Sell => 1.0 - self.slippage_pct,
                };
                (bar.open * slippage, true)
            }
            OrderType::Limit { price } => match order.side {
                Side::Buy => {
                    if bar.low <= price {
                        // Gap-through: if market opens below limit, fill at open
                        let fill_px = price.min(bar.open);
                        (fill_px, true)
                    } else {
                        (0.0, false)
                    }
                }
                Side::Sell => {
                    if bar.high >= price {
                        // Gap-through: if market opens above limit, fill at open
                        let fill_px = price.max(bar.open);
                        (fill_px, true)
                    } else {
                        (0.0, false)
                    }
                }
            },
        };

        if !filled {
            return None;
        }

        let commission = fill_price * order.quantity * self.commission_rate;

        Some(Fill {
            side: order.side,
            fill_price,
            fill_quantity: order.quantity,
            commission,
            bar_index: order.bar_index,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDateTime;

    fn make_bar(open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            timestamp: NaiveDateTime::from_timestamp_opt(0, 0).unwrap(),
            open,
            high,
            low,
            close,
            volume: 1000.0,
        }
    }

    fn make_order(side: Side, qty: f64, order_type: OrderType) -> Order {
        Order {
            side,
            quantity: qty,
            order_type,
            bar_index: 0,
        }
    }

    // --- Bug 6: Infinity rejection ---

    #[test]
    fn test_reject_infinity_quantity() {
        let broker = SimulatedBroker::new(0.001, 0.0);
        let bar = make_bar(100.0, 105.0, 95.0, 102.0);
        let order = make_order(Side::Buy, f64::INFINITY, OrderType::Market);
        assert!(broker.process_order(&order, &bar).is_none());
    }

    #[test]
    fn test_reject_neg_infinity_quantity() {
        let broker = SimulatedBroker::new(0.001, 0.0);
        let bar = make_bar(100.0, 105.0, 95.0, 102.0);
        // Negative infinity is also <= 0 but let's confirm it's rejected
        let order = make_order(Side::Buy, f64::NEG_INFINITY, OrderType::Market);
        assert!(broker.process_order(&order, &bar).is_none());
    }

    #[test]
    fn test_reject_nan_quantity() {
        let broker = SimulatedBroker::new(0.001, 0.0);
        let bar = make_bar(100.0, 105.0, 95.0, 102.0);
        let order = make_order(Side::Buy, f64::NAN, OrderType::Market);
        assert!(broker.process_order(&order, &bar).is_none());
    }

    // --- Bug 10: Limit order gap-through ---

    #[test]
    fn test_buy_limit_gap_through() {
        let broker = SimulatedBroker::new(0.0, 0.0);
        // Limit buy at 100, but market gaps down and opens at 90
        let bar = make_bar(90.0, 95.0, 85.0, 92.0);
        let order = make_order(Side::Buy, 10.0, OrderType::Limit { price: 100.0 });
        let fill = broker.process_order(&order, &bar).unwrap();
        // Should fill at open (90), not at limit (100)
        assert!((fill.fill_price - 90.0).abs() < 1e-10);
    }

    #[test]
    fn test_buy_limit_no_gap() {
        let broker = SimulatedBroker::new(0.0, 0.0);
        // Limit buy at 95, open at 100, low touches 94
        let bar = make_bar(100.0, 105.0, 94.0, 102.0);
        let order = make_order(Side::Buy, 10.0, OrderType::Limit { price: 95.0 });
        let fill = broker.process_order(&order, &bar).unwrap();
        // Open is above limit, so fill at limit price
        assert!((fill.fill_price - 95.0).abs() < 1e-10);
    }

    #[test]
    fn test_sell_limit_gap_through() {
        let broker = SimulatedBroker::new(0.0, 0.0);
        // Limit sell at 100, but market gaps up and opens at 110
        let bar = make_bar(110.0, 115.0, 105.0, 112.0);
        let order = make_order(Side::Sell, 10.0, OrderType::Limit { price: 100.0 });
        let fill = broker.process_order(&order, &bar).unwrap();
        // Should fill at open (110), not at limit (100)
        assert!((fill.fill_price - 110.0).abs() < 1e-10);
    }

    #[test]
    fn test_sell_limit_no_gap() {
        let broker = SimulatedBroker::new(0.0, 0.0);
        // Limit sell at 105, open at 100, high touches 106
        let bar = make_bar(100.0, 106.0, 98.0, 102.0);
        let order = make_order(Side::Sell, 10.0, OrderType::Limit { price: 105.0 });
        let fill = broker.process_order(&order, &bar).unwrap();
        // Open is below limit, so fill at limit price
        assert!((fill.fill_price - 105.0).abs() < 1e-10);
    }
}

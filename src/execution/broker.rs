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
        if order.quantity <= 0.0 || order.quantity.is_nan() {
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
                        (price, true)
                    } else {
                        (0.0, false)
                    }
                }
                Side::Sell => {
                    if bar.high >= price {
                        (price, true)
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

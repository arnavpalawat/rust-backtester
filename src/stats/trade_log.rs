use crate::execution::order::{Fill, Side};

#[derive(Debug, Clone)]
pub struct TradeRecord {
    pub entry_bar: usize,
    pub exit_bar: usize,
    pub side: Side,
    pub quantity: f64,
    pub entry_price: f64,
    pub exit_price: f64,
    pub pnl: f64,
    pub commission: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TradeLog {
    pub trades: Vec<TradeRecord>,
    pending_entry: Option<PendingEntry>,
}

#[derive(Debug, Clone)]
struct PendingEntry {
    bar_index: usize,
    side: Side,
    quantity: f64,
    price: f64,
    commission: f64,
}

impl TradeLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_fill(&mut self, fill: &Fill) {
        match &self.pending_entry {
            None => {
                // Opening a new position
                self.pending_entry = Some(PendingEntry {
                    bar_index: fill.bar_index,
                    side: fill.side,
                    quantity: fill.fill_quantity,
                    price: fill.fill_price,
                    commission: fill.commission,
                });
            }
            Some(entry) => {
                // Closing position (opposite side)
                if fill.side != entry.side {
                    // Allocate entry commission proportionally for partial fills
                    let fill_ratio = (fill.fill_quantity / entry.quantity).min(1.0);
                    let entry_commission_share = entry.commission * fill_ratio;

                    let pnl = match entry.side {
                        Side::Buy => {
                            (fill.fill_price - entry.price) * fill.fill_quantity
                                - fill.commission
                                - entry_commission_share
                        }
                        Side::Sell => {
                            (entry.price - fill.fill_price) * fill.fill_quantity
                                - fill.commission
                                - entry_commission_share
                        }
                    };

                    self.trades.push(TradeRecord {
                        entry_bar: entry.bar_index,
                        exit_bar: fill.bar_index,
                        side: entry.side,
                        quantity: fill.fill_quantity,
                        entry_price: entry.price,
                        exit_price: fill.fill_price,
                        pnl,
                        commission: fill.commission + entry_commission_share,
                    });

                    let remaining = entry.quantity - fill.fill_quantity;
                    if remaining.abs() < 1e-10 {
                        self.pending_entry = None;
                    } else {
                        self.pending_entry = Some(PendingEntry {
                            quantity: remaining,
                            commission: entry.commission - entry_commission_share,
                            ..entry.clone()
                        });
                    }
                } else {
                    // Adding to existing position
                    let entry = self.pending_entry.as_mut().unwrap();
                    let total_qty = entry.quantity + fill.fill_quantity;
                    entry.price = (entry.price * entry.quantity
                        + fill.fill_price * fill.fill_quantity)
                        / total_qty;
                    entry.quantity = total_qty;
                    entry.commission += fill.commission;
                }
            }
        }
    }
}

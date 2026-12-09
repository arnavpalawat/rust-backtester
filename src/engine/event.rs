use crate::data::Bar;
use crate::execution::order::{Fill, Order};

#[derive(Debug, Clone)]
pub enum Event {
    MarketData { bar_index: usize, bar: Bar },
    OrderSubmitted(Order),
    OrderFilled(Fill),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OrderType {
    Market,
    Limit { price: f64 },
}

#[derive(Debug, Clone)]
pub struct Order {
    pub side: Side,
    pub quantity: f64,
    pub order_type: OrderType,
    pub bar_index: usize,
}

#[derive(Debug, Clone)]
pub struct Fill {
    pub side: Side,
    pub fill_price: f64,
    pub fill_quantity: f64,
    pub commission: f64,
    pub bar_index: usize,
}

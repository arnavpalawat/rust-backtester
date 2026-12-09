use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub enum Expr {
    Literal { value: f64 },
    LitBool { value: bool },
    LitStr { value: String },
    Param { name: String },
    DataField { field: String },
    IndicatorRef { name: String },
    StateVar { name: String },
    BinOp {
        op: BinOpKind,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    UnaryOp {
        op: UnaryOpKind,
        operand: Box<Expr>,
    },
    Compare {
        op: CmpOpKind,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    BoolOp {
        op: BoolOpKind,
        values: Vec<Expr>,
    },
    IfElse {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Cross {
        direction: CrossDirection,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Lookback {
        expr: Box<Expr>,
        periods: usize,
    },
    IndicatorCall {
        func: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Min,
    Max,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum UnaryOpKind {
    Neg,
    Abs,
    Not,
    Sqrt,
    Ln,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum CmpOpKind {
    Gt,
    Gte,
    Lt,
    Lte,
    Eq,
    Neq,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum BoolOpKind {
    And,
    Or,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum CrossDirection {
    Above,
    Below,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_literal_roundtrip() {
        let expr = Expr::Literal { value: 42.0 };
        let json = serde_json::to_string(&expr).unwrap();
        let back: Expr = serde_json::from_str(&json).unwrap();
        match back {
            Expr::Literal { value } => assert!((value - 42.0).abs() < f64::EPSILON),
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_binop_roundtrip() {
        let expr = Expr::BinOp {
            op: BinOpKind::Add,
            left: Box::new(Expr::DataField {
                field: "close".into(),
            }),
            right: Box::new(Expr::Literal { value: 10.0 }),
        };
        let json = serde_json::to_string_pretty(&expr).unwrap();
        let back: Expr = serde_json::from_str(&json).unwrap();
        match back {
            Expr::BinOp { op, .. } => match op {
                BinOpKind::Add => {}
                _ => panic!("wrong op"),
            },
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_cross_roundtrip() {
        let expr = Expr::Cross {
            direction: CrossDirection::Above,
            left: Box::new(Expr::IndicatorRef {
                name: "fast_sma".into(),
            }),
            right: Box::new(Expr::IndicatorRef {
                name: "slow_sma".into(),
            }),
        };
        let json = serde_json::to_string(&expr).unwrap();
        let back: Expr = serde_json::from_str(&json).unwrap();
        match back {
            Expr::Cross { direction, .. } => match direction {
                CrossDirection::Above => {}
                _ => panic!("wrong direction"),
            },
            _ => panic!("wrong variant"),
        }
    }

    #[test]
    fn test_nested_expr_roundtrip() {
        let expr = Expr::BoolOp {
            op: BoolOpKind::And,
            values: vec![
                Expr::Compare {
                    op: CmpOpKind::Gt,
                    left: Box::new(Expr::IndicatorRef {
                        name: "rsi".into(),
                    }),
                    right: Box::new(Expr::Literal { value: 70.0 }),
                },
                Expr::Compare {
                    op: CmpOpKind::Lt,
                    left: Box::new(Expr::DataField {
                        field: "volume".into(),
                    }),
                    right: Box::new(Expr::Literal { value: 1000000.0 }),
                },
            ],
        };
        let json = serde_json::to_string(&expr).unwrap();
        let _back: Expr = serde_json::from_str(&json).unwrap();
    }
}

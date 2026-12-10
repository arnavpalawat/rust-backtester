use super::context::EvalContext;
use super::error::AlphaError;
use super::expr::*;

#[derive(Debug, Clone)]
pub enum Value {
    Num(f64),
    Bool(bool),
    Str(String),
}

impl Value {
    pub fn as_f64(&self) -> Result<f64, AlphaError> {
        match self {
            Value::Num(v) => Ok(*v),
            Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
            other => Err(AlphaError::TypeError {
                expected: "number".into(),
                got: format!("{:?}", other),
            }),
        }
    }

    pub fn as_bool(&self) -> Result<bool, AlphaError> {
        match self {
            Value::Bool(b) => Ok(*b),
            Value::Num(v) => Ok(*v != 0.0),
            other => Err(AlphaError::TypeError {
                expected: "bool".into(),
                got: format!("{:?}", other),
            }),
        }
    }
}

/// Relative-tolerance floating-point comparison.
/// Handles values of different magnitudes correctly, unlike a bare `f64::EPSILON` check.
fn nearly_equal(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let diff = (a - b).abs();
    let largest = a.abs().max(b.abs());
    diff <= largest * f64::EPSILON * 8.0
}

pub fn eval(expr: &Expr, ctx: &EvalContext) -> Result<Value, AlphaError> {
    match expr {
        Expr::Literal { value } => Ok(Value::Num(*value)),
        Expr::LitBool { value } => Ok(Value::Bool(*value)),
        Expr::LitStr { value } => Ok(Value::Str(value.clone())),

        Expr::Param { name } => ctx
            .params
            .get(name.as_str())
            .map(|v| Value::Num(*v))
            .ok_or_else(|| AlphaError::UnknownParam(name.clone())),

        Expr::DataField { field } => ctx
            .get_field(field)
            .map(Value::Num)
            .ok_or_else(|| AlphaError::UnknownField(field.clone())),

        Expr::IndicatorRef { name } => ctx
            .indicator_values
            .get(name.as_str())
            .map(|v| Value::Num(*v))
            .ok_or_else(|| AlphaError::UnknownIndicator(name.clone())),

        Expr::StateVar { name } => ctx
            .state
            .get(name.as_str())
            .map(|v| Value::Num(*v))
            .ok_or_else(|| AlphaError::UnknownStateVar(name.clone())),

        Expr::BinOp { op, left, right } => {
            let l = eval(left, ctx)?.as_f64()?;
            let r = eval(right, ctx)?.as_f64()?;
            let result = match op {
                BinOpKind::Add => l + r,
                BinOpKind::Sub => l - r,
                BinOpKind::Mul => l * r,
                BinOpKind::Div => {
                    if r == 0.0 {
                        return Err(AlphaError::DivisionByZero);
                    }
                    l / r
                }
                BinOpKind::Mod => l % r,
                BinOpKind::Pow => l.powf(r),
                BinOpKind::Min => l.min(r),
                BinOpKind::Max => l.max(r),
            };
            Ok(Value::Num(result))
        }

        Expr::UnaryOp { op, operand } => {
            let val = eval(operand, ctx)?;
            match op {
                UnaryOpKind::Neg => Ok(Value::Num(-val.as_f64()?)),
                UnaryOpKind::Abs => Ok(Value::Num(val.as_f64()?.abs())),
                UnaryOpKind::Not => Ok(Value::Bool(!val.as_bool()?)),
                UnaryOpKind::Sqrt => Ok(Value::Num(val.as_f64()?.sqrt())),
                UnaryOpKind::Ln => Ok(Value::Num(val.as_f64()?.ln())),
            }
        }

        Expr::Compare { op, left, right } => {
            let l = eval(left, ctx)?.as_f64()?;
            let r = eval(right, ctx)?.as_f64()?;
            let result = match op {
                CmpOpKind::Gt => l > r,
                CmpOpKind::Gte => l >= r,
                CmpOpKind::Lt => l < r,
                CmpOpKind::Lte => l <= r,
                CmpOpKind::Eq => nearly_equal(l, r),
                CmpOpKind::Neq => !nearly_equal(l, r),
            };
            Ok(Value::Bool(result))
        }

        Expr::BoolOp { op, values } => match op {
            BoolOpKind::And => {
                for v in values {
                    if !eval(v, ctx)?.as_bool()? {
                        return Ok(Value::Bool(false));
                    }
                }
                Ok(Value::Bool(true))
            }
            BoolOpKind::Or => {
                for v in values {
                    if eval(v, ctx)?.as_bool()? {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
        },

        Expr::IfElse {
            cond,
            then_expr,
            else_expr,
        } => {
            if eval(cond, ctx)?.as_bool()? {
                eval(then_expr, ctx)
            } else {
                eval(else_expr, ctx)
            }
        }

        Expr::Cross {
            direction,
            left,
            right,
        } => {
            if ctx.bar_index == 0 {
                return Ok(Value::Bool(false));
            }
            let curr_l = eval(left, ctx)?.as_f64()?;
            let curr_r = eval(right, ctx)?.as_f64()?;

            // Get previous bar's indicator values from history
            // For Cross to work, we need previous indicator values.
            // We use the prev_indicator_values stored in context.
            let prev_l = eval_at_prev(left, ctx)?;
            let prev_r = eval_at_prev(right, ctx)?;

            let crossed = match direction {
                CrossDirection::Above => prev_l <= prev_r && curr_l > curr_r,
                CrossDirection::Below => prev_l >= prev_r && curr_l < curr_r,
            };
            Ok(Value::Bool(crossed))
        }

        Expr::Lookback { expr, periods } => {
            if ctx.bar_index < *periods {
                return Err(AlphaError::InsufficientHistory {
                    need: *periods,
                    have: ctx.bar_index,
                });
            }
            // For lookback, we evaluate the data field at a previous bar
            match expr.as_ref() {
                Expr::DataField { field } => {
                    let prev_bar = ctx.prev_bar(*periods).ok_or(AlphaError::InsufficientHistory {
                        need: *periods,
                        have: ctx.bar_index,
                    })?;
                    let val = match field.as_str() {
                        "open" => prev_bar.open,
                        "high" => prev_bar.high,
                        "low" => prev_bar.low,
                        "close" => prev_bar.close,
                        "volume" => prev_bar.volume,
                        _ => return Err(AlphaError::UnknownField(field.clone())),
                    };
                    Ok(Value::Num(val))
                }
                _ => Err(AlphaError::TypeError {
                    expected: "DataField for lookback".into(),
                    got: format!("{:?}", expr),
                }),
            }
        }

        Expr::IndicatorCall { func, args } => {
            // Inline indicator calls are resolved to their current value
            // This is a simplified approach - for named indicators, use IndicatorRef
            let _ = (func, args);
            Err(AlphaError::Validation(
                "IndicatorCall should be resolved to named indicators before eval".into(),
            ))
        }
    }
}

fn eval_at_prev(expr: &Expr, ctx: &EvalContext) -> Result<f64, AlphaError> {
    match expr {
        Expr::DataField { field } => {
            let prev_bar = ctx.prev_bar(1).ok_or(AlphaError::InsufficientHistory {
                need: 1,
                have: 0,
            })?;
            match field.as_str() {
                "open" => Ok(prev_bar.open),
                "high" => Ok(prev_bar.high),
                "low" => Ok(prev_bar.low),
                "close" => Ok(prev_bar.close),
                "volume" => Ok(prev_bar.volume),
                _ => Err(AlphaError::UnknownField(field.clone())),
            }
        }
        Expr::IndicatorRef { name } => {
            ctx.prev_indicator_values
                .get(name.as_str())
                .copied()
                .ok_or_else(|| AlphaError::UnknownIndicator(name.clone()))
        }
        Expr::Literal { value } => Ok(*value),
        Expr::Param { name } => ctx
            .params
            .get(name.as_str())
            .copied()
            .ok_or_else(|| AlphaError::UnknownParam(name.clone())),
        _ => Err(AlphaError::TypeError {
            expected: "simple expr for prev eval".into(),
            got: format!("{:?}", expr),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Bar;
    use chrono::NaiveDateTime;
    use std::collections::HashMap;

    fn make_bar(close: f64) -> Bar {
        Bar {
            timestamp: NaiveDateTime::parse_from_str("2024-01-01 00:00:00", "%Y-%m-%d %H:%M:%S")
                .unwrap(),
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 1000.0,
        }
    }

    fn make_ctx<'a>(
        bar: &'a Bar,
        params: &'a HashMap<String, f64>,
        indicators: &'a HashMap<String, f64>,
        state: &'a HashMap<String, f64>,
    ) -> EvalContext<'a> {
        static EMPTY: std::sync::LazyLock<HashMap<String, f64>> =
            std::sync::LazyLock::new(HashMap::new);
        static EMPTY_HISTORY: std::sync::LazyLock<std::collections::VecDeque<Bar>> =
            std::sync::LazyLock::new(std::collections::VecDeque::new);
        EvalContext {
            bar,
            history: &EMPTY_HISTORY,
            bar_index: 0,
            params,
            indicator_values: indicators,
            prev_indicator_values: &EMPTY,
            state,
            equity: 100000.0,
        }
    }

    #[test]
    fn test_eval_literal() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let result = eval(&Expr::Literal { value: 42.0 }, &ctx).unwrap();
        assert!((result.as_f64().unwrap() - 42.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_eval_data_field() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let result = eval(
            &Expr::DataField {
                field: "close".into(),
            },
            &ctx,
        )
        .unwrap();
        assert!((result.as_f64().unwrap() - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_eval_binop() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let expr = Expr::BinOp {
            op: BinOpKind::Add,
            left: Box::new(Expr::Literal { value: 10.0 }),
            right: Box::new(Expr::Literal { value: 20.0 }),
        };
        let result = eval(&expr, &ctx).unwrap();
        assert!((result.as_f64().unwrap() - 30.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_eval_compare() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let expr = Expr::Compare {
            op: CmpOpKind::Gt,
            left: Box::new(Expr::DataField {
                field: "close".into(),
            }),
            right: Box::new(Expr::Literal { value: 50.0 }),
        };
        let result = eval(&expr, &ctx).unwrap();
        assert!(result.as_bool().unwrap());
    }

    #[test]
    fn test_eval_bool_op() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let expr = Expr::BoolOp {
            op: BoolOpKind::And,
            values: vec![
                Expr::Compare {
                    op: CmpOpKind::Gt,
                    left: Box::new(Expr::DataField {
                        field: "close".into(),
                    }),
                    right: Box::new(Expr::Literal { value: 50.0 }),
                },
                Expr::Compare {
                    op: CmpOpKind::Lt,
                    left: Box::new(Expr::DataField {
                        field: "close".into(),
                    }),
                    right: Box::new(Expr::Literal { value: 200.0 }),
                },
            ],
        };
        let result = eval(&expr, &ctx).unwrap();
        assert!(result.as_bool().unwrap());
    }

    #[test]
    fn test_eval_if_else() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let expr = Expr::IfElse {
            cond: Box::new(Expr::LitBool { value: true }),
            then_expr: Box::new(Expr::Literal { value: 1.0 }),
            else_expr: Box::new(Expr::Literal { value: -1.0 }),
        };
        let result = eval(&expr, &ctx).unwrap();
        assert!((result.as_f64().unwrap() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_div_by_zero() {
        let bar = make_bar(100.0);
        let p = HashMap::new();
        let i = HashMap::new();
        let s = HashMap::new();
        let ctx = make_ctx(&bar, &p, &i, &s);
        let expr = Expr::BinOp {
            op: BinOpKind::Div,
            left: Box::new(Expr::Literal { value: 10.0 }),
            right: Box::new(Expr::Literal { value: 0.0 }),
        };
        assert!(eval(&expr, &ctx).is_err());
    }
}

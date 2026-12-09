"""
Built-in data fields and indicator constructors.

These return Expr nodes, not computed values.
"""

from .expr import DataField, IndicatorCall, BinOp, IfElseExpr, Expr, _coerce

# Data field singletons
open = DataField("open")
high = DataField("high")
low = DataField("low")
close = DataField("close")
volume = DataField("volume")
vwap = DataField("vwap")
equity = DataField("equity")


def sma(source: Expr, period) -> Expr:
    return IndicatorCall("SMA", [source, _coerce(period)])


def ema(source: Expr, period) -> Expr:
    return IndicatorCall("EMA", [source, _coerce(period)])


def rsi(source: Expr, period) -> Expr:
    return IndicatorCall("RSI", [source, _coerce(period)])


def atr(period) -> Expr:
    return IndicatorCall("ATR", [_coerce(period)])


def macd(source: Expr, fast, slow, signal) -> Expr:
    return IndicatorCall("MACD", [source, _coerce(fast), _coerce(slow), _coerce(signal)])


def stddev(source: Expr, period) -> Expr:
    return IndicatorCall("StdDev", [source, _coerce(period)])


def max_of(a, b) -> Expr:
    return BinOp("Max", _coerce(a), _coerce(b))


def min_of(a, b) -> Expr:
    return BinOp("Min", _coerce(a), _coerce(b))


def if_else(cond: Expr, then_val, else_val) -> Expr:
    return IfElseExpr(cond, _coerce(then_val), _coerce(else_val))


def sqrt(val) -> Expr:
    from .expr import UnaryOp
    return UnaryOp("Sqrt", _coerce(val))


def ln(val) -> Expr:
    from .expr import UnaryOp
    return UnaryOp("Ln", _coerce(val))

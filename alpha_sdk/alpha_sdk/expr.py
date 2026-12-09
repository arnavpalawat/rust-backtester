"""
Expression AST nodes with operator overloading.

Every operation on Expr objects builds an AST node instead of computing a value.
This allows Python code like `sma(close, 20) > sma(close, 50)` to produce
a serializable expression tree.
"""

from __future__ import annotations
from typing import Any


def _coerce(val: Any) -> "Expr":
    if isinstance(val, Expr):
        return val
    if isinstance(val, bool):
        return LitBool(val)
    if isinstance(val, (int, float)):
        return Literal(float(val))
    if isinstance(val, str):
        return LitStr(val)
    raise TypeError(f"Cannot coerce {type(val).__name__} to Expr")


class Expr:
    """Base AST node. All operations return new Expr nodes."""

    def to_dict(self) -> dict:
        raise NotImplementedError

    # Arithmetic
    def __add__(self, other):
        return BinOp("Add", self, _coerce(other))

    def __radd__(self, other):
        return BinOp("Add", _coerce(other), self)

    def __sub__(self, other):
        return BinOp("Sub", self, _coerce(other))

    def __rsub__(self, other):
        return BinOp("Sub", _coerce(other), self)

    def __mul__(self, other):
        return BinOp("Mul", self, _coerce(other))

    def __rmul__(self, other):
        return BinOp("Mul", _coerce(other), self)

    def __truediv__(self, other):
        return BinOp("Div", self, _coerce(other))

    def __rtruediv__(self, other):
        return BinOp("Div", _coerce(other), self)

    def __mod__(self, other):
        return BinOp("Mod", self, _coerce(other))

    def __pow__(self, other):
        return BinOp("Pow", self, _coerce(other))

    def __neg__(self):
        return UnaryOp("Neg", self)

    def __abs__(self):
        return UnaryOp("Abs", self)

    # Comparison
    def __gt__(self, other):
        return Compare("Gt", self, _coerce(other))

    def __ge__(self, other):
        return Compare("Gte", self, _coerce(other))

    def __lt__(self, other):
        return Compare("Lt", self, _coerce(other))

    def __le__(self, other):
        return Compare("Lte", self, _coerce(other))

    def __eq__(self, other):
        return Compare("Eq", self, _coerce(other))

    def __ne__(self, other):
        return Compare("Neq", self, _coerce(other))

    # Boolean (use & and | since Python's and/or can't be overloaded)
    def __and__(self, other):
        return BoolOp("And", [self, _coerce(other)])

    def __or__(self, other):
        return BoolOp("Or", [self, _coerce(other)])

    def __invert__(self):
        return UnaryOp("Not", self)

    # Cross helpers
    def crosses_above(self, other: Any) -> "Cross":
        return Cross("Above", self, _coerce(other))

    def crosses_below(self, other: Any) -> "Cross":
        return Cross("Below", self, _coerce(other))

    # Lookback
    def ago(self, periods: int) -> "Lookback":
        return Lookback(self, periods)

    def __hash__(self):
        return id(self)


class Literal(Expr):
    def __init__(self, value: float):
        self.value = value

    def to_dict(self):
        return {"type": "Literal", "value": self.value}


class LitBool(Expr):
    def __init__(self, value: bool):
        self.value = value

    def to_dict(self):
        return {"type": "LitBool", "value": self.value}


class LitStr(Expr):
    def __init__(self, value: str):
        self.value = value

    def to_dict(self):
        return {"type": "LitStr", "value": self.value}


class Param(Expr):
    def __init__(self, name: str):
        self.name = name

    def to_dict(self):
        return {"type": "Param", "name": self.name}


class DataField(Expr):
    def __init__(self, field: str):
        self.field = field

    def to_dict(self):
        return {"type": "DataField", "field": self.field}


class IndicatorRef(Expr):
    def __init__(self, name: str):
        self.name = name

    def to_dict(self):
        return {"type": "IndicatorRef", "name": self.name}


class StateVarRef(Expr):
    def __init__(self, name: str):
        self.name = name

    def to_dict(self):
        return {"type": "StateVar", "name": self.name}


class BinOp(Expr):
    def __init__(self, op: str, left: Expr, right: Expr):
        self.op = op
        self.left = left
        self.right = right

    def to_dict(self):
        return {
            "type": "BinOp",
            "op": self.op,
            "left": self.left.to_dict(),
            "right": self.right.to_dict(),
        }


class UnaryOp(Expr):
    def __init__(self, op: str, operand: Expr):
        self.op = op
        self.operand = operand

    def to_dict(self):
        return {
            "type": "UnaryOp",
            "op": self.op,
            "operand": self.operand.to_dict(),
        }


class Compare(Expr):
    def __init__(self, op: str, left: Expr, right: Expr):
        self.op = op
        self.left = left
        self.right = right

    def to_dict(self):
        return {
            "type": "Compare",
            "op": self.op,
            "left": self.left.to_dict(),
            "right": self.right.to_dict(),
        }


class BoolOp(Expr):
    def __init__(self, op: str, values: list[Expr]):
        self.op = op
        self.values = values

    def to_dict(self):
        return {
            "type": "BoolOp",
            "op": self.op,
            "values": [v.to_dict() for v in self.values],
        }

    def __and__(self, other):
        if self.op == "And":
            return BoolOp("And", self.values + [_coerce(other)])
        return BoolOp("And", [self, _coerce(other)])

    def __or__(self, other):
        if self.op == "Or":
            return BoolOp("Or", self.values + [_coerce(other)])
        return BoolOp("Or", [self, _coerce(other)])


class IfElseExpr(Expr):
    def __init__(self, cond: Expr, then_expr: Expr, else_expr: Expr):
        self.cond = cond
        self.then_expr = then_expr
        self.else_expr = else_expr

    def to_dict(self):
        return {
            "type": "IfElse",
            "cond": self.cond.to_dict(),
            "then_expr": self.then_expr.to_dict(),
            "else_expr": self.else_expr.to_dict(),
        }


class Cross(Expr):
    def __init__(self, direction: str, left: Expr, right: Expr):
        self.direction = direction
        self.left = left
        self.right = right

    def to_dict(self):
        return {
            "type": "Cross",
            "direction": self.direction,
            "left": self.left.to_dict(),
            "right": self.right.to_dict(),
        }


class Lookback(Expr):
    def __init__(self, expr: Expr, periods: int):
        self.expr = expr
        self.periods = periods

    def to_dict(self):
        return {
            "type": "Lookback",
            "expr": self.expr.to_dict(),
            "periods": self.periods,
        }


class IndicatorCall(Expr):
    def __init__(self, func: str, args: list[Expr]):
        self.func = func
        self.args = args

    def to_dict(self):
        return {
            "type": "IndicatorCall",
            "func": self.func,
            "args": [a.to_dict() for a in self.args],
        }

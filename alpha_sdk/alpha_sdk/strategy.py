"""
AlphaBuilder and @alpha decorator for authoring strategies.
"""

from __future__ import annotations
import json
from datetime import datetime, timezone
from typing import Any

from .expr import Expr, Param, StateVarRef, IndicatorRef, _coerce


class AlphaBuilder:
    def __init__(self, name: str):
        self.name = name
        self._metadata: dict[str, Any] = {"name": name}
        self._params: dict[str, dict] = {}
        self._indicators: dict[str, dict] = {}
        self._signals: list[dict] = []
        self._state_vars: dict[str, dict] = {}
        self._state_transitions: dict[str, Expr] = {}
        self._position_sizing: dict | None = None
        self._signal_priority = 0

    def param(
        self,
        name: str,
        default: float | int = 0,
        type_: str = "float",
        min_: float | None = None,
        max_: float | None = None,
    ) -> Expr:
        """Declare a parameter. Returns an Expr node referencing it."""
        self._params[name] = {
            "type": type_,
            "default": default,
            "min": min_,
            "max": max_,
        }
        return Param(name)

    def state(
        self,
        name: str,
        initial: float | int = 0,
        type_: str = "float",
    ) -> Expr:
        """Declare a state variable. Returns an Expr node referencing it."""
        self._state_vars[name] = {"type": type_, "initial": initial}
        return StateVarRef(name)

    def indicator(self, name: str, expr: Expr) -> Expr:
        """Register a named indicator. Returns an IndicatorRef for use in signals."""
        self._indicators[name] = expr
        return IndicatorRef(name)

    def signal(
        self,
        name: str,
        condition: Expr,
        action: str,
        priority: int | None = None,
        state_updates: dict[str, Any] | None = None,
    ):
        """Register a signal rule."""
        if priority is None:
            self._signal_priority += 1
            priority = self._signal_priority
        su = {}
        if state_updates:
            for k, v in state_updates.items():
                su[k] = _coerce(v)
        self._signals.append({
            "name": name,
            "condition": condition,
            "action": action,
            "priority": priority,
            "state_updates": su,
        })

    def on_every_bar(self, var_name: str, expr: Expr):
        """State transition that runs every bar unconditionally."""
        self._state_transitions[var_name] = _coerce(expr)

    def set_position_sizing(self, expr: Expr):
        """Set position sizing expression."""
        self._position_sizing = {"method": "ExprBased", "size_expr": _coerce(expr)}

    def set_universe(self, symbols: list[str]):
        self._metadata["universe"] = symbols

    def set_author(self, author: str):
        self._metadata["author"] = author

    def set_description(self, desc: str):
        self._metadata["description"] = desc

    def indicator_ref(self, name: str) -> Expr:
        """Get a reference to a named indicator."""
        return IndicatorRef(name)

    def compile(self) -> dict:
        """Serialize to .alpha JSON dict."""
        # Build indicators section
        indicators = {}
        for name, expr in self._indicators.items():
            if hasattr(expr, "func") and hasattr(expr, "args"):
                # IndicatorCall — built-in indicator
                indicators[name] = {
                    "func": expr.func,
                    "args": [a.to_dict() for a in expr.args],
                }
            else:
                # Custom expression
                indicators[name] = {
                    "func": "Custom",
                    "args": [],
                    "expr": expr.to_dict(),
                }

        # Build signals section
        signals = {}
        for sig in self._signals:
            su = {}
            for k, v in sig["state_updates"].items():
                su[k] = v.to_dict() if isinstance(v, Expr) else _coerce(v).to_dict()
            signals[sig["name"]] = {
                "priority": sig["priority"],
                "condition": sig["condition"].to_dict(),
                "action": sig["action"],
                "state_updates": su,
            }

        # Build state transitions
        transitions = {}
        for var, expr in self._state_transitions.items():
            transitions[var] = expr.to_dict()

        # Build params (strip None values)
        params = {}
        for name, pdef in self._params.items():
            p = {"type": pdef["type"], "default": pdef["default"]}
            if pdef["min"] is not None:
                p["min"] = pdef["min"]
            if pdef["max"] is not None:
                p["max"] = pdef["max"]
            params[name] = p

        result = {
            "alpha_version": "1.0",
            "metadata": {
                "name": self._metadata.get("name", "unnamed"),
                "author": self._metadata.get("author", ""),
                "description": self._metadata.get("description", ""),
                "created_at": datetime.now(timezone.utc).isoformat(),
                "universe": self._metadata.get("universe", []),
            },
            "params": params,
            "state_vars": self._state_vars,
            "indicators": indicators,
            "signals": signals,
            "state_transitions": transitions,
            "position_sizing": (
                {
                    "method": self._position_sizing["method"],
                    "size_expr": self._position_sizing["size_expr"].to_dict()
                    if isinstance(self._position_sizing["size_expr"], Expr)
                    else self._position_sizing["size_expr"],
                }
                if self._position_sizing
                else None
            ),
        }
        return result

    def save(self, path: str):
        """Write .alpha file."""
        with open(path, "w") as f:
            json.dump(self.compile(), f, indent=2)
        print(f"Compiled -> {path}")


def alpha(
    name: str,
    universe: list[str] | None = None,
    author: str = "",
    description: str = "",
):
    """Decorator that wraps a function which receives an AlphaBuilder."""

    def decorator(func):
        builder = AlphaBuilder(name)
        if universe:
            builder.set_universe(universe)
        if author:
            builder.set_author(author)
        if description:
            builder.set_description(description)
        func(builder)
        func._alpha_builder = builder
        func._alpha_compiled = builder.compile()
        return func

    return decorator

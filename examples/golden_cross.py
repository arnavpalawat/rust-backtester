"""
Golden Cross strategy authored with alpha_sdk.
Compiles to a .alpha file for the Rust backtester.

Usage:
    alpha compile examples/golden_cross.py -o examples/golden_cross.alpha
"""

import sys
import os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "alpha_sdk"))

from alpha_sdk import alpha, close, volume, sma, atr


@alpha(
    name="GoldenCross",
    universe=["AAPL", "MSFT", "GOOG"],
    author="example",
    description="SMA crossover with volume filter and ATR-based sizing",
)
def golden_cross(a):
    # Parameters
    fast_p = a.param("fast_period", default=10, type_="int", min_=5, max_=200)
    slow_p = a.param("slow_period", default=30, type_="int", min_=10, max_=500)
    risk = a.param("risk_pct", default=0.02)

    # Indicators
    fast = a.indicator("fast_sma", sma(close, fast_p))
    slow = a.indicator("slow_sma", sma(close, slow_p))
    a.indicator("atr_14", atr(14))

    # State
    bars_held = a.state("bars_since_entry", initial=0, type_="int")

    # Entry: fast crosses above slow with volume confirmation
    a.signal(
        "entry_long",
        condition=fast.crosses_above(slow) & (volume > 500_000),
        action="Long",
        priority=1,
        state_updates={"bars_since_entry": 0},
    )

    # Exit: fast crosses below slow OR held too long
    a.signal(
        "exit_long",
        condition=fast.crosses_below(slow) | (bars_held > 50),
        action="Flat",
        priority=2,
    )

    # Increment bars held every bar
    a.on_every_bar("bars_since_entry", bars_held + 1)

    # Position sizing: risk_pct of equity / ATR
    a.set_position_sizing(a.indicator_ref("atr_14"))


if __name__ == "__main__":
    import json
    print(json.dumps(golden_cross._alpha_compiled, indent=2))

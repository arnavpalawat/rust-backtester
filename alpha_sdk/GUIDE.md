# Alpha SDK Guide

This guide covers how to write trading strategies using the Alpha SDK, compile them to `.alpha` files, and run them in the Rust backtester.

## Table of Contents

1. [Core Concepts](#core-concepts)
2. [Your First Alpha](#your-first-alpha)
3. [Data Fields](#data-fields)
4. [Indicators](#indicators)
5. [Operators & Expressions](#operators--expressions)
6. [Parameters](#parameters)
7. [State Variables](#state-variables)
8. [Signals](#signals)
9. [Position Sizing](#position-sizing)
10. [Cross Detection](#cross-detection)
11. [Lookbacks](#lookbacks)
12. [Custom Indicators](#custom-indicators)
13. [Composing Complex Conditions](#composing-complex-conditions)
14. [CLI Reference](#cli-reference)
15. [.alpha File Format](#alpha-file-format)
16. [Gotchas](#gotchas)

---

## Core Concepts

The Alpha SDK uses **operator overloading** to build an AST (abstract syntax tree) instead of executing code. When you write:

```python
sma(close, 20) > sma(close, 50)
```

This does NOT compute SMA values. It creates a `Compare` node containing two `IndicatorCall` nodes. The entire strategy is captured as a tree of expression nodes, serialized to JSON, and evaluated by the Rust engine at backtest time.

This means:
- No data is needed at compile time
- Strategies are portable `.alpha` files
- The Rust engine evaluates everything at native speed

---

## Your First Alpha

```python
from alpha_sdk import alpha, close, sma

@alpha(name="SimpleSMA", universe=["AAPL"])
def simple_sma(a):
    # Declare a named indicator
    ma = a.indicator("sma_20", sma(close, 20))

    # Buy when close crosses above SMA
    a.signal("buy", close > ma, action="Long")

    # Sell when close crosses below SMA
    a.signal("sell", close < ma, action="Flat")
```

Compile it:

```bash
PYTHONPATH=. python -m alpha_sdk.cli compile my_strategy.py -o my_strategy.alpha
```

That's it. The `.alpha` file can be loaded by the Rust backtester.

---

## Data Fields

Built-in price/volume fields available on every bar:

| Field    | Description                     |
|----------|---------------------------------|
| `open`   | Opening price                   |
| `high`   | High price                      |
| `low`    | Low price                       |
| `close`  | Closing price                   |
| `volume` | Trading volume                  |
| `vwap`   | Volume-weighted average price   |
| `equity` | Current portfolio equity        |

```python
from alpha_sdk import open, high, low, close, volume, equity
```

---

## Indicators

Built-in indicator functions. Each returns an `Expr` node, not a computed value.

| Function | Signature | Description |
|----------|-----------|-------------|
| `sma`    | `sma(source, period)` | Simple Moving Average |
| `ema`    | `ema(source, period)` | Exponential Moving Average |
| `rsi`    | `rsi(source, period)` | Relative Strength Index (0-100) |
| `atr`    | `atr(period)` | Average True Range |
| `stddev` | `stddev(source, period)` | Standard Deviation |
| `macd`   | `macd(source, fast, slow, signal)` | MACD |

**Registering indicators** — use `a.indicator()` to give them a name. Named indicators are computed once per bar and can be referenced in signals:

```python
fast = a.indicator("fast_sma", sma(close, 10))
slow = a.indicator("slow_sma", sma(close, 30))
volatility = a.indicator("atr_14", atr(14))
```

The return value of `a.indicator()` is an `IndicatorRef` you can use in conditions:

```python
a.signal("buy", fast > slow, action="Long")
```

---

## Operators & Expressions

Every expression builds an AST node. Python operators are overloaded:

### Arithmetic

```python
close * 1.02          # Multiply
close + atr(14)       # Add
(high - low) / close  # Subtract and divide
close ** 2            # Power
close % 10            # Modulo
-close                # Negate
abs(close - ma)       # Absolute value
```

### Comparison

```python
close > 100           # Greater than
rsi(close, 14) >= 70  # Greater than or equal
close < ma            # Less than
close <= low.ago(1)   # Less than or equal
close == open         # Equal (float epsilon comparison)
close != open         # Not equal
```

### Boolean Logic

**Important:** Python's `and`/`or` keywords cannot be overloaded. Use `&` and `|` instead:

```python
# CORRECT
(close > ma) & (volume > 1_000_000)
(rsi_val > 70) | (bars_held > 20)
~(close > ma)  # NOT

# WRONG — these will NOT work as expected
close > ma and volume > 1_000_000  # Python short-circuits, doesn't build AST
```

Always **wrap conditions in parentheses** when using `&` and `|` due to Python operator precedence.

### Utility Functions

```python
from alpha_sdk import max_of, min_of, if_else, sqrt, ln

max_of(close, open)                        # Maximum
min_of(high - low, atr(14))                # Minimum
if_else(close > ma, 1.0, -1.0)            # Conditional
sqrt(volume)                                # Square root
ln(close / close.ago(1))                   # Natural log (log returns)
```

---

## Parameters

Parameters are values that can be tuned without recompiling. They become part of the `.alpha` file with defaults, min, and max bounds:

```python
fast_p = a.param("fast_period", default=10, type_="int", min_=5, max_=200)
slow_p = a.param("slow_period", default=30, type_="int", min_=10, max_=500)
risk   = a.param("risk_pct", default=0.02)

# Use them in indicators and expressions
fast = a.indicator("fast_sma", sma(close, fast_p))
threshold = risk * equity
```

In Rust, parameters resolve to their defaults. You can override them:

```rust
let strategy = AlphaStrategy::from_file("strat.alpha")?
    .with_params(HashMap::from([
        ("fast_period".into(), 15.0),
        ("slow_period".into(), 40.0),
    ]));
```

---

## State Variables

State variables persist across bars. Use them for counters, flags, or tracking values:

```python
bars_held = a.state("bars_since_entry", initial=0, type_="int")
max_equity = a.state("peak_equity", initial=100_000.0)

# Update state when a signal fires
a.signal(
    "entry",
    condition=fast.crosses_above(slow),
    action="Long",
    state_updates={"bars_since_entry": 0}  # Reset counter on entry
)

# Update state every bar unconditionally
a.on_every_bar("bars_since_entry", bars_held + 1)
```

**Execution order:**
1. Signal state updates run first (if a signal fires)
2. `on_every_bar` transitions run after

So if a signal resets `bars_since_entry` to 0 and `on_every_bar` increments it, the bar of entry ends with `bars_since_entry = 1`.

---

## Signals

Signals map conditions to actions. They're evaluated in **priority order** (lowest number first). First match wins.

```python
a.signal("entry_long", condition=..., action="Long", priority=1)
a.signal("exit_long",  condition=..., action="Flat", priority=2)
a.signal("entry_short", condition=..., action="Short", priority=3)
```

If you omit `priority`, it auto-increments in declaration order.

### Actions

| Action | Behavior |
|--------|----------|
| `"Long"` | Close any short position, open long |
| `"Short"` | Close any long position, open short |
| `"Flat"` | Close any open position |
| `"ReduceHalf"` | Sell/cover half the current position |

### State Updates on Signal

Attach state mutations to a signal — they only run when that signal fires:

```python
a.signal(
    "entry",
    condition=fast.crosses_above(slow),
    action="Long",
    state_updates={
        "bars_since_entry": 0,
        "entry_price": close,
    }
)
```

---

## Position Sizing

Control how many shares/contracts to trade:

```python
# Fixed fraction of equity / ATR (risk-based sizing)
a.set_position_sizing(equity * risk / a.indicator_ref("atr_14"))

# Simple: fixed fraction of equity / price
a.set_position_sizing(equity * 0.95 / close)
```

If no sizing is set, the default is `floor(equity * 0.95 / price)`.

---

## Cross Detection

Detect when one value crosses above or below another. This checks the transition between the current and previous bar:

```python
fast = a.indicator("fast_sma", sma(close, 10))
slow = a.indicator("slow_sma", sma(close, 30))

# True only on the bar where fast crosses above slow
a.signal("golden_cross", fast.crosses_above(slow), action="Long")

# True only on the bar where fast crosses below slow
a.signal("death_cross", fast.crosses_below(slow), action="Flat")
```

This is more precise than `fast > slow` which stays true for the entire period above.

---

## Lookbacks

Access historical values using `.ago(periods)`:

```python
# Yesterday's close
prev_close = close.ago(1)

# Daily return
daily_return = (close - close.ago(1)) / close.ago(1)

# 5-bar high
# (combine with max_of for multi-bar lookbacks)
recent_high = max_of(high, high.ago(1))
```

---

## Custom Indicators

Create composite indicators from math on other indicators:

```python
fast = a.indicator("fast_sma", sma(close, 10))
slow = a.indicator("slow_sma", sma(close, 50))

# Custom: trend strength as percentage difference
trend = a.indicator("trend_strength", (fast - slow) / slow)

# Custom: Bollinger Band width
ma = a.indicator("sma_20", sma(close, 20))
sd = a.indicator("std_20", stddev(close, 20))
bb_upper = a.indicator("bb_upper", ma + sd * 2)
bb_lower = a.indicator("bb_lower", ma - sd * 2)
bb_width = a.indicator("bb_width", (bb_upper - bb_lower) / ma)

# Use in signals
a.signal("squeeze", bb_width < 0.05, action="Long")
```

---

## Composing Complex Conditions

Build sophisticated entry/exit logic by combining expressions:

```python
from alpha_sdk import alpha, close, volume, high, low, sma, rsi, atr, if_else

@alpha(name="MultiFactorAlpha", universe=["SPY"])
def multi_factor(a):
    # Params
    rsi_period = a.param("rsi_period", default=14)
    sma_fast = a.param("sma_fast", default=10)
    sma_slow = a.param("sma_slow", default=50)
    vol_threshold = a.param("vol_threshold", default=1_000_000)

    # Indicators
    fast = a.indicator("fast", sma(close, sma_fast))
    slow = a.indicator("slow", sma(close, sma_slow))
    rsi_val = a.indicator("rsi", rsi(close, rsi_period))
    vol_ma = a.indicator("vol_sma", sma(volume, 20))
    atr_val = a.indicator("atr", atr(14))

    # State
    bars = a.state("bars_held", initial=0)

    # Complex entry: trend + momentum + volume confirmation
    trend_up = fast > slow
    momentum_ok = (rsi_val > 30) & (rsi_val < 70)
    volume_spike = volume > vol_ma * 1.5
    not_extended = close < fast * 1.05  # Not too far above MA

    a.signal(
        "entry",
        condition=fast.crosses_above(slow) & momentum_ok & volume_spike & not_extended,
        action="Long",
        priority=1,
        state_updates={"bars_held": 0},
    )

    # Exit conditions (any one triggers)
    stop_loss = close < fast - atr_val * 2
    take_profit = close > fast + atr_val * 3
    time_exit = bars > 100
    trend_reversal = fast.crosses_below(slow)

    a.signal(
        "exit",
        condition=stop_loss | take_profit | time_exit | trend_reversal,
        action="Flat",
        priority=2,
    )

    a.on_every_bar("bars_held", bars + 1)
    a.set_position_sizing(equity * 0.02 / atr_val)
```

---

## CLI Reference

### Compile

```bash
# From the alpha_sdk directory:
PYTHONPATH=. python -m alpha_sdk.cli compile <strategy.py> [-o <output.alpha>]

# If installed via pip:
alpha compile <strategy.py> [-o <output.alpha>]
```

Finds all `@alpha`-decorated functions in the file and compiles each to `.alpha`.

### Validate

```bash
PYTHONPATH=. python -m alpha_sdk.cli validate <file.alpha>
```

Checks:
- Required fields present (`alpha_version`, `metadata`, `signals`)
- All `IndicatorRef` names point to declared indicators
- All `Param` names point to declared parameters
- All `StateVar` names point to declared state variables

---

## .alpha File Format

The `.alpha` file is JSON with this structure:

```json
{
  "alpha_version": "1.0",
  "metadata": {
    "name": "StrategyName",
    "author": "you",
    "description": "What it does",
    "created_at": "2024-01-01T00:00:00Z",
    "universe": ["AAPL", "MSFT"]
  },
  "params": {
    "fast_period": { "type": "int", "default": 10, "min": 5, "max": 200 }
  },
  "state_vars": {
    "bars_held": { "type": "int", "initial": 0 }
  },
  "indicators": {
    "fast_sma": {
      "func": "SMA",
      "args": [
        { "type": "DataField", "field": "close" },
        { "type": "Param", "name": "fast_period" }
      ]
    }
  },
  "signals": {
    "entry": {
      "priority": 1,
      "condition": { "type": "Compare", "op": "Gt", "left": ..., "right": ... },
      "action": "Long",
      "state_updates": {}
    }
  },
  "state_transitions": {},
  "position_sizing": null
}
```

You can hand-write `.alpha` files directly if you prefer — they're just JSON.

---

## Gotchas

### 1. Use `&`/`|`, not `and`/`or`

```python
# WRONG — Python short-circuits, only evaluates left side
close > ma and volume > 1000000

# CORRECT — builds AST node
(close > ma) & (volume > 1000000)
```

### 2. Parentheses matter

`&` and `|` have higher precedence than `>`, `<` in Python:

```python
# WRONG — parsed as close > (ma & volume) > 1000000
close > ma & volume > 1000000

# CORRECT
(close > ma) & (volume > 1000000)
```

### 3. No Python control flow

```python
# WRONG — this executes Python if/else, doesn't build AST
if rsi_val > 70:
    signal = -1.0
else:
    signal = 1.0

# CORRECT — use if_else() which builds an AST node
signal = if_else(rsi_val > 70, -1.0, 1.0)
```

### 4. Indicators must be registered

```python
# WRONG — inline indicator, not registered
a.signal("buy", sma(close, 20) > sma(close, 50), action="Long")

# CORRECT — register first, then reference
fast = a.indicator("fast", sma(close, 20))
slow = a.indicator("slow", sma(close, 50))
a.signal("buy", fast > slow, action="Long")
```

### 5. State update ordering

Signal state updates run before `on_every_bar`. If you reset a counter in a signal and increment in `on_every_bar`, the counter will be 1 (not 0) at the end of the signal bar.

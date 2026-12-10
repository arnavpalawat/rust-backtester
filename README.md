# Rust Backtester

A high-performance backtesting engine written in Rust with Python bindings. Strategies can be authored in Python using either direct Python callbacks or the `.alpha` file format — a JSON-based intermediate representation that compiles from a Python SDK.

## Architecture

```
Python Strategy (.py)
        │
        ├─── Direct: implement on_bar() → Rust engine via PyO3
        │
        └─── Alpha SDK: @alpha decorator → .alpha file → Rust AlphaStrategy
```

**Engine pipeline per bar:**

```
CSV loader → Bar → Portfolio.update_market_value
                  → Strategy.on_bar (indicators, signals, orders)
                  → Broker.process_order (slippage, commission, gap-through)
                  → Portfolio.apply_fill (long/short/flip)
                  → TradeLog + equity snapshot
```

## Features

- **Indicators**: SMA, EMA, RSI, ATR, StdDev, RollingMin, RollingMax, FVG (Fair Value Gap), SwingBreak (Break of Structure)
- **Configurable source**: indicators accept any OHLCV field, not just close
- **Indicator warmup**: `ready()` trait prevents signals from firing on incomplete data
- **Short selling**: full support for long, short, partial close, and position flipping
- **Limit order gap-through**: limit orders fill at open price when the market gaps through
- **Kill-zone session filters**: time-of-day fields (`hour`, `minute`, `day_of_week`) for session-based filtering
- **Schema validation**: `AlphaFile::validate()` checks indicator, state_var, and param references at load time
- **Bounded history**: VecDeque-backed lookback capped at `max_lookback` (default 500) to prevent O(n) memory growth
- **Data loaders**: standard CSV and HistData.com ASCII format with OHLC validation
- **Relative-tolerance float comparison**: Eq/Neq in expressions scale tolerance by magnitude

## Quick Start

### Option 1: Direct Python Strategy

```python
from rust_backtester import Backtester

class MyStrategy:
    def on_bar(self, ctx):
        closes = ctx["history_close"]
        if len(closes) > 20:
            sma = sum(closes[-20:]) / 20
            if ctx["close"] > sma and ctx["position_qty"] <= 0:
                return [{"side": "buy", "quantity": 100, "type": "market"}]
            elif ctx["close"] < sma and ctx["position_qty"] > 0:
                return [{"side": "sell", "quantity": ctx["position_qty"], "type": "market"}]
        return []

bt = Backtester("data.csv", initial_cash=100_000.0)
result = bt.run(MyStrategy())
print(result)
```

### Option 2: Alpha SDK (Recommended for Complex Strategies)

Write strategies in Python with operator overloading, compile to `.alpha` files, run in Rust:

```python
from alpha_sdk import alpha, close, volume, sma, atr

@alpha(name="GoldenCross", universe=["AAPL", "MSFT"])
def golden_cross(a):
    fast = a.indicator("fast_sma", sma(close, a.param("fast", default=10)))
    slow = a.indicator("slow_sma", sma(close, a.param("slow", default=30)))

    a.signal("entry", fast.crosses_above(slow) & (volume > 500_000), action="Long")
    a.signal("exit", fast.crosses_below(slow), action="Flat")
```

Compile and run:

```bash
cd alpha_sdk && PYTHONPATH=. python -m alpha_sdk.cli compile ../strategies/golden_cross.py -o golden_cross.alpha
```

Then load in Rust:

```rust
let mut strategy = AlphaStrategy::from_file("golden_cross.alpha")?;
engine.run(&mut strategy)?;
```

## Project Structure

```
src/
├── alpha/              # .alpha file consumer
│   ├── expr.rs         # Expression tree (tagged enum + serde)
│   ├── schema.rs       # AlphaFile JSON schema + validate()
│   ├── eval.rs         # Recursive expression evaluator (relative-tolerance comparisons)
│   ├── indicators.rs   # SMA, EMA, RSI, ATR, StdDev, RollingMin/Max, FVG, SwingBreak
│   ├── context.rs      # Bar data + eval context (VecDeque history, time fields)
│   ├── signal.rs       # Priority-ordered signal resolution
│   ├── error.rs        # Alpha-specific errors
│   └── strategy.rs     # AlphaStrategy implementing StrategyCallback
├── data/               # Bar, BarSeries, CSV loader, HistData loader
├── engine/             # Backtest loop, event queue, bounded history
├── execution/          # Order types, simulated broker (slippage, gap-through)
├── portfolio/          # Position tracking (long/short/flip), equity curve
├── stats/              # Metrics (Sharpe, drawdown, profit factor), trade log
├── strategy/           # StrategyCallback trait, PyStrategy bridge
├── errors.rs           # BacktestError enum
└── python/             # PyO3 bindings

alpha_sdk/              # Python SDK for authoring .alpha files
├── alpha_sdk/
│   ├── expr.py         # AST nodes with operator overloading
│   ├── indicators.py   # Data fields + indicator constructors
│   ├── strategy.py     # AlphaBuilder + @alpha decorator
│   └── cli.py          # CLI: compile, validate
└── pyproject.toml

examples/
├── golden_cross.py     # Example alpha SDK strategy
├── golden_cross.alpha  # Compiled output
├── lit_strategy.alpha  # LIT (Liquidity Inducement Theorem) ICT strategy
├── sma_crossover.py    # Example direct Python strategy
├── run_alpha.py        # Alpha runner script
└── sample_data.csv

scripts/
└── download_histdata.sh  # HistData.com forex data download helper
```

## Building

```bash
# Rust
cargo check

# Python bindings (via maturin)
pip install maturin
maturin develop

# Alpha SDK
cd alpha_sdk && pip install -e .
```

## Testing

```bash
cargo test --lib
```

from rust_backtester import Backtester


class BuyAndHold:
    """Buy on first bar, hold forever."""

    def __init__(self):
        self.bought = False

    def on_init(self):
        pass

    def on_bar(self, ctx):
        if not self.bought and ctx["bar_index"] == 0:
            self.bought = True
            qty = ctx["cash"] * 0.95 / ctx["close"]
            return [{"side": "buy", "quantity": qty, "type": "market"}]
        return []

    def on_order_filled(self, fill):
        pass


class SmaCrossover:
    """Simple SMA crossover strategy."""

    def __init__(self, fast=10, slow=30):
        self.fast = fast
        self.slow = slow

    def on_init(self):
        pass

    def on_bar(self, ctx):
        closes = ctx["history_close"]
        if len(closes) < self.slow:
            return []

        fast_sma = sum(closes[-self.fast :]) / self.fast
        slow_sma = sum(closes[-self.slow :]) / self.slow
        pos = ctx["position_qty"]

        if fast_sma > slow_sma and pos <= 0:
            qty = ctx["cash"] * 0.95 / ctx["close"]
            return [{"side": "buy", "quantity": qty, "type": "market"}]
        elif fast_sma < slow_sma and pos > 0:
            return [{"side": "sell", "quantity": pos, "type": "market"}]
        return []

    def on_order_filled(self, fill):
        pass


def test_buy_and_hold():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    result = bt.run(BuyAndHold())

    assert result.num_trades == 0  # never sells, so no completed trades
    assert len(result.equity_curve()) > 0
    assert result.equity_curve()[0] > 0


def test_sma_crossover():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    result = bt.run(SmaCrossover(fast=10, slow=30))

    assert len(result.equity_curve()) > 0
    assert result.max_drawdown_pct >= 0
    assert repr(result)  # __repr__ works


def test_custom_params():
    bt = Backtester(
        "examples/sample_data.csv",
        initial_cash=50_000.0,
        commission=0.002,
        slippage=0.001,
    )
    result = bt.run(BuyAndHold())
    assert len(result.equity_curve()) > 0
    # With higher commission/slippage, equity should be lower than initial
    # on first bar (due to buy cost)

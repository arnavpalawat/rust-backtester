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


# --- Alpha file tests ---


def test_run_alpha_golden_cross():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    result = bt.run_alpha("examples/golden_cross.alpha")

    assert len(result.equity_curve()) > 0
    assert result.equity_curve()[0] > 0
    assert result.max_drawdown_pct >= 0
    assert repr(result)


def test_run_alpha_with_param_overrides():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)

    result_default = bt.run_alpha("examples/golden_cross.alpha")
    result_custom = bt.run_alpha(
        "examples/golden_cross.alpha",
        param_overrides={"fast_period": 5.0, "slow_period": 50.0},
    )

    assert len(result_default.equity_curve()) > 0
    assert len(result_custom.equity_curve()) > 0


def test_run_alpha_bad_path():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    try:
        bt.run_alpha("nonexistent/file.alpha")
        assert False, "Should have raised"
    except ValueError:
        pass


def test_run_alpha_json():
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    alpha_json = """{
        "alpha_version": "1.0",
        "metadata": {"name": "Test", "author": "", "description": "", "universe": []},
        "params": {},
        "state_vars": {},
        "indicators": {},
        "signals": {
            "buy_signal": {
                "priority": 1,
                "condition": {
                    "type": "Compare", "op": "Gt",
                    "left": {"type": "DataField", "field": "close"},
                    "right": {"type": "Literal", "value": 160.0}
                },
                "action": "Long",
                "state_updates": {}
            }
        },
        "state_transitions": {},
        "position_sizing": null
    }"""
    result = bt.run_alpha_json(alpha_json)
    assert len(result.equity_curve()) > 0

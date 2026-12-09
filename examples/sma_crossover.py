from rust_backtester import Backtester
from rust_backtester.strategy import Strategy


class SmaCrossover(Strategy):
    def __init__(self, fast_period=10, slow_period=30):
        self.fast = fast_period
        self.slow = slow_period

    def on_bar(self, ctx):
        closes = ctx["history_close"]
        orders = []

        if len(closes) < self.slow:
            return orders

        fast_sma = sum(closes[-self.fast :]) / self.fast
        slow_sma = sum(closes[-self.slow :]) / self.slow
        position = ctx["position_qty"]

        if fast_sma > slow_sma and position <= 0:
            qty = ctx["cash"] * 0.95 / ctx["close"]
            orders.append({"side": "buy", "quantity": qty, "type": "market"})
        elif fast_sma < slow_sma and position > 0:
            orders.append({"side": "sell", "quantity": position, "type": "market"})

        return orders

    def on_order_filled(self, fill):
        print(f"  Filled: {fill['side']} {fill['quantity']:.2f} @ {fill['price']:.2f}")


if __name__ == "__main__":
    bt = Backtester("examples/sample_data.csv", initial_cash=100_000.0)
    result = bt.run(SmaCrossover(fast_period=10, slow_period=30))
    print(result)
    print(f"\nEquity curve length: {len(result.equity_curve())}")
    print(f"Trades: {result.trades()}")

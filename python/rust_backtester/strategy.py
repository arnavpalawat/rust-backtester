"""Base class for user strategies.

Not required -- any object with on_bar() works -- but provides
documentation and IDE hints.
"""


class Strategy:
    def on_init(self):
        """Called once before backtest starts."""
        pass

    def on_bar(self, ctx: dict) -> list[dict]:
        """Called on each bar. Return a list of order dicts.

        ctx keys:
            bar_index: int
            timestamp: str
            open, high, low, close, volume: float
            cash: float
            position_qty: float
            equity: float
            history_close: list[float]

        Order dict keys:
            side: "buy" | "sell"
            quantity: float
            type: "market" (default) | "limit"
            price: float (required for limit orders)
        """
        return []

    def on_order_filled(self, fill: dict):
        """Called when an order is filled.

        fill keys:
            side: str
            quantity: float
            price: float
            commission: float
        """
        pass

"""
Run an alpha file through the Rust backtester.

Usage:
    python examples/run_alpha.py
    python examples/run_alpha.py --fast 5 --slow 50
"""
import argparse

from rust_backtester import Backtester


def main():
    parser = argparse.ArgumentParser(description="Run alpha backtest")
    parser.add_argument(
        "--alpha", default="examples/golden_cross.alpha", help="Path to .alpha file"
    )
    parser.add_argument(
        "--data", default="examples/sample_data.csv", help="Path to CSV data"
    )
    parser.add_argument("--cash", type=float, default=100_000.0, help="Initial cash")
    parser.add_argument("--fast", type=float, default=None, help="Override fast_period")
    parser.add_argument("--slow", type=float, default=None, help="Override slow_period")
    args = parser.parse_args()

    bt = Backtester(args.data, initial_cash=args.cash)

    overrides = {}
    if args.fast is not None:
        overrides["fast_period"] = args.fast
    if args.slow is not None:
        overrides["slow_period"] = args.slow

    result = bt.run_alpha(args.alpha, param_overrides=overrides if overrides else None)

    print(result)
    print(f"\nEquity curve length: {len(result.equity_curve())}")
    trades = result.trades()
    print(f"Completed trades: {len(trades)}")
    if trades:
        print("\nTrades:")
        for t in trades[:10]:
            print(
                f"  {t['side']} {t['quantity']:.2f} shares: "
                f"${t['entry_price']:.2f} -> ${t['exit_price']:.2f} "
                f"(PnL: ${t['pnl']:.2f})"
            )


if __name__ == "__main__":
    main()

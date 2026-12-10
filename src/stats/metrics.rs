use crate::stats::trade_log::TradeLog;

#[derive(Debug, Clone)]
pub struct BacktestMetrics {
    pub total_return_pct: f64,
    pub annual_return_pct: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown_pct: f64,
    pub win_rate: f64,
    pub num_trades: usize,
    pub profit_factor: f64,
}

impl BacktestMetrics {
    pub fn compute(equity_curve: &[f64], trade_log: &TradeLog, bars_per_year: f64) -> Self {
        let initial = equity_curve.first().copied().unwrap_or(0.0);
        let final_eq = equity_curve.last().copied().unwrap_or(0.0);

        let total_return_pct = if initial > 0.0 {
            (final_eq / initial - 1.0) * 100.0
        } else {
            0.0
        };

        let n_bars = equity_curve.len() as f64;
        let years = n_bars / bars_per_year;
        let annual_return_pct = if years > 0.0 && initial > 0.0 {
            ((final_eq / initial).powf(1.0 / years) - 1.0) * 100.0
        } else {
            0.0
        };

        // Daily returns
        let returns: Vec<f64> = equity_curve
            .windows(2)
            .map(|w| (w[1] - w[0]) / w[0])
            .collect();

        let sharpe_ratio = if returns.len() > 1 {
            let mean = returns.iter().sum::<f64>() / returns.len() as f64;
            let variance =
                returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (returns.len() - 1) as f64;
            let std = variance.sqrt();
            if std > 0.0 {
                mean / std * bars_per_year.sqrt()
            } else {
                0.0
            }
        } else {
            0.0
        };

        // Max drawdown
        let max_drawdown_pct = if equity_curve.is_empty() {
            0.0
        } else {
            let mut peak = equity_curve[0];
            let mut max_dd = 0.0_f64;
            for &eq in equity_curve {
                if eq > peak {
                    peak = eq;
                }
                if peak > 0.0 {
                    let dd = (peak - eq) / peak;
                    if dd > max_dd {
                        max_dd = dd;
                    }
                }
            }
            max_dd * 100.0
        };

        // Trade stats
        let trades = &trade_log.trades;
        let num_trades = trades.len();
        let winning = trades.iter().filter(|t| t.pnl > 0.0).count();
        let win_rate = if num_trades > 0 {
            winning as f64 / num_trades as f64 * 100.0
        } else {
            0.0
        };

        let gross_profit: f64 = trades.iter().filter(|t| t.pnl > 0.0).map(|t| t.pnl).sum();
        let gross_loss: f64 = trades
            .iter()
            .filter(|t| t.pnl < 0.0)
            .map(|t| t.pnl.abs())
            .sum();
        let profit_factor = if gross_loss > 0.0 {
            gross_profit / gross_loss
        } else if gross_profit > 0.0 {
            9999.99
        } else {
            0.0
        };

        Self {
            total_return_pct,
            annual_return_pct,
            sharpe_ratio,
            max_drawdown_pct,
            win_rate,
            num_trades,
            profit_factor,
        }
    }
}

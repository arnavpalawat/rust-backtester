use std::io::BufRead;
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use serde::Deserialize;

use crate::data::bar::BarSeries;
use crate::errors::BacktestError;

#[derive(Debug, Deserialize)]
struct CsvRow {
    timestamp: String,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

pub fn load_csv(path: &Path, timestamp_format: &str) -> Result<BarSeries, BacktestError> {
    let mut reader = csv::Reader::from_path(path)?;

    let mut timestamps = Vec::new();
    let mut open = Vec::new();
    let mut high = Vec::new();
    let mut low = Vec::new();
    let mut close = Vec::new();
    let mut volume = Vec::new();

    for (row_idx, result) in reader.deserialize().enumerate() {
        let row: CsvRow = result?;
        // Try parsing as datetime first, then fall back to date-only
        let ts = NaiveDateTime::parse_from_str(&row.timestamp, timestamp_format)
            .or_else(|_| {
                NaiveDate::parse_from_str(&row.timestamp, timestamp_format)
                    .map(|d| d.and_hms_opt(0, 0, 0).unwrap())
            })
            .map_err(|e| BacktestError::TimestampParse {
                value: row.timestamp.clone(),
                format: timestamp_format.to_string(),
                source: e,
            })?;

        // Validate OHLC data
        if row.volume < 0.0 {
            return Err(BacktestError::InvalidOhlc {
                row: row_idx + 1,
                reason: format!("negative volume {:.4}", row.volume),
            });
        }
        // Warn on OHLC inconsistencies but don't reject (common in real-world data)
        if row.low > row.open || row.open > row.high {
            eprintln!(
                "Warning: row {} OHLC inconsistency: open {:.4} not in [low {:.4}, high {:.4}]",
                row_idx + 1, row.open, row.low, row.high
            );
        }
        if row.low > row.close || row.close > row.high {
            eprintln!(
                "Warning: row {} OHLC inconsistency: close {:.4} not in [low {:.4}, high {:.4}]",
                row_idx + 1, row.close, row.low, row.high
            );
        }

        timestamps.push(ts);
        open.push(row.open);
        high.push(row.high);
        low.push(row.low);
        close.push(row.close);
        volume.push(row.volume);
    }

    if timestamps.is_empty() {
        return Err(BacktestError::EmptyData);
    }

    Ok(BarSeries {
        timestamps,
        open,
        high,
        low,
        close,
        volume,
    })
}

/// Load HistData.com ASCII format: semicolon-delimited, format `YYYYMMDD HHMMSS;O;H;L;C;V`
/// No header row. Timestamps are in the format `%Y%m%d %H%M%S`.
pub fn load_histdata_csv(path: &Path) -> Result<BarSeries, BacktestError> {
    let file = std::fs::File::open(path).map_err(|e| {
        BacktestError::Io(e)
    })?;
    let reader = std::io::BufReader::new(file);

    let mut timestamps = Vec::new();
    let mut open = Vec::new();
    let mut high = Vec::new();
    let mut low = Vec::new();
    let mut close = Vec::new();
    let mut volume = Vec::new();

    for (row_idx, line) in reader.lines().enumerate() {
        let line = line.map_err(BacktestError::Io)?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(';').collect();
        if parts.len() < 6 {
            return Err(BacktestError::InvalidOhlc {
                row: row_idx + 1,
                reason: format!("expected 6 semicolon-delimited fields, got {}", parts.len()),
            });
        }

        let ts = NaiveDateTime::parse_from_str(parts[0].trim(), "%Y%m%d %H%M%S")
            .map_err(|e| BacktestError::TimestampParse {
                value: parts[0].to_string(),
                format: "%Y%m%d %H%M%S".to_string(),
                source: e,
            })?;

        let o: f64 = parts[1].trim().parse().map_err(|_| BacktestError::InvalidOhlc {
            row: row_idx + 1,
            reason: format!("invalid open: {}", parts[1]),
        })?;
        let h: f64 = parts[2].trim().parse().map_err(|_| BacktestError::InvalidOhlc {
            row: row_idx + 1,
            reason: format!("invalid high: {}", parts[2]),
        })?;
        let l: f64 = parts[3].trim().parse().map_err(|_| BacktestError::InvalidOhlc {
            row: row_idx + 1,
            reason: format!("invalid low: {}", parts[3]),
        })?;
        let c: f64 = parts[4].trim().parse().map_err(|_| BacktestError::InvalidOhlc {
            row: row_idx + 1,
            reason: format!("invalid close: {}", parts[4]),
        })?;
        let v: f64 = parts[5].trim().parse().unwrap_or(0.0);

        timestamps.push(ts);
        open.push(o);
        high.push(h);
        low.push(l);
        close.push(c);
        volume.push(v);
    }

    if timestamps.is_empty() {
        return Err(BacktestError::EmptyData);
    }

    Ok(BarSeries {
        timestamps,
        open,
        high,
        low,
        close,
        volume,
    })
}

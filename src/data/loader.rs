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

    for result in reader.deserialize() {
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
        timestamps.push(ts);
        open.push(row.open);
        high.push(row.high);
        low.push(row.low);
        close.push(row.close);
        volume.push(row.volume);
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

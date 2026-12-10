use thiserror::Error;

#[derive(Error, Debug)]
pub enum BacktestError {
    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    #[error("Invalid timestamp '{value}' with format '{format}': {source}")]
    TimestampParse {
        value: String,
        format: String,
        source: chrono::ParseError,
    },

    #[error("Insufficient data: need {need} bars, got {got}")]
    InsufficientData { need: usize, got: usize },

    #[error("Strategy error: {0}")]
    Strategy(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Empty data: no bars loaded from CSV")]
    EmptyData,

    #[error("Invalid OHLC data at row {row}: {reason}")]
    InvalidOhlc { row: usize, reason: String },

    #[error("Insufficient funds: need {need:.2}, have {have:.2}")]
    InsufficientFunds { need: f64, have: f64 },

    #[error("Insufficient position: need {need:.2}, have {have:.2}")]
    InsufficientPosition { need: f64, have: f64 },
}

impl From<BacktestError> for pyo3::PyErr {
    fn from(e: BacktestError) -> pyo3::PyErr {
        pyo3::exceptions::PyRuntimeError::new_err(e.to_string())
    }
}

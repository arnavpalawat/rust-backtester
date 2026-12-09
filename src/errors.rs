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
}

impl From<BacktestError> for pyo3::PyErr {
    fn from(e: BacktestError) -> pyo3::PyErr {
        pyo3::exceptions::PyRuntimeError::new_err(e.to_string())
    }
}

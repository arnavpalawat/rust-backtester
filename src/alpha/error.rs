use thiserror::Error;

#[derive(Error, Debug)]
pub enum AlphaError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("division by zero")]
    DivisionByZero,

    #[error("type error: expected {expected}, got {got}")]
    TypeError { expected: String, got: String },

    #[error("unknown parameter: {0}")]
    UnknownParam(String),

    #[error("unknown indicator: {0}")]
    UnknownIndicator(String),

    #[error("unknown state variable: {0}")]
    UnknownStateVar(String),

    #[error("unknown data field: {0}")]
    UnknownField(String),

    #[error("unknown indicator function: {0}")]
    UnknownIndicatorFunc(String),

    #[error("indicator '{name}' needs {expected} args, got {got}")]
    IndicatorArgCount {
        name: String,
        expected: usize,
        got: usize,
    },

    #[error("insufficient history: need {need} bars, have {have}")]
    InsufficientHistory { need: usize, have: usize },

    #[error("validation error: {0}")]
    Validation(String),
}

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::expr::Expr;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AlphaFile {
    pub alpha_version: String,
    pub metadata: Metadata,
    #[serde(default)]
    pub params: HashMap<String, ParamDef>,
    #[serde(default)]
    pub state_vars: HashMap<String, StateVarDef>,
    #[serde(default)]
    pub indicators: HashMap<String, IndicatorDef>,
    pub signals: HashMap<String, SignalDef>,
    #[serde(default)]
    pub state_transitions: HashMap<String, Expr>,
    pub position_sizing: Option<PositionSizing>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Metadata {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub universe: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParamDef {
    #[serde(rename = "type")]
    pub param_type: String,
    pub default: serde_json::Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StateVarDef {
    #[serde(rename = "type")]
    pub var_type: String,
    pub initial: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IndicatorDef {
    pub func: String,
    #[serde(default)]
    pub args: Vec<Expr>,
    pub expr: Option<Expr>,
    #[serde(default = "default_source")]
    pub source: String,
}

fn default_source() -> String {
    "close".into()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SignalDef {
    pub priority: i32,
    pub condition: Expr,
    pub action: Action,
    #[serde(default)]
    pub state_updates: HashMap<String, Expr>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum Action {
    Long,
    Short,
    Flat,
    ReduceHalf,
    Custom(Expr),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PositionSizing {
    pub method: String,
    pub size_expr: Expr,
}

impl AlphaFile {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn from_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&content)?)
    }
}

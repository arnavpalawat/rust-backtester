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

    /// Validate that all references within expressions are consistent with
    /// the declared indicators, state_vars, and params. Also checks that
    /// signal priorities are unique.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();

        // Collect all expressions to validate
        let mut all_exprs: Vec<&Expr> = Vec::new();
        for signal in self.signals.values() {
            all_exprs.push(&signal.condition);
            for expr in signal.state_updates.values() {
                all_exprs.push(expr);
            }
            if let Action::Custom(ref expr) = signal.action {
                all_exprs.push(expr);
            }
        }
        for expr in self.state_transitions.values() {
            all_exprs.push(expr);
        }
        if let Some(ref ps) = self.position_sizing {
            all_exprs.push(&ps.size_expr);
        }
        // Also check indicator arg expressions
        for ind in self.indicators.values() {
            for arg_expr in &ind.args {
                all_exprs.push(arg_expr);
            }
            if let Some(ref expr) = ind.expr {
                all_exprs.push(expr);
            }
        }

        // Walk all expressions and collect referenced names
        let mut ref_indicators = std::collections::HashSet::new();
        let mut ref_state_vars = std::collections::HashSet::new();
        let mut ref_params = std::collections::HashSet::new();
        for expr in &all_exprs {
            collect_refs(expr, &mut ref_indicators, &mut ref_state_vars, &mut ref_params);
        }

        // Check indicator references
        for name in &ref_indicators {
            if !self.indicators.contains_key(name.as_str()) {
                errors.push(format!("Expression references undeclared indicator '{}'", name));
            }
        }

        // Check state_var references
        for name in &ref_state_vars {
            if !self.state_vars.contains_key(name.as_str()) {
                errors.push(format!("Expression references undeclared state_var '{}'", name));
            }
        }

        // Check param references
        for name in &ref_params {
            if !self.params.contains_key(name.as_str()) {
                errors.push(format!("Expression references undeclared param '{}'", name));
            }
        }

        // Check signal priorities are unique
        let mut seen_priorities = std::collections::HashMap::new();
        for (sig_name, sig_def) in &self.signals {
            if let Some(prev_name) = seen_priorities.insert(sig_def.priority, sig_name.clone()) {
                errors.push(format!(
                    "Duplicate signal priority {}: '{}' and '{}'",
                    sig_def.priority, prev_name, sig_name
                ));
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Recursively walk an Expr tree and collect all referenced indicator, state_var, and param names.
fn collect_refs(
    expr: &Expr,
    indicators: &mut std::collections::HashSet<String>,
    state_vars: &mut std::collections::HashSet<String>,
    params: &mut std::collections::HashSet<String>,
) {
    match expr {
        Expr::IndicatorRef { name } => {
            indicators.insert(name.clone());
        }
        Expr::StateVar { name } => {
            state_vars.insert(name.clone());
        }
        Expr::Param { name } => {
            params.insert(name.clone());
        }
        Expr::BinOp { left, right, .. } => {
            collect_refs(left, indicators, state_vars, params);
            collect_refs(right, indicators, state_vars, params);
        }
        Expr::UnaryOp { operand, .. } => {
            collect_refs(operand, indicators, state_vars, params);
        }
        Expr::Compare { left, right, .. } => {
            collect_refs(left, indicators, state_vars, params);
            collect_refs(right, indicators, state_vars, params);
        }
        Expr::BoolOp { values, .. } => {
            for v in values {
                collect_refs(v, indicators, state_vars, params);
            }
        }
        Expr::IfElse {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_refs(cond, indicators, state_vars, params);
            collect_refs(then_expr, indicators, state_vars, params);
            collect_refs(else_expr, indicators, state_vars, params);
        }
        Expr::Cross { left, right, .. } => {
            collect_refs(left, indicators, state_vars, params);
            collect_refs(right, indicators, state_vars, params);
        }
        Expr::Lookback { expr, .. } => {
            collect_refs(expr, indicators, state_vars, params);
        }
        Expr::IndicatorCall { args, .. } => {
            for arg in args {
                collect_refs(arg, indicators, state_vars, params);
            }
        }
        // Leaf nodes with no references
        Expr::Literal { .. } | Expr::LitBool { .. } | Expr::LitStr { .. } | Expr::DataField { .. } => {}
    }
}

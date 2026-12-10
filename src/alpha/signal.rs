use std::collections::HashMap;

use super::context::EvalContext;
use super::error::AlphaError;
use super::eval::{eval, Value};
use super::schema::{Action, SignalDef};

pub struct SignalResult {
    pub action: Action,
    pub state_updates: HashMap<String, f64>,
}

pub fn resolve_signals(
    signals: &HashMap<String, SignalDef>,
    ctx: &EvalContext,
) -> Result<Option<SignalResult>, AlphaError> {
    let mut sorted: Vec<(&String, &SignalDef)> = signals.iter().collect();
    sorted.sort_by_key(|(_, s)| s.priority);

    for (_name, signal) in sorted {
        let cond = match eval(&signal.condition, ctx) {
            Ok(v) => v,
            Err(AlphaError::InsufficientHistory { .. }) => continue,
            Err(e) => return Err(e),
        };
        if cond.as_bool()? {
            let mut state_updates = HashMap::new();
            for (var, expr) in &signal.state_updates {
                if let Value::Num(v) = eval(expr, ctx)? {
                    state_updates.insert(var.clone(), v);
                }
            }
            return Ok(Some(SignalResult {
                action: signal.action.clone(),
                state_updates,
            }));
        }
    }

    Ok(None)
}

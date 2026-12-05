//! QA edge cases for the `if` block (T11).

use ahw_core::model::Workflow;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

fn if_workflow(expr: Value) -> Workflow {
    let wf = json!({ "schema_version": 1,
        "blocks": [{ "id": "c", "kind": "if", "config": { "expr": expr },
            "inputs": [{ "name": "in", "type": "json" }],
            "outputs": [{ "name": "true", "type": "json" }, { "name": "false", "type": "json" }] }],
        "wires": [] });
    Workflow::from_json(&wf.to_string()).unwrap()
}

#[test]
fn non_string_expr_is_refused_at_load() {
    let types = PortTypes::default();
    for expr in [json!(5), json!(true), json!(["data.x"])] {
        let err = if_workflow(expr.clone())
            .validate(&types)
            .expect_err("non-string expr must be refused");
        assert!(err.to_string().contains("block `c`"), "{expr}: {err}");
    }
    if_workflow(json!("data.x > 1")).validate(&types).unwrap();
}

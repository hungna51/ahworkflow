fn main() {
    println!(
        "AHWorkflow {} (workflow schema v{})",
        env!("CARGO_PKG_VERSION"),
        ahw_core::WORKFLOW_SCHEMA_VERSION
    );
}

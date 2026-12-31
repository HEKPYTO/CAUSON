use causon::{Estimator, OutputFormat, Report, SCHEMA_VERSION, WindowBounds, WindowResult};

const EXPECTED_ROW: &str = "{\"v\":1,\"window\":{\"start\":0,\"end\":500},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":1.038657,\"p_value\":0.01,\"q_value\":0.02}";
const EXPECTED_NULL_ROW: &str = "{\"v\":1,\"window\":{\"start\":0,\"end\":500},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":1.038657,\"p_value\":null,\"q_value\":null}";

fn fixed_row() -> WindowResult {
    WindowResult {
        v: SCHEMA_VERSION,
        window: WindowBounds { start: 0, end: 500 },
        source: "X".to_string(),
        target: "Y".to_string(),
        measure: "transfer_entropy".to_string(),
        estimator: Estimator::Discrete,
        lags: [1, 1],
        surrogates: 199,
        seed: 7,
        alpha: 0.05,
        estimate: 1.038657,
        p_value: Some(0.01),
        q_value: Some(0.02),
    }
}

fn null_row() -> WindowResult {
    WindowResult {
        p_value: None,
        q_value: None,
        ..fixed_row()
    }
}

#[test]
fn jsonl_row_matches_frozen_schema() {
    let report = Report {
        rows: vec![fixed_row()],
    };
    assert_eq!(report.to_jsonl(), format!("{EXPECTED_ROW}\n"));
}

#[test]
fn null_p_and_q_values_serialize_as_null_in_field_order() {
    let report = Report {
        rows: vec![null_row()],
    };
    assert_eq!(report.to_jsonl(), format!("{EXPECTED_NULL_ROW}\n"));
}

#[test]
fn empty_report_serializes_to_empty_string() {
    let report = Report { rows: Vec::new() };
    assert_eq!(report.to_jsonl(), "");
}

#[test]
fn multiple_rows_are_newline_delimited_with_trailing_newline() {
    let report = Report {
        rows: vec![fixed_row(), null_row()],
    };
    assert_eq!(
        report.to_jsonl(),
        format!("{EXPECTED_ROW}\n{EXPECTED_NULL_ROW}\n")
    );
}

#[test]
fn enums_serialize_lowercase() {
    assert_eq!(
        serde_json::to_string(&Estimator::Discrete).expect("serialize"),
        "\"discrete\""
    );
    assert_eq!(
        serde_json::to_string(&Estimator::Ordinal).expect("serialize"),
        "\"ordinal\""
    );
    assert_eq!(
        serde_json::to_string(&Estimator::Kernel).expect("serialize"),
        "\"kernel\""
    );
    assert_eq!(
        serde_json::to_string(&Estimator::Ksg).expect("serialize"),
        "\"ksg\""
    );
    assert_eq!(
        serde_json::to_string(&OutputFormat::Jsonl).expect("serialize"),
        "\"jsonl\""
    );
    assert_eq!(
        serde_json::to_string(&OutputFormat::Table).expect("serialize"),
        "\"table\""
    );
}

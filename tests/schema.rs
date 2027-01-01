use causon::{
    CausonError, Estimator, OutputFormat, Report, SCHEMA_VERSION, WindowBounds, WindowResult,
};

const EXPECTED_ROW: &str = "{\"v\":1,\"window\":{\"start\":0,\"end\":500},\"source\":\"X\",\"target\":\"Y\",\"measure\":\"transfer_entropy\",\"estimator\":\"discrete\",\"lags\":[1,1],\"surrogates\":199,\"seed\":7,\"alpha\":0.05,\"estimate\":1.038657,\"p_value\":0.01,\"q_value\":0.02}";

fn many_rows(count: usize) -> Report {
    let mut rows = Vec::with_capacity(count);
    for index in 0..count {
        let mut row = fixed_row();
        row.window = WindowBounds {
            start: index,
            end: index + 1,
        };
        rows.push(row);
    }
    Report { rows }
}

struct BrokenWriter {
    remaining: usize,
}

impl std::io::Write for BrokenWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "broken pipe",
            ));
        }
        let written = buf.len().min(self.remaining);
        self.remaining -= written;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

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
        p_value: 0.01,
        q_value: 0.02,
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
fn empty_report_serializes_to_empty_string() {
    let report = Report { rows: Vec::new() };
    assert_eq!(report.to_jsonl(), "");
}

#[test]
fn multiple_rows_are_newline_delimited_with_trailing_newline() {
    let report = Report {
        rows: vec![fixed_row(), fixed_row()],
    };
    assert_eq!(
        report.to_jsonl(),
        format!("{EXPECTED_ROW}\n{EXPECTED_ROW}\n")
    );
}

#[test]
fn write_jsonl_matches_to_jsonl() {
    for report in [
        Report { rows: Vec::new() },
        Report {
            rows: vec![fixed_row()],
        },
        Report {
            rows: vec![fixed_row(), fixed_row()],
        },
    ] {
        let mut output = Vec::new();
        report.write_jsonl(&mut output).expect("write jsonl");
        assert_eq!(output, report.to_jsonl().into_bytes());
    }
}

#[test]
fn write_jsonl_handles_many_windows() {
    let count = 10_000;
    let report = many_rows(count);
    let mut output = Vec::new();
    report.write_jsonl(&mut output).expect("write jsonl");
    assert_eq!(output, report.to_jsonl().into_bytes());
    assert_eq!(output.iter().filter(|&&byte| byte == b'\n').count(), count);
}

#[test]
fn write_jsonl_propagates_io_errors() {
    let report = Report {
        rows: vec![fixed_row()],
    };
    let mut writer = BrokenWriter { remaining: 0 };
    match report.write_jsonl(&mut writer) {
        Err(CausonError::Io(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
        }
        other => panic!("expected io error, got {other:?}"),
    }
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

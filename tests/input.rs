mod common;

use causon::input::{MAX_JSONL_LINE_BYTES, MAX_LEADING_PREFIX_BYTES};
use causon::{CausonError, Column, ColumnKind, Table, read_table};
use common::TempFile;

fn expect_data(result: Result<Table, CausonError>) -> String {
    match result {
        Err(CausonError::Data(message)) => message,
        other => panic!("expected data error, got {other:?}"),
    }
}

fn assert_jsonl_rejects(content: &str, kind: ColumnKind, needles: &[&str]) {
    let file = TempFile::new("jsonl-reject.jsonl", content);
    let message = expect_data(read_table(file.path(), &[("Y", kind)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(
        needles.iter().all(|needle| message.contains(needle)),
        "{message}"
    );
}

fn assert_csv_blank_rejected(name: &str, content: &str, line: &str) {
    let file = TempFile::new(name, content);
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains(line), "{message}");
    assert!(message.contains("blank"), "{message}");
}

#[cfg(unix)]
struct FifoPath {
    path: std::path::PathBuf,
}

#[cfg(unix)]
impl FifoPath {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("causon-fifo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let status = std::process::Command::new("mkfifo")
            .arg(&path)
            .status()
            .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");
        Self { path }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

#[cfg(unix)]
impl Drop for FifoPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(unix)]
fn read_fifo(
    name: &str,
    content: &str,
    columns: &[(&str, ColumnKind)],
) -> Result<Table, CausonError> {
    let fifo = FifoPath::new(name);
    let writer_path = fifo.path().to_path_buf();
    let writer_content = content.to_string();
    let writer = std::thread::spawn(move || {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(&writer_path)
            .expect("open fifo writer");
        file.write_all(writer_content.as_bytes())
            .expect("write fifo");
    });
    let result = read_table(fifo.path(), columns);
    writer.join().expect("join fifo writer");
    result
}

#[test]
fn csv_reads_selected_discrete_and_continuous_columns() {
    let file = TempFile::new(
        "good-both.csv",
        "X,Y,note\n1,0.5,a\n 2 , -1.25 ,b\n3,1e2,c\n-4,0,d\n",
    );
    let table = read_table(
        file.path(),
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Continuous)],
    )
    .expect("read table");
    assert_eq!(table.len(), 2);
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2, 3, -4])));
    assert_eq!(
        table.get("Y"),
        Some(&Column::Continuous(vec![0.5, -1.25, 100.0, 0.0]))
    );
    assert!(!table.contains_key("note"));
}

#[test]
fn csv_trims_selected_values_and_parses_quoted_selected_values() {
    let file = TempFile::new("quoted-selected.csv", "X,Y\n\" 7 \",\" 2.5 \"\n 3 , 4.5 \n");
    let table = read_table(
        file.path(),
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Continuous)],
    )
    .expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![7, 3])));
    assert_eq!(table.get("Y"), Some(&Column::Continuous(vec![2.5, 4.5])));
}

#[test]
fn csv_ignores_quoted_embedded_comma_in_unselected_column() {
    let file = TempFile::new(
        "embedded-comma.csv",
        "X,note\n1,\"hello, world\"\n2,\"a,b,c\"\n",
    );
    let table = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.len(), 1);
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2])));
}

#[test]
fn csv_ignores_malformed_unselected_values() {
    let file = TempFile::new(
        "malformed-unselected.csv",
        "X,note\n1,not-a-number\n2,NaN\n",
    );
    let table = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2])));
}

#[test]
fn csv_handles_utf8_bom() {
    let file = TempFile::new("bom.csv", "\u{feff}X,Y\n1,2\n");
    let table = read_table(
        file.path(),
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Discrete)],
    )
    .expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1])));
    assert_eq!(table.get("Y"), Some(&Column::Discrete(vec![2])));
}

#[test]
fn csv_rejects_leading_blank_line() {
    assert_csv_blank_rejected("leading-blank.csv", "\nX\n1\n", "line 1");
}

#[test]
fn csv_rejects_interior_blank_line() {
    assert_csv_blank_rejected("interior-blank.csv", "X\n1\n\n2\n", "line 3");
}

#[test]
fn csv_rejects_trailing_blank_line() {
    assert_csv_blank_rejected("trailing-blank.csv", "X\n1\n\n", "line 3");
}

#[test]
fn csv_rejects_crlf_blank_line_at_correct_line() {
    assert_csv_blank_rejected("crlf-blank.csv", "X\r\n1\r\n\r\n", "line 3");
}

#[test]
fn csv_rejects_leading_crlf_blank_line() {
    assert_csv_blank_rejected("leading-crlf-blank.csv", "\r\nX\n1\n", "line 1");
}

#[test]
fn csv_rejects_large_leading_newline_runs() {
    let lines = format!("{}X\n1\n", "\n".repeat(65_536));
    assert_csv_blank_rejected("large-leading-newlines.csv", &lines, "line 1");
    let crlf = format!("{}X\n1\n", "\r\n".repeat(32_768));
    assert_csv_blank_rejected("large-leading-crlf.csv", &crlf, "line 1");
}

#[test]
fn csv_rejects_excessive_leading_whitespace_prefix() {
    let mut prefix = " \t\u{0c}".repeat(MAX_LEADING_PREFIX_BYTES / 3 + 1);
    prefix.truncate(MAX_LEADING_PREFIX_BYTES + 1);
    let content = format!("{prefix}X\n1\n");
    let file = TempFile::new("oversized-prefix.csv", &content);
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("leading whitespace"), "{message}");
}

#[test]
fn csv_reports_crlf_and_cr_value_error_lines() {
    let crlf = TempFile::new("crlf-value.csv", "X,Y\r\n0,0\r\nZZ,1\r\n");
    let message = expect_data(read_table(crlf.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 3"), "{message}");

    let cr = TempFile::new("cr-value.csv", "X,Y\r0,0\rZZ,1\r");
    let message = expect_data(read_table(cr.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 3"), "{message}");
}

#[test]
fn csv_reports_crlf_and_cr_short_row_lines() {
    let crlf = TempFile::new("crlf-short.csv", "X,Y\r\n1,2\r\n3\r\n");
    let message = expect_data(read_table(crlf.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 3"), "{message}");

    let cr = TempFile::new("cr-short.csv", "X,Y\r1,2\r3\r");
    let message = expect_data(read_table(cr.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 3"), "{message}");
}

#[test]
fn csv_preserves_crlf_inside_quoted_field() {
    let file = TempFile::new("quoted-crlf.csv", "\"A\r\nB\",X\r\n1,2\r\n");
    let table = read_table(file.path(), &[("A\r\nB", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("A\r\nB"), Some(&Column::Discrete(vec![1])));
}

#[test]
fn csv_replays_whitespace_prefix_before_header() {
    let file = TempFile::new("whitespace-prefix-header.csv", "\t  \t X\n1\n");
    let table = read_table(file.path(), &[("\t  \t X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("\t  \t X"), Some(&Column::Discrete(vec![1])));
}

#[test]
fn csv_allows_quoted_multiline_field_with_blank_line() {
    let file = TempFile::new(
        "quoted-blank.csv",
        "X,note\n1,\"line one\n\nline three\"\n2,\"tail\n\"\n",
    );
    let table = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2])));
}

#[test]
fn csv_allows_quoted_escaped_quotes_with_blank_line() {
    let file = TempFile::new(
        "quoted-escaped-blank.csv",
        "X,note\n1,\"a\"\"b\n\nc\"\n2,plain\n",
    );
    let table = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2])));
}

#[test]
fn csv_allows_single_trailing_newline() {
    let with_newline = TempFile::new("trailing-newline.csv", "X\n1\n");
    let table =
        read_table(with_newline.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1])));

    let without_newline = TempFile::new("no-trailing-newline.csv", "X\n1");
    let table =
        read_table(without_newline.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1])));
}

#[test]
fn jsonl_handles_utf8_bom() {
    let file = TempFile::new("bom.jsonl", "\u{feff}{\"X\":1}\n{\"X\":2}\n");
    let table = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, 2])));
}

#[cfg(unix)]
#[test]
fn unix_fifo_csv_and_jsonl_inputs_are_readable() {
    let csv = read_fifo(
        "csv",
        "X,Y\n1,0.5\n2,1.5\n",
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Continuous)],
    )
    .expect("read csv fifo");
    assert_eq!(csv.get("X"), Some(&Column::Discrete(vec![1, 2])));
    assert_eq!(csv.get("Y"), Some(&Column::Continuous(vec![0.5, 1.5])));

    let jsonl = read_fifo(
        "jsonl",
        "{\"X\":1,\"Y\":0.5}\n{\"X\":2,\"Y\":1.5}\n",
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Continuous)],
    )
    .expect("read jsonl fifo");
    assert_eq!(jsonl.get("X"), Some(&Column::Discrete(vec![1, 2])));
    assert_eq!(jsonl.get("Y"), Some(&Column::Continuous(vec![0.5, 1.5])));
}

#[test]
fn jsonl_rejects_duplicate_selected_key() {
    let file = TempFile::new("jsonl-duplicate-selected.jsonl", "{\"X\":1,\"X\":2}\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("duplicate"), "{message}");
    assert!(message.contains("X"), "{message}");
}

#[test]
fn jsonl_rejects_duplicate_unselected_key() {
    let file = TempFile::new(
        "jsonl-duplicate-unselected.jsonl",
        "{\"X\":1}\n{\"X\":2,\"extra\":1,\"extra\":2}\n",
    );
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("duplicate"), "{message}");
    assert!(message.contains("extra"), "{message}");
}

#[test]
fn jsonl_rejects_escaped_equivalent_duplicate_key() {
    let file = TempFile::new("jsonl-duplicate-escaped.jsonl", "{\"X\":1,\"\\u0058\":2}\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("duplicate"), "{message}");
    assert!(message.contains("X"), "{message}");
}

#[test]
fn csv_rejects_empty_header() {
    let file = TempFile::new("empty-header.csv", "X,,Y\n1,2,3\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("column 2"), "{message}");
    assert!(message.contains("empty"), "{message}");
}

#[test]
fn csv_rejects_duplicate_header() {
    let file = TempFile::new("duplicate-header.csv", "X,X\n1,2\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("column 2"), "{message}");
    assert!(message.contains("duplicate"), "{message}");
    assert!(message.contains("X"), "{message}");
}

#[test]
fn csv_header_names_are_exact_without_trimming() {
    let file = TempFile::new("header-no-trim.csv", " X,Y\n1,2\n");
    let missing = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(missing.contains("missing selected column"), "{missing}");
    assert!(missing.contains("X"), "{missing}");
    let table = read_table(file.path(), &[(" X", ColumnKind::Discrete)]).expect("read table");
    assert_eq!(table.get(" X"), Some(&Column::Discrete(vec![1])));
}

#[test]
fn csv_rejects_short_and_long_rows_with_line_context() {
    let short = TempFile::new("short-row.csv", "X,Y\n1\n");
    let message = expect_data(read_table(short.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&short.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 2"), "{message}");

    let long = TempFile::new("long-row.csv", "X,Y\n1,2,3\n");
    let message = expect_data(read_table(long.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&long.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 2"), "{message}");
}

#[test]
fn csv_rejects_missing_selected_column() {
    let file = TempFile::new("missing-column.csv", "X,Y\n1,2\n");
    let message = expect_data(read_table(file.path(), &[("Z", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("missing selected column"), "{message}");
    assert!(message.contains("Z"), "{message}");
}

#[test]
fn csv_rejects_empty_and_whitespace_only_values() {
    let empty = TempFile::new("empty-value.csv", "X,Y\n1,\n");
    let message = expect_data(read_table(empty.path(), &[("Y", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'Y'"), "{message}");
    assert!(message.contains("missing value"), "{message}");

    let spaces = TempFile::new("blank-value.csv", "X,Y\n1,   \n");
    let message = expect_data(read_table(spaces.path(), &[("Y", ColumnKind::Continuous)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'Y'"), "{message}");
    assert!(message.contains("missing value"), "{message}");
}

#[test]
fn csv_rejects_non_integer_and_overflow_discrete_values() {
    let decimal = TempFile::new("csv-decimal-discrete.csv", "X\n1.5\n");
    let message = expect_data(read_table(decimal.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'X'"), "{message}");

    let text = TempFile::new("csv-text-discrete.csv", "X\nabc\n");
    let message = expect_data(read_table(text.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'X'"), "{message}");

    let overflow = TempFile::new("csv-overflow-discrete.csv", "X\n2147483648\n");
    let message = expect_data(read_table(overflow.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'X'"), "{message}");
}

#[test]
fn csv_rejects_non_finite_continuous_values() {
    let nan = TempFile::new("nan.csv", "Y\nNaN\n");
    let message = expect_data(read_table(nan.path(), &[("Y", ColumnKind::Continuous)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'Y'"), "{message}");

    let inf = TempFile::new("inf.csv", "Y\ninf\n");
    let message = expect_data(read_table(inf.path(), &[("Y", ColumnKind::Continuous)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'Y'"), "{message}");

    let neg_inf = TempFile::new("neg-inf.csv", "Y\n-inf\n");
    let message = expect_data(read_table(neg_inf.path(), &[("Y", ColumnKind::Continuous)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'Y'"), "{message}");
}

#[test]
fn jsonl_reads_selected_columns_and_ignores_extra_keys() {
    let file = TempFile::new(
        "jsonl-good.jsonl",
        "{\"X\":1,\"Y\":0.5,\"extra\":\"ignored\"}\n{\"X\":-2,\"Y\":3,\"extra\":null}\n",
    );
    let table = read_table(
        file.path(),
        &[("X", ColumnKind::Discrete), ("Y", ColumnKind::Continuous)],
    )
    .expect("read table");
    assert_eq!(table.len(), 2);
    assert_eq!(table.get("X"), Some(&Column::Discrete(vec![1, -2])));
    assert_eq!(table.get("Y"), Some(&Column::Continuous(vec![0.5, 3.0])));
}

#[test]
fn jsonl_rejects_float_like_discrete_values() {
    let decimal = TempFile::new("jsonl-float-discrete.jsonl", "{\"X\":1.0}\n");
    let message = expect_data(read_table(decimal.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");

    let exponent = TempFile::new("jsonl-exp-discrete.jsonl", "{\"X\":1e2}\n");
    let message = expect_data(read_table(exponent.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");

    let fraction = TempFile::new("jsonl-fraction-discrete.jsonl", "{\"X\":1.5}\n");
    let message = expect_data(read_table(fraction.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");
}

#[test]
fn jsonl_rejects_overflow_discrete_values() {
    let file = TempFile::new("jsonl-overflow-discrete.jsonl", "{\"X\":2147483648}\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");
}

#[test]
fn jsonl_rejects_non_numeric_and_non_finite_continuous_values() {
    assert_jsonl_rejects(
        "{\"Y\":\"NaN\"}\n",
        ColumnKind::Continuous,
        &["line 1", "'Y'"],
    );
    assert_jsonl_rejects("{\"Y\":1e999}\n", ColumnKind::Continuous, &["line 1"]);
    assert_jsonl_rejects("{\"Y\":true}\n", ColumnKind::Continuous, &["line 1", "'Y'"]);
}

#[test]
fn empty_and_whitespace_only_files_are_data_errors() {
    let empty = TempFile::new("empty.csv", "");
    let message = expect_data(read_table(empty.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&empty.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("empty"), "{message}");

    let spaces = TempFile::new("whitespace-only.csv", "  \n\t\r\n");
    let message = expect_data(read_table(spaces.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&spaces.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("empty"), "{message}");
}

#[test]
fn jsonl_rejects_blank_lines_with_line_context() {
    let file = TempFile::new("jsonl-blank.jsonl", "{\"X\":1}\n\n{\"X\":2}\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("blank"), "{message}");
}

#[test]
fn jsonl_rejects_large_leading_newline_run() {
    let content = format!("{}{{\"X\":1}}\n", "\n".repeat(65_536));
    let file = TempFile::new("large-leading-blank.jsonl", &content);
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("blank"), "{message}");
}

#[test]
fn jsonl_rejects_oversized_line() {
    let mut content = String::with_capacity(MAX_JSONL_LINE_BYTES + 8);
    content.push('{');
    content.push_str(&" ".repeat(MAX_JSONL_LINE_BYTES));
    content.push('}');
    let file = TempFile::new("oversized-line.jsonl", &content);
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("line length"), "{message}");
}

#[test]
fn error_display_escapes_terminal_control_characters() {
    let message = "bad\u{1b}[31m.csv: line 2: column 'A\rB': invalid discrete value '\u{1b}[31mZZ\0\u{2028}\u{2029}\u{85}'";
    let text = CausonError::Data(message.to_string()).to_string();
    assert!(text.starts_with("data error: "), "{text}");
    assert!(!text.chars().any(char::is_control), "{text}");
    assert!(!text.contains('\u{2028}'), "{text}");
    assert!(!text.contains('\u{2029}'), "{text}");
    assert!(!text.contains('\n'), "{text}");
    assert!(!text.contains('\r'), "{text}");
    assert!(text.contains("bad\\u{1b}[31m.csv"), "{text}");
    assert!(text.contains("'A\\rB'"), "{text}");
    assert!(text.contains("\\u{1b}[31mZZ"), "{text}");
    assert!(text.contains("\\0"), "{text}");
    assert!(text.contains("\\u{85}"), "{text}");
}

#[test]
fn csv_error_display_escapes_control_characters() {
    let file = TempFile::new("control-value.csv", "X\n\u{1b}[31mZZ\n");
    let error = read_table(file.path(), &[("X", ColumnKind::Discrete)]).expect_err("invalid value");
    let text = error.to_string();
    assert!(!text.chars().any(char::is_control), "{text}");
    assert!(text.contains("\\u{1b}[31mZZ"), "{text}");
}
#[test]
fn jsonl_rejects_malformed_json_with_path_line_and_column_context() {
    let file = TempFile::new("jsonl-malformed.jsonl", "{\"X\":1}\n{\"X\":\n");
    let message = expect_data(read_table(file.path(), &[("X", ColumnKind::Discrete)]));
    assert!(
        message.contains(&file.path().display().to_string()),
        "{message}"
    );
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("column"), "{message}");
}

#[test]
fn jsonl_rejects_non_object_lines() {
    let array = TempFile::new("jsonl-array.jsonl", "{\"X\":1}\n[1,2]\n");
    let message = expect_data(read_table(array.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("object"), "{message}");

    let scalar = TempFile::new("jsonl-scalar.jsonl", "{\"X\":1}\n42\n");
    let message = expect_data(read_table(scalar.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("object"), "{message}");
}

#[test]
fn jsonl_rejects_missing_and_null_selected_keys() {
    let missing = TempFile::new("jsonl-missing-key.jsonl", "{\"Y\":1.0}\n");
    let message = expect_data(read_table(missing.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");
    assert!(message.contains("missing"), "{message}");

    let null = TempFile::new("jsonl-null-key.jsonl", "{\"X\":1}\n{\"X\":null}\n");
    let message = expect_data(read_table(null.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 2"), "{message}");
    assert!(message.contains("'X'"), "{message}");
    assert!(message.contains("null"), "{message}");
}

#[test]
fn jsonl_rejects_wrong_types() {
    let string = TempFile::new("jsonl-string-discrete.jsonl", "{\"X\":\"1\"}\n");
    let message = expect_data(read_table(string.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");

    let boolean = TempFile::new("jsonl-bool-discrete.jsonl", "{\"X\":true}\n");
    let message = expect_data(read_table(boolean.path(), &[("X", ColumnKind::Discrete)]));
    assert!(message.contains("line 1"), "{message}");
    assert!(message.contains("'X'"), "{message}");
}

#[test]
fn missing_file_is_an_io_error() {
    let path = std::env::temp_dir().join(format!(
        "causon-input-{}-does-not-exist.csv",
        std::process::id()
    ));
    let result = read_table(&path, &[("X", ColumnKind::Discrete)]);
    assert!(matches!(result, Err(CausonError::Io(_))), "{result:?}");
}

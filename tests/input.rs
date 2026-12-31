mod common;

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

use std::io::Error as IoError;

use causon::CausonError;

#[test]
fn error_exit_codes_match_variants() {
    assert_eq!(CausonError::Io(IoError::other("disk")).exit_code(), 1);
    assert_eq!(CausonError::Data("bad row".to_string()).exit_code(), 1);
    assert_eq!(CausonError::Usage("bad flag".to_string()).exit_code(), 2);
}

#[test]
fn display_keeps_one_line_per_error() {
    let io_error = CausonError::from(IoError::other("disk full"));
    assert_eq!(io_error.exit_code(), 1);
    let text = io_error.to_string();
    assert!(!text.contains('\n'));
    assert!(text.contains("disk full"));

    let data_error = CausonError::Data("bad row".to_string());
    let text = data_error.to_string();
    assert!(!text.contains('\n'));
    assert!(text.contains("bad row"));

    let multiline = CausonError::Data("bad\nrow".to_string());
    assert_eq!(multiline.to_string(), "data error: bad row");

    let usage_error = CausonError::Usage("bad flag".to_string());
    let text = usage_error.to_string();
    assert!(!text.contains('\n'));
    assert!(text.contains("bad flag"));
}

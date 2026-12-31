use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Error as IoError, ErrorKind, Seek, SeekFrom};
use std::path::Path;

use crate::error::CausonError;

#[derive(Debug, Clone, PartialEq)]
pub enum Column {
    Discrete(Vec<i32>),
    Continuous(Vec<f64>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Discrete,
    Continuous,
}

pub type Table = BTreeMap<String, Column>;

enum InputFormat {
    Csv,
    Jsonl,
}

fn io_error(path: &Path, error: IoError) -> CausonError {
    CausonError::Io(IoError::new(
        error.kind(),
        format!("{}: {error}", path.display()),
    ))
}

fn sniff_format(path: &Path, reader: &mut BufReader<File>) -> Result<InputFormat, CausonError> {
    loop {
        let (consumed, found) = {
            let buffer = reader.fill_buf().map_err(|error| io_error(path, error))?;
            if buffer.is_empty() {
                return Err(CausonError::Data(format!(
                    "{}: input is empty",
                    path.display()
                )));
            }
            match buffer.iter().position(|byte| !byte.is_ascii_whitespace()) {
                Some(index) => (index, Some(buffer[index])),
                None => (buffer.len(), None),
            }
        };
        if let Some(byte) = found {
            let format = if byte == b'{' {
                InputFormat::Jsonl
            } else {
                InputFormat::Csv
            };
            return Ok(format);
        }
        reader.consume(consumed);
    }
}

fn empty_columns(columns: &[(&str, ColumnKind)]) -> Vec<Column> {
    columns
        .iter()
        .map(|&(_, kind)| match kind {
            ColumnKind::Discrete => Column::Discrete(Vec::new()),
            ColumnKind::Continuous => Column::Continuous(Vec::new()),
        })
        .collect()
}

fn build_table(columns: &[(&str, ColumnKind)], parsed: Vec<Column>) -> Table {
    columns
        .iter()
        .map(|&(name, _)| name.to_string())
        .zip(parsed)
        .collect()
}

fn csv_error(path: &Path, error: csv::Error) -> CausonError {
    let location = error
        .position()
        .map(|position| format!("line {}: ", position.line()))
        .unwrap_or_default();
    let message = format!("{}: {}{error}", path.display(), location);
    match error.into_kind() {
        csv::ErrorKind::Io(error) => io_error(path, error),
        _ => CausonError::Data(message),
    }
}

fn parse_discrete(path: &Path, line: u64, name: &str, trimmed: &str) -> Result<i32, CausonError> {
    trimmed.parse::<i32>().map_err(|_| {
        CausonError::Data(format!(
            "{}: line {}: column '{}': invalid discrete value '{}'",
            path.display(),
            line,
            name,
            trimmed
        ))
    })
}

fn parse_continuous(path: &Path, line: u64, name: &str, trimmed: &str) -> Result<f64, CausonError> {
    let value = trimmed.parse::<f64>().map_err(|_| {
        CausonError::Data(format!(
            "{}: line {}: column '{}': invalid continuous value '{}'",
            path.display(),
            line,
            name,
            trimmed
        ))
    })?;
    if !value.is_finite() {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': non-finite continuous value '{}'",
            path.display(),
            line,
            name,
            trimmed
        )));
    }
    Ok(value)
}

fn read_csv(
    path: &Path,
    reader: BufReader<File>,
    columns: &[(&str, ColumnKind)],
) -> Result<Table, CausonError> {
    let mut csv_reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .trim(csv::Trim::None)
        .from_reader(reader);
    let headers = csv_reader
        .byte_headers()
        .map_err(|error| csv_error(path, error))?
        .clone();
    let mut header_names = Vec::with_capacity(headers.len());
    let mut seen = BTreeSet::new();
    for (index, header) in headers.iter().enumerate() {
        let name = std::str::from_utf8(header).map_err(|_| {
            CausonError::Data(format!(
                "{}: column {}: header is not valid UTF-8",
                path.display(),
                index + 1
            ))
        })?;
        if name.is_empty() {
            return Err(CausonError::Data(format!(
                "{}: column {}: empty header name",
                path.display(),
                index + 1
            )));
        }
        if !seen.insert(name) {
            return Err(CausonError::Data(format!(
                "{}: column {}: duplicate header name '{}'",
                path.display(),
                index + 1,
                name
            )));
        }
        header_names.push(name.to_string());
    }
    let mut selected = Vec::with_capacity(columns.len());
    for (output_index, &(name, kind)) in columns.iter().enumerate() {
        let Some(header_index) = header_names.iter().position(|header| header == name) else {
            return Err(CausonError::Data(format!(
                "{}: missing selected column '{}'",
                path.display(),
                name
            )));
        };
        selected.push((header_index, name, kind, output_index));
    }
    let mut parsed_columns = empty_columns(columns);
    for record in csv_reader.byte_records() {
        let record = record.map_err(|error| csv_error(path, error))?;
        let line = record
            .position()
            .map(|position| position.line())
            .unwrap_or(0);
        for (header_index, name, kind, output_index) in selected.iter().copied() {
            let Some(raw) = record.get(header_index) else {
                return Err(CausonError::Data(format!(
                    "{}: line {}: column '{}': missing value",
                    path.display(),
                    line,
                    name
                )));
            };
            let value = std::str::from_utf8(raw).map_err(|_| {
                CausonError::Data(format!(
                    "{}: line {}: column '{}': value is not valid UTF-8",
                    path.display(),
                    line,
                    name
                ))
            })?;
            let trimmed = value.trim_ascii();
            if trimmed.is_empty() {
                return Err(CausonError::Data(format!(
                    "{}: line {}: column '{}': missing value",
                    path.display(),
                    line,
                    name
                )));
            }
            match kind {
                ColumnKind::Discrete => {
                    let parsed = parse_discrete(path, line, name, trimmed)?;
                    if let Column::Discrete(values) = &mut parsed_columns[output_index] {
                        values.push(parsed);
                    }
                }
                ColumnKind::Continuous => {
                    let parsed = parse_continuous(path, line, name, trimmed)?;
                    if let Column::Continuous(values) = &mut parsed_columns[output_index] {
                        values.push(parsed);
                    }
                }
            }
        }
    }
    Ok(build_table(columns, parsed_columns))
}

fn json_discrete(
    path: &Path,
    line: usize,
    name: &str,
    value: &serde_json::Value,
) -> Result<i32, CausonError> {
    let Some(number) = value.as_number() else {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': expected integer",
            path.display(),
            line,
            name
        )));
    };
    let integer = number
        .as_i64()
        .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()));
    let Some(integer) = integer else {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': expected integer",
            path.display(),
            line,
            name
        )));
    };
    i32::try_from(integer).map_err(|_| {
        CausonError::Data(format!(
            "{}: line {}: column '{}': integer out of range for i32",
            path.display(),
            line,
            name
        ))
    })
}

fn json_continuous(
    path: &Path,
    line: usize,
    name: &str,
    value: &serde_json::Value,
) -> Result<f64, CausonError> {
    let Some(number) = value.as_number() else {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': expected finite number",
            path.display(),
            line,
            name
        )));
    };
    let Some(number) = number.as_f64() else {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': expected finite number",
            path.display(),
            line,
            name
        )));
    };
    if !number.is_finite() {
        return Err(CausonError::Data(format!(
            "{}: line {}: column '{}': non-finite number",
            path.display(),
            line,
            name
        )));
    }
    Ok(number)
}

fn read_jsonl(
    path: &Path,
    mut reader: BufReader<File>,
    columns: &[(&str, ColumnKind)],
) -> Result<Table, CausonError> {
    let mut parsed_columns = empty_columns(columns);
    let mut line_number = 0usize;
    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader.read_line(&mut line).map_err(|error| {
            let current_line = line_number + 1;
            if error.kind() == ErrorKind::InvalidData {
                CausonError::Data(format!(
                    "{}: line {}: input is not valid UTF-8",
                    path.display(),
                    current_line
                ))
            } else {
                io_error(path, error)
            }
        })?;
        if bytes == 0 {
            break;
        }
        line_number += 1;
        if line.trim().is_empty() {
            return Err(CausonError::Data(format!(
                "{}: line {}: blank line",
                path.display(),
                line_number
            )));
        }
        let value: serde_json::Value = serde_json::from_str(&line).map_err(|error| {
            CausonError::Data(format!(
                "{}: line {}: column {}: malformed JSON: {error}",
                path.display(),
                line_number,
                error.column()
            ))
        })?;
        let serde_json::Value::Object(object) = value else {
            return Err(CausonError::Data(format!(
                "{}: line {}: expected JSON object",
                path.display(),
                line_number
            )));
        };
        for (output_index, &(name, kind)) in columns.iter().enumerate() {
            let Some(value) = object.get(name) else {
                return Err(CausonError::Data(format!(
                    "{}: line {}: column '{}': missing key",
                    path.display(),
                    line_number,
                    name
                )));
            };
            if value.is_null() {
                return Err(CausonError::Data(format!(
                    "{}: line {}: column '{}': null value",
                    path.display(),
                    line_number,
                    name
                )));
            }
            match kind {
                ColumnKind::Discrete => {
                    let parsed = json_discrete(path, line_number, name, value)?;
                    if let Column::Discrete(values) = &mut parsed_columns[output_index] {
                        values.push(parsed);
                    }
                }
                ColumnKind::Continuous => {
                    let parsed = json_continuous(path, line_number, name, value)?;
                    if let Column::Continuous(values) = &mut parsed_columns[output_index] {
                        values.push(parsed);
                    }
                }
            }
        }
    }
    Ok(build_table(columns, parsed_columns))
}

pub fn read_table(path: &Path, columns: &[(&str, ColumnKind)]) -> Result<Table, CausonError> {
    let file = File::open(path).map_err(|error| io_error(path, error))?;
    let mut reader = BufReader::new(file);
    let format = sniff_format(path, &mut reader)?;
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|error| io_error(path, error))?;
    match format {
        InputFormat::Csv => read_csv(path, reader, columns),
        InputFormat::Jsonl => read_jsonl(path, reader, columns),
    }
}

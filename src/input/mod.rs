use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Error as IoError, ErrorKind, Read};
use std::path::Path;

use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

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

pub const MAX_LEADING_PREFIX_BYTES: usize = 64 * 1024;

pub const MAX_JSONL_LINE_BYTES: usize = 16 * 1024 * 1024;

const INPUT_BUFFER_LEN: usize = 8 * 1024;

const PREFIX_CHUNK_LEN: usize = 4;

#[derive(Clone, Copy)]
struct PrefixRun {
    chunk: [u8; 4],
    len: u8,
    count: usize,
}

#[derive(Default)]
struct PrefixBuilder {
    runs: Vec<PrefixRun>,
    pending: [u8; 4],
    pending_len: u8,
}

impl PrefixBuilder {
    fn push(&mut self, byte: u8) {
        self.pending[usize::from(self.pending_len)] = byte;
        self.pending_len += 1;
        if usize::from(self.pending_len) == PREFIX_CHUNK_LEN {
            self.flush();
        }
    }

    fn push_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.push(byte);
        }
    }

    fn flush(&mut self) {
        if self.pending_len == 0 {
            return;
        }
        let len = usize::from(self.pending_len);
        let mut chunk = [0u8; PREFIX_CHUNK_LEN];
        chunk[..len].copy_from_slice(&self.pending[..len]);
        if let Some(last) = self.runs.last_mut()
            && last.len == self.pending_len
            && last.chunk == chunk
        {
            last.count += 1;
        } else {
            self.runs.push(PrefixRun {
                chunk,
                len: self.pending_len,
                count: 1,
            });
        }
        self.pending_len = 0;
    }

    fn finish(mut self) -> Vec<PrefixRun> {
        self.flush();
        self.runs
    }
}

struct ReplayReader<R> {
    runs: Vec<PrefixRun>,
    run_index: usize,
    remaining: usize,
    byte_index: usize,
    inner: R,
}

impl<R: Read> ReplayReader<R> {
    fn new(runs: Vec<PrefixRun>, inner: R) -> Self {
        let remaining = runs.first().map_or(0, |run| run.count);
        Self {
            runs,
            run_index: 0,
            remaining,
            byte_index: 0,
            inner,
        }
    }
}

impl<R: Read> Read for ReplayReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut written = 0usize;
        while written < buf.len() && self.run_index < self.runs.len() {
            let run = self.runs[self.run_index];
            let chunk_len = usize::from(run.len);
            let take = (chunk_len - self.byte_index).min(buf.len() - written);
            buf[written..written + take]
                .copy_from_slice(&run.chunk[self.byte_index..self.byte_index + take]);
            written += take;
            self.byte_index += take;
            if self.byte_index == chunk_len {
                self.byte_index = 0;
                self.remaining -= 1;
                if self.remaining == 0 {
                    self.run_index += 1;
                    if self.run_index < self.runs.len() {
                        self.remaining = self.runs[self.run_index].count;
                    }
                }
            }
        }
        if written == 0 {
            self.inner.read(buf)
        } else {
            Ok(written)
        }
    }
}

fn sniff_format<R: BufRead>(
    path: &Path,
    reader: &mut R,
) -> Result<(InputFormat, Vec<PrefixRun>), CausonError> {
    const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
    let mut prefix = PrefixBuilder::default();
    let mut bom_matched = 0usize;
    let mut bom_checked = false;
    let mut leading_whitespace = 0usize;
    loop {
        let (consumed, found) = {
            let buffer = reader.fill_buf().map_err(|error| io_error(path, error))?;
            if buffer.is_empty() {
                if bom_matched > 0 {
                    prefix.push_bytes(&UTF8_BOM[..bom_matched]);
                    return Ok((InputFormat::Csv, prefix.finish()));
                }
                return Err(CausonError::Data(format!(
                    "{}: input is empty",
                    path.display()
                )));
            }
            let mut index = 0usize;
            let mut found = None;
            while index < buffer.len() {
                let byte = buffer[index];
                if !bom_checked {
                    if byte == UTF8_BOM[bom_matched] {
                        bom_matched += 1;
                        index += 1;
                        if bom_matched == UTF8_BOM.len() {
                            bom_checked = true;
                            bom_matched = 0;
                        }
                        continue;
                    }
                    if bom_matched > 0 {
                        prefix.push_bytes(&UTF8_BOM[..bom_matched]);
                        bom_matched = 0;
                        found = Some(UTF8_BOM[0]);
                        break;
                    }
                    bom_checked = true;
                    continue;
                }
                if byte.is_ascii_whitespace() {
                    if leading_whitespace >= MAX_LEADING_PREFIX_BYTES {
                        return Err(CausonError::Data(format!(
                            "{}: excessive leading whitespace",
                            path.display()
                        )));
                    }
                    leading_whitespace += 1;
                }
                prefix.push(byte);
                index += 1;
                if !byte.is_ascii_whitespace() {
                    found = Some(byte);
                    break;
                }
            }
            (index, found)
        };
        reader.consume(consumed);
        if let Some(byte) = found {
            let format = if byte == b'{' {
                InputFormat::Jsonl
            } else {
                InputFormat::Csv
            };
            return Ok((format, prefix.finish()));
        }
    }
}

#[derive(Clone, Copy)]
enum QuoteState {
    Outside,
    InQuoted,
    AfterQuote,
}

struct BlankLineGuard<'a, R> {
    inner: R,
    path: &'a Path,
    line: u64,
    line_has_content: bool,
    field_start: bool,
    state: QuoteState,
    pending_cr: bool,
    eof: bool,
    buffer: Vec<u8>,
    buffer_pos: usize,
    buffer_len: usize,
}

impl<'a, R: Read> BlankLineGuard<'a, R> {
    fn new(path: &'a Path, inner: R) -> Self {
        Self {
            inner,
            path,
            line: 1,
            line_has_content: false,
            field_start: true,
            state: QuoteState::Outside,
            pending_cr: false,
            eof: false,
            buffer: vec![0; INPUT_BUFFER_LEN],
            buffer_pos: 0,
            buffer_len: 0,
        }
    }

    fn process(&mut self, byte: u8) -> Result<Option<u8>, IoError> {
        if self.pending_cr {
            self.pending_cr = false;
            if byte == b'\n' {
                return Ok(None);
            }
        }
        match self.state {
            QuoteState::InQuoted => {
                match byte {
                    b'"' => {
                        self.line_has_content = true;
                        self.state = QuoteState::AfterQuote;
                    }
                    b'\n' => {
                        self.line += 1;
                        self.line_has_content = false;
                    }
                    _ => self.line_has_content = true,
                }
                return Ok(Some(byte));
            }
            QuoteState::AfterQuote => {
                if byte == b'"' {
                    self.line_has_content = true;
                    self.state = QuoteState::InQuoted;
                    return Ok(Some(byte));
                }
                self.state = QuoteState::Outside;
                self.field_start = false;
            }
            QuoteState::Outside => {}
        }
        self.process_outside(byte).map(Some)
    }

    fn process_outside(&mut self, byte: u8) -> Result<u8, IoError> {
        let normalized = if byte == b'\r' {
            self.pending_cr = true;
            b'\n'
        } else {
            byte
        };
        match normalized {
            b'\n' => {
                if !self.line_has_content {
                    return Err(IoError::new(
                        ErrorKind::InvalidData,
                        format!("{}: line {}: blank line", self.path.display(), self.line),
                    ));
                }
                self.line += 1;
                self.line_has_content = false;
                self.field_start = true;
            }
            b'"' => {
                self.line_has_content = true;
                if self.field_start {
                    self.state = QuoteState::InQuoted;
                }
                self.field_start = false;
            }
            b',' => {
                self.line_has_content = true;
                self.field_start = true;
            }
            _ => {
                self.line_has_content = true;
                self.field_start = false;
            }
        }
        Ok(normalized)
    }

    fn fill_buffer(&mut self) -> std::io::Result<usize> {
        if self.eof {
            return Ok(0);
        }
        let count = self.inner.read(&mut self.buffer)?;
        if count == 0 {
            self.eof = true;
            return Ok(0);
        }
        self.buffer_pos = 0;
        self.buffer_len = count;
        Ok(count)
    }
}

impl<R: Read> Read for BlankLineGuard<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut written = 0;
        while written < buf.len() {
            if self.buffer_pos == self.buffer_len && self.fill_buffer()? == 0 {
                break;
            }
            let byte = self.buffer[self.buffer_pos];
            self.buffer_pos += 1;
            if let Some(normalized) = self.process(byte)? {
                buf[written] = normalized;
                written += 1;
            }
        }
        Ok(written)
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
        csv::ErrorKind::Io(error) if error.kind() == ErrorKind::InvalidData => {
            CausonError::Data(error.to_string())
        }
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
    reader: impl Read,
    columns: &[(&str, ColumnKind)],
) -> Result<Table, CausonError> {
    let mut csv_reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .trim(csv::Trim::None)
        .from_reader(BlankLineGuard::new(path, reader));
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

enum ParsedLine {
    Object(serde_json::Map<String, serde_json::Value>),
    NotObject,
}

struct LineSeed<'a> {
    duplicate: &'a mut Option<String>,
}

impl<'de> DeserializeSeed<'de> for LineSeed<'_> {
    type Value = ParsedLine;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(LineVisitor {
            duplicate: self.duplicate,
        })
    }
}

struct LineVisitor<'a> {
    duplicate: &'a mut Option<String>,
}

impl<'de> Visitor<'de> for LineVisitor<'_> {
    type Value = ParsedLine;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if entries.contains_key(&key) {
                *self.duplicate = Some(key);
                return Err(de::Error::custom("duplicate key"));
            }
            let value = map.next_value::<serde_json::Value>()?;
            entries.insert(key, value);
        }
        Ok(ParsedLine::Object(entries))
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(ParsedLine::NotObject)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(ParsedLine::NotObject)
    }
}

enum BoundedLine {
    Eof,
    Line,
    TooLong,
}

fn read_bounded_line(
    reader: &mut impl BufRead,
    line: &mut Vec<u8>,
    limit: usize,
) -> std::io::Result<BoundedLine> {
    line.clear();
    loop {
        let (take, ended) = {
            let buffer = reader.fill_buf()?;
            if buffer.is_empty() {
                return if line.is_empty() {
                    Ok(BoundedLine::Eof)
                } else {
                    Ok(BoundedLine::Line)
                };
            }
            let newline = buffer.iter().position(|&byte| byte == b'\n');
            let take = newline.map_or(buffer.len(), |index| index + 1);
            let content_len = take - usize::from(newline.is_some());
            if line.len().saturating_add(content_len) > limit {
                return Ok(BoundedLine::TooLong);
            }
            line.extend_from_slice(&buffer[..take]);
            (take, newline.is_some())
        };
        reader.consume(take);
        if ended {
            return Ok(BoundedLine::Line);
        }
    }
}

fn read_jsonl(
    path: &Path,
    mut reader: impl BufRead,
    columns: &[(&str, ColumnKind)],
) -> Result<Table, CausonError> {
    let mut parsed_columns = empty_columns(columns);
    let mut line_number = 0usize;
    let mut line = Vec::new();
    loop {
        let status = read_bounded_line(&mut reader, &mut line, MAX_JSONL_LINE_BYTES)
            .map_err(|error| io_error(path, error))?;
        match status {
            BoundedLine::Eof => break,
            BoundedLine::TooLong => {
                return Err(CausonError::Data(format!(
                    "{}: line {}: line length exceeds {} bytes",
                    path.display(),
                    line_number + 1,
                    MAX_JSONL_LINE_BYTES
                )));
            }
            BoundedLine::Line => {}
        }
        line_number += 1;
        let line = std::str::from_utf8(&line).map_err(|_| {
            CausonError::Data(format!(
                "{}: line {}: input is not valid UTF-8",
                path.display(),
                line_number
            ))
        })?;
        if line.trim().is_empty() {
            return Err(CausonError::Data(format!(
                "{}: line {}: blank line",
                path.display(),
                line_number
            )));
        }
        let mut deserializer = serde_json::Deserializer::from_str(line);
        let mut duplicate = None;
        let parsed = LineSeed {
            duplicate: &mut duplicate,
        }
        .deserialize(&mut deserializer)
        .and_then(|parsed| deserializer.end().map(|()| parsed));
        let object = match parsed {
            Ok(ParsedLine::Object(object)) => object,
            Ok(ParsedLine::NotObject) => {
                return Err(CausonError::Data(format!(
                    "{}: line {}: expected JSON object",
                    path.display(),
                    line_number
                )));
            }
            Err(error) => {
                if let Some(key) = duplicate {
                    return Err(CausonError::Data(format!(
                        "{}: line {}: duplicate key '{}'",
                        path.display(),
                        line_number,
                        key
                    )));
                }
                return Err(CausonError::Data(format!(
                    "{}: line {}: column {}: malformed JSON: {error}",
                    path.display(),
                    line_number,
                    error.column()
                )));
            }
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
    let (format, prefix) = sniff_format(path, &mut reader)?;
    let reader = ReplayReader::new(prefix, reader);
    match format {
        InputFormat::Csv => read_csv(path, reader, columns),
        InputFormat::Jsonl => read_jsonl(path, BufReader::new(reader), columns),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;

    #[test]
    fn sniff_rejects_oversized_whitespace_prefix_with_bounded_reads() {
        struct CountingWhitespace {
            served: usize,
        }

        impl Read for CountingWhitespace {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let pattern = [b' ', b'\t', 0x0c];
                let take = buf.len();
                for (offset, slot) in buf[..take].iter_mut().enumerate() {
                    *slot = pattern[(self.served + offset) % pattern.len()];
                }
                self.served += take;
                Ok(take)
            }
        }

        let mut reader = BufReader::with_capacity(64, CountingWhitespace { served: 0 });
        let error = match sniff_format(Path::new("prefix.csv"), &mut reader) {
            Err(error) => error,
            Ok(_) => panic!("expected data error"),
        };
        match error {
            CausonError::Data(message) => {
                assert!(message.contains("leading whitespace"), "{message}");
            }
            other => panic!("expected data error, got {other:?}"),
        }
        assert!(reader.get_ref().served <= MAX_LEADING_PREFIX_BYTES + 64);
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CsvCellKind {
    Empty,
    Integer,
    Float,
    Boolean,
    DateLike,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvCell {
    pub value: String,
    pub kind: CsvCellKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvPreview {
    pub delimiter: char,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<CsvCell>>,
    pub truncated_rows: bool,
    pub truncated_columns: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvPreviewOptions {
    pub max_rows: usize,
    pub max_columns: usize,
}

impl Default for CsvPreviewOptions {
    fn default() -> Self {
        Self {
            max_rows: 250,
            max_columns: 80,
        }
    }
}

pub fn preview_csv(input: &str, options: CsvPreviewOptions) -> CsvPreview {
    let delimiter = detect_delimiter(input);
    let records = parse_records(input, delimiter);
    let mut truncated_rows = false;
    let mut truncated_columns = false;

    let headers = records.first().cloned().unwrap_or_default();
    let headers = if headers.len() > options.max_columns {
        truncated_columns = true;
        headers.into_iter().take(options.max_columns).collect()
    } else {
        headers
    };

    let mut rows = Vec::new();
    for record in records.into_iter().skip(1) {
        if rows.len() >= options.max_rows {
            truncated_rows = true;
            break;
        }

        let mut cells = Vec::new();
        for value in record.into_iter().take(options.max_columns) {
            cells.push(CsvCell {
                kind: infer_kind(&value),
                value,
            });
        }
        rows.push(cells);
    }

    CsvPreview {
        delimiter,
        headers,
        rows,
        truncated_rows,
        truncated_columns,
    }
}

fn detect_delimiter(input: &str) -> char {
    let candidates = [',', '\t', ';', '|'];
    candidates
        .into_iter()
        .max_by_key(|candidate| {
            input
                .lines()
                .take(12)
                .map(|line| line.matches(*candidate).count())
                .sum::<usize>()
        })
        .unwrap_or(',')
}

fn parse_records(input: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut quoted = false;

    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delimiter && !quoted => {
                record.push(std::mem::take(&mut field));
            }
            '\n' if !quoted => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            '\r' if !quoted => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            c => field.push(c),
        }
    }

    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }

    records
}

fn infer_kind(value: &str) -> CsvCellKind {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        CsvCellKind::Empty
    } else if matches!(trimmed, "true" | "false" | "TRUE" | "FALSE" | "yes" | "no") {
        CsvCellKind::Boolean
    } else if trimmed.parse::<i64>().is_ok() {
        CsvCellKind::Integer
    } else if trimmed.parse::<f64>().is_ok() {
        CsvCellKind::Float
    } else if looks_date_like(trimmed) {
        CsvCellKind::DateLike
    } else {
        CsvCellKind::Text
    }
}

fn looks_date_like(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_csv_preview() {
        let preview = preview_csv(
            "name,age,note\nAda,14,\"hello, world\"\nLinus,33,true\n",
            CsvPreviewOptions::default(),
        );

        assert_eq!(preview.delimiter, ',');
        assert_eq!(preview.headers, ["name", "age", "note"]);
        assert_eq!(preview.rows[0][1].kind, CsvCellKind::Integer);
        assert_eq!(preview.rows[0][2].value, "hello, world");
        assert_eq!(preview.rows[1][2].kind, CsvCellKind::Boolean);
    }

    #[test]
    fn detects_semicolon_delimiter() {
        let preview = preview_csv("a;b;c\n1;2;3\n", CsvPreviewOptions::default());
        assert_eq!(preview.delimiter, ';');
    }
}

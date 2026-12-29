//! A small reader for the comma separated files a session leaves: a header
//! row, then rows whose fields are read by column name or by index.

/// Why a file is not comma separated text.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CsvError {
    #[error("line {line}: a quoted field never closes")]
    UnclosedQuote { line: usize },
    #[error("line {line}: text follows a closing quote")]
    TextAfterQuote { line: usize },
}

/// A whole file, its header and its rows.
#[derive(Debug)]
pub struct Csv {
    header: Vec<String>,
    records: Vec<Record>,
}

/// One row as read, its fields one after the other in `text`, each ending
/// at its offset in `ends`.
#[derive(Debug)]
struct Record {
    line: usize,
    text: String,
    ends: Vec<usize>,
}

/// Where the reader is within a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    FieldStart,
    Plain,
    Quoted,
    /// A quote inside a quoted field, which closes it unless a second quote follows.
    QuoteInQuoted,
}

impl Csv {
    /// Reads comma separated text. A field in double quotes may hold commas,
    /// and `""` inside it stands for one quote. Lines may end in `\r\n`,
    /// blank lines are skipped, and a byte order mark at the start is dropped.
    /// The first line that is not blank is the header.
    pub fn parse(text: &str) -> Result<Self, CsvError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut records = Vec::new();
        for (line, number) in text.split('\n').zip(1..) {
            let line = line.strip_suffix('\r').unwrap_or(line);
            if !line.is_empty() {
                records.push(record(line, number)?);
            }
        }
        let mut records = records.into_iter();
        let header = records.next().map_or_else(Vec::new, |first| {
            (0..first.ends.len())
                .filter_map(|index| first.field(index))
                .map(str::to_owned)
                .collect()
        });
        Ok(Self {
            header,
            records: records.collect(),
        })
    }

    /// The column names, in order.
    pub fn header(&self) -> &[String] {
        &self.header
    }

    /// The index of the first column with this name.
    pub fn column(&self, name: &str) -> Option<usize> {
        self.header.iter().position(|column| column == name)
    }

    /// The rows after the header, in order.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.records.iter().map(|record| Row { csv: self, record })
    }
}

/// One row of a file.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    csv: &'a Csv,
    record: &'a Record,
}

impl<'a> Row<'a> {
    /// The field under the named column, where the row reaches it.
    pub fn get(&self, name: &str) -> Option<&'a str> {
        self.at(self.csv.column(name)?)
    }

    /// The field at this index, where the row reaches it.
    pub fn at(&self, index: usize) -> Option<&'a str> {
        self.record.field(index)
    }

    /// The row's line in the file, counted from 1.
    pub fn line(&self) -> usize {
        self.record.line
    }
}

impl Record {
    fn field(&self, index: usize) -> Option<&str> {
        let end = *self.ends.get(index)?;
        let start = match index.checked_sub(1) {
            Some(before) => *self.ends.get(before)?,
            None => 0,
        };
        self.text.get(start..end)
    }
}

/// Splits one line into its fields.
fn record(line: &str, number: usize) -> Result<Record, CsvError> {
    let mut text = String::with_capacity(line.len());
    let mut ends = Vec::new();
    let mut state = State::FieldStart;
    for character in line.chars() {
        state = match (state, character) {
            (State::FieldStart | State::Plain | State::QuoteInQuoted, ',') => {
                ends.push(text.len());
                State::FieldStart
            }
            (State::FieldStart, '"') => State::Quoted,
            (State::FieldStart | State::Plain, _) => {
                text.push(character);
                State::Plain
            }
            (State::Quoted, '"') => State::QuoteInQuoted,
            (State::Quoted, _) => {
                text.push(character);
                State::Quoted
            }
            (State::QuoteInQuoted, '"') => {
                text.push('"');
                State::Quoted
            }
            (State::QuoteInQuoted, _) => return Err(CsvError::TextAfterQuote { line: number }),
        };
    }
    match state {
        State::Quoted => Err(CsvError::UnclosedQuote { line: number }),
        State::FieldStart | State::Plain | State::QuoteInQuoted => {
            ends.push(text.len());
            Ok(Record {
                line: number,
                text,
                ends,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(row: &Row<'_>, count: usize) -> Vec<String> {
        (0..count)
            .map(|index| row.at(index).unwrap().to_owned())
            .collect()
    }

    #[test]
    fn rows_are_read_by_column_name_and_by_index() {
        let csv =
            Csv::parse("counter,time,used\n100,21:41:04.587,80\n200,21:41:04.838,640\n").unwrap();
        assert_eq!(csv.header(), ["counter", "time", "used"]);
        assert_eq!(csv.column("time"), Some(1));
        assert_eq!(csv.column("used"), Some(2));
        let rows: Vec<Row<'_>> = csv.rows().collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get("counter"), Some("100"));
        assert_eq!(rows[0].get("used"), Some("80"));
        assert_eq!(rows[1].get("time"), Some("21:41:04.838"));
        assert_eq!(rows[1].at(0), Some("200"));
        assert_eq!(rows[1].at(2), Some("640"));
    }

    #[test]
    fn a_quoted_field_keeps_its_commas() {
        let csv = Csv::parse("a,b,c\n1,\"x, y\",3\n").unwrap();
        let row = csv.rows().next().unwrap();
        assert_eq!(fields(&row, 3), ["1", "x, y", "3"]);
    }

    #[test]
    fn a_doubled_quote_inside_quotes_is_one_quote() {
        let csv = Csv::parse("a,b\n\"say \"\"hi\"\"\",\"\"\"\"\n").unwrap();
        let row = csv.rows().next().unwrap();
        assert_eq!(fields(&row, 2), ["say \"hi\"", "\""]);
    }

    #[test]
    fn empty_fields_stay_empty() {
        let csv = Csv::parse("a,b,c,d\n1,,\"\",\n,,,\n").unwrap();
        let rows: Vec<Row<'_>> = csv.rows().collect();
        assert_eq!(fields(&rows[0], 4), ["1", "", "", ""]);
        assert_eq!(fields(&rows[1], 4), ["", "", "", ""]);
        assert_eq!(rows[0].at(4), None);
    }

    #[test]
    fn crlf_line_ends_leave_no_carriage_return_behind() {
        let csv = Csv::parse("a,b\r\n1,2\r\n\"3\",\"4\"\r\n").unwrap();
        assert_eq!(csv.header(), ["a", "b"]);
        let rows: Vec<Row<'_>> = csv.rows().collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get("b"), Some("2"));
        assert_eq!(rows[1].get("b"), Some("4"));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_first_column_name() {
        let csv = Csv::parse("\u{feff}Application,ProcessID\nGame.exe,7\n").unwrap();
        assert_eq!(csv.column("Application"), Some(0));
        assert_eq!(
            csv.rows().next().unwrap().get("Application"),
            Some("Game.exe")
        );
    }

    #[test]
    fn blank_lines_are_skipped_and_rows_know_their_line() {
        let csv = Csv::parse("\na,b\n1,2\n\n\r\n3,4").unwrap();
        assert_eq!(csv.header(), ["a", "b"]);
        let rows: Vec<Row<'_>> = csv.rows().collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].line(), 3);
        assert_eq!(rows[1].line(), 6);
        assert_eq!(rows[1].get("a"), Some("3"));
    }

    #[test]
    fn a_short_row_has_nothing_in_its_missing_columns() {
        let csv = Csv::parse("a,b,c\n1\n").unwrap();
        let row = csv.rows().next().unwrap();
        assert_eq!(row.get("a"), Some("1"));
        assert_eq!(row.get("b"), None);
        assert_eq!(row.get("c"), None);
        assert_eq!(row.get("d"), None);
        assert_eq!(csv.column("d"), None);
    }

    #[test]
    fn a_quote_inside_a_plain_field_is_kept() {
        let csv = Csv::parse("a,b\nab\"c,d\n").unwrap();
        let row = csv.rows().next().unwrap();
        assert_eq!(fields(&row, 2), ["ab\"c", "d"]);
    }

    #[test]
    fn a_quote_that_never_closes_is_an_error_on_its_line() {
        assert_eq!(
            Csv::parse("a,b\n1,2\n3,\"4\n").err(),
            Some(CsvError::UnclosedQuote { line: 3 })
        );
    }

    #[test]
    fn text_after_a_closing_quote_is_an_error_on_its_line() {
        assert_eq!(
            Csv::parse("a,b\n\"1\"x,2\n").err(),
            Some(CsvError::TextAfterQuote { line: 2 })
        );
        assert_eq!(
            Csv::parse("\"a\" ,b\n").err(),
            Some(CsvError::TextAfterQuote { line: 1 })
        );
    }

    #[test]
    fn empty_text_has_no_header_and_no_rows() {
        let csv = Csv::parse("\r\n").unwrap();
        assert_eq!(csv.header(), [] as [String; 0]);
        assert_eq!(csv.rows().count(), 0);
    }
}

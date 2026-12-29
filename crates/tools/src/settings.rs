//! The game's settings files, protobuf messages read and written with the
//! schema the exe carries, as the old `acevo_settings.py` did.
//!
//! `show` prints a file the way protobuf's text format does, and `set`
//! changes one field by its dotted path and keeps every other field's bytes
//! as they were. The game's schema is proto3 with no optional fields and no
//! oneofs, so a number, text or enum field at its default is never written
//! and never shown, as protobuf's own tools do. Every write and restore
//! copies the file to a dated backup first.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::schema::{Field, FieldType, Message, Schema, SchemaError};
use crate::wire::{self, MAX_DEPTH, RawField, Value, WireError, WireType};

/// Why a settings file could not be shown or changed.
#[derive(Debug, Error)]
pub enum SettingsError {
    #[error(transparent)]
    Schema(#[from] SchemaError),
    #[error("the settings do not read as protobuf, {0}")]
    Wire(#[from] WireError),
    #[error("{path} names no field, {part} is not a field of {message}")]
    UnknownField {
        path: String,
        part: String,
        message: String,
    },
    #[error("{path} names a message, set one of its fields")]
    WholeMessage { path: String },
    #[error("{path} goes through {part}, which is not a message")]
    NotAMessage { path: String, part: String },
    #[error("{part} in {path} is a list, which set does not change")]
    List { path: String, part: String },
    #[error("{value:?} is not a {kind} for {path}")]
    Value {
        path: String,
        value: String,
        kind: String,
    },
    #[error("the settings nest messages deeper than {MAX_DEPTH}")]
    TooDeep,
    #[error("could not write the output, {0}")]
    Output(#[from] io::Error),
}

/// Prints the settings in `data`, a `message` of the schema, as protobuf's
/// text format does, a blank line after it as the old tool printed.
pub fn show(
    schema: &Schema,
    message: &str,
    data: &[u8],
    out: &mut dyn Write,
) -> Result<(), SettingsError> {
    let message = schema.message(message)?;
    // The whole text is made before any of it goes out, so a file that
    // fails part way prints nothing, as the old tool printed nothing.
    let mut text = Vec::new();
    render(schema, message, data, 0, &mut text)?;
    out.write_all(&text)?;
    writeln!(out)?;
    Ok(())
}

/// Writes the fields of `data`, a `message`, nested `depth` deep, in field
/// number order as protobuf's text format lists them.
fn render(
    schema: &Schema,
    message: &Message,
    data: &[u8],
    depth: usize,
    text: &mut Vec<u8>,
) -> Result<(), SettingsError> {
    if depth > MAX_DEPTH {
        return Err(SettingsError::TooDeep);
    }
    let raw = wire::fields(data)?;
    let mut fields: Vec<&Field> = message.fields.iter().collect();
    fields.sort_by_key(|field| field.number);
    let pad = "  ".repeat(depth);
    for field in fields {
        let found = raw.iter().filter(|raw| raw.number == field.number);
        if is_message(field.kind) {
            let inner = schema.message_type(&field.type_name)?;
            for payload in message_payloads(field, found) {
                writeln!(text, "{pad}{} {{", field.name)?;
                render(schema, inner, &payload, depth + 1, text)?;
                writeln!(text, "{pad}}}")?;
            }
        } else {
            for value in scalar_values(field, found)? {
                let shown = value_text(schema, field, value)?;
                writeln!(text, "{pad}{}: {shown}", field.name)?;
            }
        }
    }
    Ok(())
}

fn is_message(kind: FieldType) -> bool {
    matches!(kind, FieldType::Message | FieldType::Group)
}

/// The messages a message field holds, one per occurrence for a list, and
/// every occurrence merged into one otherwise, as protobuf merges them.
fn message_payloads<'a>(
    field: &Field,
    found: impl Iterator<Item = &'a RawField<'a>>,
) -> Vec<Vec<u8>> {
    let payloads: Vec<&[u8]> = found
        .filter_map(|raw| match raw.value {
            Value::Len(bytes) => Some(bytes),
            Value::Varint(_) | Value::I64(_) | Value::I32(_) => None,
        })
        .collect();
    if field.repeated {
        payloads.into_iter().map(<[u8]>::to_vec).collect()
    } else if payloads.is_empty() {
        Vec::new()
    } else {
        vec![payloads.concat()]
    }
}

/// The values a number, text or enum field holds. A list's packed runs are
/// unpacked, a single field's last value wins and is left out at its
/// default, and a value of another wire type is skipped as protobuf skips
/// it.
fn scalar_values<'a>(
    field: &Field,
    found: impl Iterator<Item = &'a RawField<'a>>,
) -> Result<Vec<Value<'a>>, WireError> {
    let expected = wire_type(field.kind);
    let mut values = Vec::new();
    for raw in found {
        if Some(raw.value.wire_type()) == expected {
            values.push(raw.value);
        } else if let (true, Value::Len(bytes), Some(scalar)) =
            (field.repeated, raw.value, field.kind.scalar_wire())
        {
            for number in wire::packed(bytes, scalar)? {
                values.push(number_value(scalar, number));
            }
        }
    }
    if field.repeated {
        return Ok(values);
    }
    Ok(values
        .last()
        .copied()
        .filter(|value| !is_default(value))
        .into_iter()
        .collect())
}

/// The wire type a field's values take, which a message has none of.
fn wire_type(kind: FieldType) -> Option<WireType> {
    match kind {
        FieldType::String | FieldType::Bytes => Some(WireType::Len),
        FieldType::Message | FieldType::Group => None,
        FieldType::Double
        | FieldType::Float
        | FieldType::Int64
        | FieldType::Uint64
        | FieldType::Int32
        | FieldType::Fixed64
        | FieldType::Fixed32
        | FieldType::Bool
        | FieldType::Uint32
        | FieldType::Enum
        | FieldType::Sfixed32
        | FieldType::Sfixed64
        | FieldType::Sint32
        | FieldType::Sint64 => kind.scalar_wire(),
    }
}

fn number_value(wire: WireType, number: u64) -> Value<'static> {
    match wire {
        WireType::Varint | WireType::Len => Value::Varint(number),
        WireType::I64 => Value::I64(number),
        WireType::I32 => Value::I32(wire::low32(number)),
    }
}

fn is_default(value: &Value<'_>) -> bool {
    match *value {
        Value::Varint(number) | Value::I64(number) => number == 0,
        Value::I32(number) => number == 0,
        Value::Len(bytes) => bytes.is_empty(),
    }
}

/// One value as protobuf's text format writes it.
fn value_text(schema: &Schema, field: &Field, value: Value<'_>) -> Result<String, SettingsError> {
    let number = value.number().unwrap_or_default();
    let bytes = match value {
        Value::Len(bytes) => bytes,
        Value::Varint(_) | Value::I64(_) | Value::I32(_) => &[],
    };
    Ok(match field.kind {
        FieldType::Double => double_text(f64::from_bits(number)),
        FieldType::Float => float_text(f32::from_bits(wire::low32(number))),
        FieldType::Int64 | FieldType::Sfixed64 => number.cast_signed().to_string(),
        FieldType::Uint64 | FieldType::Fixed64 | FieldType::Fixed32 => number.to_string(),
        FieldType::Uint32 => wire::low32(number).to_string(),
        FieldType::Int32 | FieldType::Sfixed32 => wire::low32(number).cast_signed().to_string(),
        FieldType::Bool => (number != 0).to_string(),
        FieldType::Sint32 => wire::zigzag_decode(u64::from(wire::low32(number))).to_string(),
        FieldType::Sint64 => wire::zigzag_decode(number).to_string(),
        FieldType::Enum => {
            let number = wire::low32(number).cast_signed();
            match schema.enum_type(&field.type_name)?.value_name(number) {
                Some(name) => name.to_owned(),
                None => number.to_string(),
            }
        }
        FieldType::String | FieldType::Bytes | FieldType::Message | FieldType::Group => {
            quoted(bytes)
        }
    })
}

/// Text in double quotes, escaped as protobuf's text format escapes it,
/// every byte outside printable ASCII as three octal digits.
fn quoted(bytes: &[u8]) -> String {
    let mut text = String::from("\"");
    for &byte in bytes {
        match byte {
            b'\n' => text.push_str("\\n"),
            b'\r' => text.push_str("\\r"),
            b'\t' => text.push_str("\\t"),
            b'"' => text.push_str("\\\""),
            b'\'' => text.push_str("\\'"),
            b'\\' => text.push_str("\\\\"),
            0x20..=0x7e => text.push(char::from(byte)),
            _ => {
                text.push('\\');
                for shift in [6, 3, 0] {
                    text.push(char::from(b'0' + ((byte >> shift) & 7)));
                }
            }
        }
    }
    text.push('"');
    text
}

/// A double as Python prints it, which the old tool's output did.
fn double_text(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    python_layout(&format!("{value:e}"))
}

/// A float as protobuf's Python text format prints it, the shortest digits
/// that read back as the same float, laid out as Python lays out a double.
fn float_text(value: f32) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    python_layout(&format!("{value:e}"))
}

/// Rust's shortest scientific form, such as `1.5e16`, laid out as Python's
/// `repr` lays a float out: plain from 0.0001 up to below 1e16 with at least
/// one digit after the point, and with an exponent of two digits or more
/// outside that.
fn python_layout(scientific: &str) -> String {
    let (sign, unsigned) = match scientific.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", scientific),
    };
    if unsigned == "inf" {
        return format!("{sign}inf");
    }
    let (mantissa, exponent) = unsigned.split_once('e').unwrap_or((unsigned, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i64 = exponent.parse().unwrap_or_default();
    let point = exponent + 1;
    let count = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    let body = if point <= -4 || point > 16 {
        let (first, rest) = digits.split_at_checked(1).unwrap_or((&digits, ""));
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        // A sign always, then two digits at least, as Python writes 1e+16 and 1e-05.
        format!("{first}{fraction}e{exponent:+03}")
    } else if point <= 0 {
        let zeros = "0".repeat(usize::try_from(-point).unwrap_or_default());
        format!("0.{zeros}{digits}")
    } else if point >= count {
        let zeros = "0".repeat(usize::try_from(point - count).unwrap_or_default());
        format!("{digits}{zeros}.0")
    } else {
        let at = usize::try_from(point).unwrap_or_default();
        let (whole, fraction) = digits.split_at_checked(at).unwrap_or((&digits, ""));
        format!("{whole}.{fraction}")
    };
    format!("{sign}{body}")
}

/// The settings in `data` with the field at the dotted `path` set to
/// `value`, every other field's bytes kept as they were.
pub fn set(
    schema: &Schema,
    message: &str,
    data: &[u8],
    path: &str,
    value: &str,
) -> Result<Vec<u8>, SettingsError> {
    let message = schema.message(message)?;
    let mut parts = path.split('.');
    let first = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    let assignment = Assignment { path, text: value };
    set_in(schema, message, data, &assignment, first, &rest)
}

/// One `path=value` the command line asked for.
struct Assignment<'a> {
    path: &'a str,
    text: &'a str,
}

/// `data`, a `message`, with the field `part` and the `rest` of the path
/// under it set, every other field's bytes kept in their place.
fn set_in(
    schema: &Schema,
    message: &Message,
    data: &[u8],
    assignment: &Assignment<'_>,
    part: &str,
    rest: &[&str],
) -> Result<Vec<u8>, SettingsError> {
    let path = assignment.path.to_owned();
    let field = message
        .field_named(part)
        .ok_or_else(|| SettingsError::UnknownField {
            path: path.clone(),
            part: part.to_owned(),
            message: message.name.clone(),
        })?;
    if field.repeated {
        return Err(SettingsError::List {
            path,
            part: part.to_owned(),
        });
    }
    let raw = wire::fields(data)?;
    let replacement = match rest.split_first() {
        None => encoded_value(schema, field, assignment)?,
        Some((next, rest)) => {
            if !is_message(field.kind) {
                return Err(SettingsError::NotAMessage {
                    path,
                    part: part.to_owned(),
                });
            }
            let found = raw.iter().filter(|raw| raw.number == field.number);
            let inner = message_payloads(field, found).concat();
            let changed = set_in(
                schema,
                schema.message_type(&field.type_name)?,
                &inner,
                assignment,
                next,
                rest,
            )?;
            let mut encoded = Vec::new();
            wire::write_field(field.number, &Value::Len(&changed), &mut encoded);
            Some(encoded)
        }
    };
    Ok(rebuild(&raw, field.number, replacement.as_deref()))
}

/// The fields with every occurrence of field `number` replaced by
/// `replacement` where the first one stood, or where field number order puts
/// it when the field was not there, or taken out when there is none.
fn rebuild(raw: &[RawField<'_>], number: u32, replacement: Option<&[u8]>) -> Vec<u8> {
    let replacement = replacement.unwrap_or_default();
    let present = raw.iter().any(|field| field.number == number);
    let mut out = Vec::new();
    let mut placed = false;
    for field in raw {
        let here = if present {
            field.number == number
        } else {
            // #[gamma::skip(relational, reason = "no field has the number here, so >= finds the same place")]
            field.number > number
        };
        if here && !placed {
            out.extend_from_slice(replacement);
            placed = true;
        }
        if field.number != number {
            out.extend_from_slice(field.encoded);
        }
    }
    if !placed {
        out.extend_from_slice(replacement);
    }
    out
}

/// The field with the value the assignment gives it, or none at its default,
/// which proto3 never writes.
fn encoded_value(
    schema: &Schema,
    field: &Field,
    assignment: &Assignment<'_>,
) -> Result<Option<Vec<u8>>, SettingsError> {
    let value = parse_value(schema, field, assignment)?;
    if is_default(&value) {
        return Ok(None);
    }
    let mut encoded = Vec::new();
    wire::write_field(field.number, &value, &mut encoded);
    Ok(Some(encoded))
}

const SIGNED_32: &str = "32 bit integer";
const UNSIGNED_32: &str = "32 bit unsigned integer";
const SIGNED_64: &str = "64 bit integer";
const UNSIGNED_64: &str = "64 bit unsigned integer";
const NUMBER: &str = "number";

/// The assignment's text read as a value of the field's kind.
fn parse_value<'a>(
    schema: &Schema,
    field: &Field,
    assignment: &Assignment<'a>,
) -> Result<Value<'a>, SettingsError> {
    let text = assignment.text;
    let wrong = |kind: &str| SettingsError::Value {
        path: assignment.path.to_owned(),
        value: text.to_owned(),
        kind: kind.to_owned(),
    };
    match field.kind {
        FieldType::Bool => match text {
            "true" | "True" | "t" | "1" => Ok(Value::Varint(1)),
            "false" | "False" | "f" | "0" => Ok(Value::Varint(0)),
            _ => Err(wrong("bool")),
        },
        FieldType::Int32 => integer::<i32>(text)
            .map(|number| Value::Varint(i64::from(number).cast_unsigned()))
            .ok_or_else(|| wrong(SIGNED_32)),
        FieldType::Sint32 => integer::<i32>(text)
            .map(|number| Value::Varint(wire::zigzag_encode(i64::from(number))))
            .ok_or_else(|| wrong(SIGNED_32)),
        FieldType::Sfixed32 => integer::<i32>(text)
            .map(|number| Value::I32(number.cast_unsigned()))
            .ok_or_else(|| wrong(SIGNED_32)),
        FieldType::Uint32 => integer::<u32>(text)
            .map(|number| Value::Varint(u64::from(number)))
            .ok_or_else(|| wrong(UNSIGNED_32)),
        FieldType::Fixed32 => integer::<u32>(text)
            .map(Value::I32)
            .ok_or_else(|| wrong(UNSIGNED_32)),
        FieldType::Int64 => integer::<i64>(text)
            .map(|number| Value::Varint(number.cast_unsigned()))
            .ok_or_else(|| wrong(SIGNED_64)),
        FieldType::Sint64 => integer::<i64>(text)
            .map(|number| Value::Varint(wire::zigzag_encode(number)))
            .ok_or_else(|| wrong(SIGNED_64)),
        FieldType::Sfixed64 => integer::<i64>(text)
            .map(|number| Value::I64(number.cast_unsigned()))
            .ok_or_else(|| wrong(SIGNED_64)),
        FieldType::Uint64 => integer::<u64>(text)
            .map(Value::Varint)
            .ok_or_else(|| wrong(UNSIGNED_64)),
        FieldType::Fixed64 => integer::<u64>(text)
            .map(Value::I64)
            .ok_or_else(|| wrong(UNSIGNED_64)),
        FieldType::Float => float::<f32>(text)
            .map(|number| Value::I32(number.to_bits()))
            .ok_or_else(|| wrong(NUMBER)),
        FieldType::Double => float::<f64>(text)
            .map(|number| Value::I64(number.to_bits()))
            .ok_or_else(|| wrong(NUMBER)),
        FieldType::Enum => {
            let enumeration = schema.enum_type(&field.type_name)?;
            enumeration
                .value_number(text)
                .or_else(|| integer::<i32>(text))
                .map(|number| Value::Varint(i64::from(number).cast_unsigned()))
                .ok_or_else(|| wrong(&format!("value of {}", enumeration.name)))
        }
        FieldType::String | FieldType::Bytes => Ok(Value::Len(unquoted(text).as_bytes())),
        FieldType::Message | FieldType::Group => Err(SettingsError::WholeMessage {
            path: assignment.path.to_owned(),
        }),
    }
}

/// A whole number in decimal, or in hex after `0x`, with an optional sign,
/// where it fits the type.
fn integer<T: TryFrom<i128>>(text: &str) -> Option<T> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let magnitude = match unsigned.strip_prefix("0x") {
        Some(hex) => u128::from_str_radix(hex, 16).ok()?,
        None => unsigned.parse::<u128>().ok()?,
    };
    let magnitude = i128::try_from(magnitude).ok()?;
    T::try_from(if negative { -magnitude } else { magnitude }).ok()
}

/// A number as protobuf's text format reads one, an `f` after it allowed.
fn float<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.parse()
        .ok()
        .or_else(|| text.strip_suffix(['f', 'F'])?.parse().ok())
}

/// Text in double quotes loses them. Escapes inside are kept as typed.
fn unquoted(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(text)
}

/// Where the game keeps its video settings, under the user's profile folder.
pub fn default_file(user_profile: &Path) -> PathBuf {
    user_profile
        .join("Saved Games")
        .join("ACE")
        .join("video.videosettings")
}

/// A backup's stamp, `YYYYmmdd-HHMMSS`, which sorts by when it was taken.
pub fn stamp(year: u16, month: u16, day: u16, hour: u16, minute: u16, second: u16) -> String {
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

/// The most backups of one file a single second takes before a write gives
/// up, far more than a person makes, so a file system that calls every name
/// taken fails the write rather than spinning.
const BACKUPS_PER_SECOND: u32 = 1000;

/// Copies `file` to `<file>.bak-<stamp>`, or with `-1`, `-2` and so on after
/// the stamp where that name is taken, and answers where.
pub fn backup(file: &Path, stamp: &str) -> io::Result<PathBuf> {
    let mut copy = backup_name(file, stamp);
    for suffix in 1..BACKUPS_PER_SECOND {
        if !copy.exists() {
            break;
        }
        copy = backup_name(file, &format!("{stamp}-{suffix}"));
    }
    if copy.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{} and every backup numbered before it are taken",
                copy.display()
            ),
        ));
    }
    fs::copy(file, &copy)?;
    Ok(copy)
}

fn backup_name(file: &Path, stamp: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".bak-");
    name.push(stamp);
    PathBuf::from(name)
}

/// The newest of `file`'s backups by name, where it has one.
pub fn latest_backup(file: &Path) -> io::Result<Option<PathBuf>> {
    // A bare file name has an empty parent, which the absolute path fills in.
    let absolute = std::path::absolute(file)?;
    let Some(folder) = absolute.parent() else {
        return Ok(None);
    };
    let prefix = format!(
        "{}.bak-",
        file.file_name().unwrap_or_default().to_string_lossy()
    );
    let mut names = Vec::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.starts_with(&prefix) {
            names.push(name);
        }
    }
    Ok(names.into_iter().max().map(|name| folder.join(name)))
}

/// Writes `data` to `file` after backing up what it held, and answers
/// where the backup went.
pub fn write_with_backup(file: &Path, data: &[u8], stamp: &str) -> io::Result<PathBuf> {
    let copy = backup(file, stamp)?;
    fs::write(file, data)?;
    Ok(copy)
}

/// Copies `source` over `file`, after backing up what `file` held where it
/// is there, and answers where that backup went.
pub fn restore(file: &Path, source: &Path, stamp: &str) -> io::Result<Option<PathBuf>> {
    if !source.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("backup not found: {}", source.display()),
        ));
    }
    let copy = if file.exists() {
        Some(backup(file, stamp)?)
    } else {
        None
    };
    fs::copy(source, file)?;
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::schema::build::*;
    use crate::wire::{Value, write_field};

    const PACKAGE: &str = "acevo.test";

    /// The schema of a small settings file laid out as the game's: nested
    /// messages, an enum and a field of every number kind.
    fn schema() -> Schema {
        let quality = enumeration(
            "Quality",
            &[
                ("Quality_Low", 0),
                ("Quality_High", 2),
                ("Quality_Ultra", 3),
            ],
        );
        let clouds = message(
            "Clouds",
            &[field("cloudsQuality", 1, ENUM, ".acevo.test.Quality")],
            &[],
            &[],
        );
        let graphics = message(
            "Graphics",
            &[
                field("textureQuality", 1, ENUM, ".acevo.test.Quality"),
                field("poolSize", 2, INT32, ""),
                field("clouds", 3, MESSAGE, ".acevo.test.Graphics.Clouds"),
            ],
            &[clouds],
            &[],
        );
        let video = message(
            "VideoSettings",
            &[
                field("graphics", 1, MESSAGE, ".acevo.test.Graphics"),
                field("name", 3, STRING, ""),
                repeated("sizes", 4, INT32, ""),
                field("scale", 5, FLOAT, ""),
                field("gamma", 6, DOUBLE, ""),
                field("vsync", 7, BOOL, ""),
                field("quality", 8, ENUM, ".acevo.test.Quality"),
                repeated("presets", 9, MESSAGE, ".acevo.test.Graphics"),
                field("offset", 10, SINT32, ""),
                field("big", 11, UINT64, ""),
                field("f32", 12, FIXED32, ""),
                field("sf64", 13, SFIXED64, ""),
                field("blob", 14, BYTES, ""),
                field("i64", 15, INT64, ""),
                field("u32", 16, UINT32, ""),
                field("s64", 17, SINT64, ""),
                field("f64", 18, FIXED64, ""),
                field("sf32", 19, SFIXED32, ""),
                field("node", 20, MESSAGE, ".acevo.test.Node"),
            ],
            &[],
            &[],
        );
        let node = message(
            "Node",
            &[field("node", 20, MESSAGE, ".acevo.test.Node")],
            &[],
            &[],
        );
        let file = file(
            "acevo/video.proto",
            PACKAGE,
            &[],
            &[video, graphics, node],
            &[quality],
        );
        Schema::from_exe(&exe(&[file]))
    }

    fn shown(data: &[u8]) -> String {
        let mut out = Vec::new();
        show(&schema(), "VideoSettings", data, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn encoded(number: u32, value: Value<'_>) -> Vec<u8> {
        let mut out = Vec::new();
        write_field(number, &value, &mut out);
        out
    }

    fn concat(parts: &[Vec<u8>]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn show_prints_nested_messages_and_enum_names_in_field_number_order() {
        let graphics = concat(&[varint(1, 2), varint(2, 1024)]);
        let data = concat(&[varint(7, 1), len(1, &graphics), string(3, "abc")]);
        assert_eq!(
            shown(&data),
            "graphics {\n  textureQuality: Quality_High\n  poolSize: 1024\n}\nname: \"abc\"\nvsync: true\n\n"
        );
    }

    #[test]
    fn show_prints_a_message_nested_two_deep_with_its_indent() {
        let clouds = varint(1, 3);
        let graphics = len(3, &clouds);
        assert_eq!(
            shown(&len(1, &graphics)),
            "graphics {\n  clouds {\n    cloudsQuality: Quality_Ultra\n  }\n}\n\n"
        );
    }

    #[test]
    fn an_enum_number_the_schema_does_not_name_prints_as_the_number() {
        assert_eq!(shown(&varint(8, 7)), "quality: 7\n\n");
    }

    #[test]
    fn floats_and_doubles_print_as_python_prints_them() {
        let data = concat(&[
            encoded(5, Value::I32(0.1_f32.to_bits())),
            encoded(6, Value::I64(1e16_f64.to_bits())),
        ]);
        assert_eq!(shown(&data), "scale: 0.1\ngamma: 1e+16\n\n");
    }

    #[test]
    fn python_float_layout_by_magnitude() {
        for (value, text) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (1.5, "1.5"),
            (-2.5, "-2.5"),
            (123_456_789.0, "123456789.0"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.5e16, "1.5e+16"),
            (0.0001, "0.0001"),
            (0.000_123, "0.000123"),
            (0.00001, "1e-05"),
            (2.5e-300, "2.5e-300"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(double_text(value), text, "{value:e}");
        }
        for (value, text) in [
            (0.1_f32, "0.1"),
            (3.402_823_5e38_f32, "3.4028235e+38"),
            (1.0_f32, "1.0"),
            (f32::NAN, "nan"),
            (f32::NEG_INFINITY, "-inf"),
        ] {
            assert_eq!(float_text(value), text, "{value:e}");
        }
    }

    #[test]
    fn text_is_escaped_as_protobufs_text_format_escapes_it() {
        let data = concat(&[
            len(3, "a\"b\\c\n\t\r'\u{e9}\u{1}\u{7f}".as_bytes()),
            len(14, &[0, b'z', 0xff]),
        ]);
        assert_eq!(
            shown(&data),
            "name: \"a\\\"b\\\\c\\n\\t\\r\\'\\303\\251\\001\\177\"\nblob: \"\\000z\\377\"\n\n"
        );
    }

    #[test]
    fn a_list_of_numbers_prints_a_line_per_value_packed_or_not() {
        let mut packed = Vec::new();
        crate::wire::write_varint(1, &mut packed);
        crate::wire::write_varint(2, &mut packed);
        let data = concat(&[len(4, &packed), varint(4, 3)]);
        assert_eq!(shown(&data), "sizes: 1\nsizes: 2\nsizes: 3\n\n");
    }

    #[test]
    fn a_list_of_messages_prints_a_block_per_message() {
        let data = concat(&[len(9, &varint(2, 1)), len(9, &varint(2, 2))]);
        assert_eq!(
            shown(&data),
            "presets {\n  poolSize: 1\n}\npresets {\n  poolSize: 2\n}\n\n"
        );
    }

    #[test]
    fn a_message_given_twice_is_merged_and_the_last_number_wins() {
        let data = concat(&[
            len(1, &concat(&[varint(1, 2), varint(2, 1)])),
            len(1, &varint(2, 5)),
            varint(7, 0),
            varint(7, 1),
        ]);
        assert_eq!(
            shown(&data),
            "graphics {\n  textureQuality: Quality_High\n  poolSize: 5\n}\nvsync: true\n\n"
        );
    }

    #[test]
    fn a_number_at_its_default_is_not_shown_and_an_empty_message_is() {
        let data = concat(&[
            len(1, &[]),
            varint(7, 0),
            string(3, ""),
            encoded(5, Value::I32(0)),
        ]);
        assert_eq!(shown(&data), "graphics {\n}\n\n");
    }

    #[test]
    fn negative_zero_is_not_the_default() {
        let data = encoded(6, Value::I64((-0.0_f64).to_bits()));
        assert_eq!(shown(&data), "gamma: -0.0\n\n");
    }

    #[test]
    fn every_number_kind_reads_as_its_type() {
        let data = concat(&[
            varint(10, 5),
            varint(11, u64::MAX),
            encoded(12, Value::I32(u32::MAX)),
            encoded(13, Value::I64((-5_i64).cast_unsigned())),
            varint(15, u64::MAX),
            varint(16, u64::MAX),
            varint(17, 3),
            encoded(18, Value::I64(u64::MAX)),
            encoded(19, Value::I32((-2_i32).cast_unsigned())),
            varint(2, 0),
        ]);
        assert_eq!(
            shown(&data),
            "offset: -3\nbig: 18446744073709551615\nf32: 4294967295\nsf64: -5\ni64: -1\n\
             u32: 4294967295\ns64: -2\nf64: 18446744073709551615\nsf32: -2\n\n"
        );
    }

    #[test]
    fn an_int32_written_as_ten_bytes_reads_negative() {
        let graphics = varint(2, (-1_i64).cast_unsigned());
        assert_eq!(
            shown(&len(1, &graphics)),
            "graphics {\n  poolSize: -1\n}\n\n"
        );
    }

    #[test]
    fn fields_the_schema_does_not_know_or_of_the_wrong_wire_type_are_not_shown() {
        let data = concat(&[varint(99, 1), string(7, "x"), varint(3, 1), varint(1, 2)]);
        assert_eq!(shown(&data), "\n");
    }

    #[test]
    fn show_fails_on_an_unknown_message_and_on_bytes_that_are_not_protobuf() {
        let mut out = Vec::new();
        assert!(matches!(
            show(&schema(), "Nope", &[], &mut out),
            Err(SettingsError::Schema(_))
        ));
        assert!(matches!(
            show(&schema(), "VideoSettings", &[0x0a, 0x05], &mut out),
            Err(SettingsError::Wire(_))
        ));
        assert!(matches!(
            show(&schema(), "VideoSettings", &len(1, &[0x0a, 0x05]), &mut out),
            Err(SettingsError::Wire(_))
        ));
    }

    fn nested_nodes(count: usize) -> Vec<u8> {
        let mut data = Vec::new();
        for _ in 0..count {
            data = len(20, &data);
        }
        data
    }

    #[test]
    fn show_reads_messages_nested_as_deep_as_protobuf_allows_and_no_deeper() {
        let mut out = Vec::new();
        assert!(
            show(
                &schema(),
                "VideoSettings",
                &nested_nodes(MAX_DEPTH),
                &mut out
            )
            .is_ok()
        );
        assert!(matches!(
            show(
                &schema(),
                "VideoSettings",
                &nested_nodes(MAX_DEPTH + 1),
                &mut out
            ),
            Err(SettingsError::TooDeep)
        ));
    }

    fn set_to(data: &[u8], path: &str, value: &str) -> Result<Vec<u8>, SettingsError> {
        set(&schema(), "VideoSettings", data, path, value)
    }

    #[test]
    fn set_changes_one_field_in_place_and_keeps_every_other_byte() {
        let graphics = concat(&[varint(2, 1024), varint(1, 2)]);
        let data = concat(&[string(3, "abc"), len(1, &graphics), varint(99, 7)]);
        let changed = set_to(&data, "graphics.textureQuality", "Quality_Ultra").unwrap();
        let graphics = concat(&[varint(2, 1024), varint(1, 3)]);
        assert_eq!(
            changed,
            concat(&[string(3, "abc"), len(1, &graphics), varint(99, 7)])
        );
    }

    #[test]
    fn set_adds_a_missing_field_in_field_number_order() {
        let data = concat(&[len(1, &[]), string(3, "abc"), varint(8, 2)]);
        assert_eq!(
            set_to(&data, "vsync", "true").unwrap(),
            concat(&[len(1, &[]), string(3, "abc"), varint(7, 1), varint(8, 2)])
        );
        assert_eq!(
            set_to(&string(3, "abc"), "quality", "Quality_High").unwrap(),
            concat(&[string(3, "abc"), varint(8, 2)])
        );
    }

    #[test]
    fn set_makes_the_messages_a_path_goes_through() {
        assert_eq!(
            set_to(&[], "graphics.clouds.cloudsQuality", "Quality_High").unwrap(),
            len(1, &len(3, &varint(1, 2)))
        );
    }

    #[test]
    fn set_to_the_default_takes_the_field_out() {
        let data = concat(&[varint(7, 1), varint(8, 2)]);
        assert_eq!(set_to(&data, "vsync", "false").unwrap(), varint(8, 2));
        assert_eq!(
            set_to(&data, "quality", "Quality_Low").unwrap(),
            varint(7, 1)
        );
    }

    #[test]
    fn set_merges_a_message_given_twice_before_changing_it() {
        let data = concat(&[len(1, &varint(1, 2)), varint(7, 1), len(1, &varint(2, 5))]);
        assert_eq!(
            set_to(&data, "graphics.poolSize", "7").unwrap(),
            concat(&[len(1, &concat(&[varint(1, 2), varint(2, 7)])), varint(7, 1)])
        );
    }

    #[test]
    fn set_reads_each_kind_of_value() {
        for (path, text, number, value) in [
            ("vsync", "true", 7, Value::Varint(1)),
            ("vsync", "True", 7, Value::Varint(1)),
            ("vsync", "t", 7, Value::Varint(1)),
            ("vsync", "1", 7, Value::Varint(1)),
            ("graphics.poolSize", "-1", 2, Value::Varint(u64::MAX)),
            ("u32", "4294967295", 16, Value::Varint(4_294_967_295)),
            ("offset", "-3", 10, Value::Varint(5)),
            ("i64", "-9223372036854775808", 15, Value::Varint(1 << 63)),
            ("big", "0x10", 11, Value::Varint(16)),
            ("big", "+7", 11, Value::Varint(7)),
            ("s64", "-2", 17, Value::Varint(3)),
            ("f32", "7", 12, Value::I32(7)),
            ("sf32", "-2", 19, Value::I32((-2_i32).cast_unsigned())),
            ("f64", "8", 18, Value::I64(8)),
            ("sf64", "-5", 13, Value::I64((-5_i64).cast_unsigned())),
            ("scale", "0.5", 5, Value::I32(0.5_f32.to_bits())),
            ("scale", "1.5f", 5, Value::I32(1.5_f32.to_bits())),
            ("scale", "inf", 5, Value::I32(f32::INFINITY.to_bits())),
            ("gamma", "2.5", 6, Value::I64(2.5_f64.to_bits())),
            ("quality", "Quality_Ultra", 8, Value::Varint(3)),
            ("quality", "9", 8, Value::Varint(9)),
            ("quality", "-1", 8, Value::Varint(u64::MAX)),
            ("name", "plain", 3, Value::Len(b"plain")),
            ("name", "\"quoted\"", 3, Value::Len(b"quoted")),
            ("name", "\"", 3, Value::Len(b"\"")),
            ("blob", "raw", 14, Value::Len(b"raw")),
        ] {
            let expected = if number == 2 {
                len(1, &encoded(number, value))
            } else {
                encoded(number, value)
            };
            assert_eq!(set_to(&[], path, text).unwrap(), expected, "{path}={text}");
        }
    }

    #[test]
    fn a_value_of_the_wrong_kind_fails_naming_the_path_and_the_kind() {
        for (path, text, kind) in [
            ("vsync", "yes", "bool"),
            ("graphics.poolSize", "2147483648", "32 bit integer"),
            ("u32", "-1", "32 bit unsigned integer"),
            ("big", "x", "64 bit unsigned integer"),
            ("i64", "9223372036854775808", "64 bit integer"),
            ("offset", "1.5", "32 bit integer"),
            ("s64", "", "64 bit integer"),
            ("f32", "-1", "32 bit unsigned integer"),
            ("sf32", "3000000000", "32 bit integer"),
            ("f64", "-1", "64 bit unsigned integer"),
            ("sf64", "a", "64 bit integer"),
            ("scale", "abc", "number"),
            ("gamma", "1.5.1", "number"),
            ("quality", "Quality_Nope", "value of acevo.test.Quality"),
        ] {
            match set_to(&[], path, text) {
                Err(SettingsError::Value {
                    path: named,
                    value,
                    kind: named_kind,
                }) => {
                    assert_eq!(
                        (named.as_str(), value.as_str(), named_kind.as_str()),
                        (path, text, kind)
                    );
                }
                other => panic!("{path}={text} gave {other:?}"),
            }
        }
    }

    #[test]
    fn a_path_that_names_no_field_fails_before_anything_changes() {
        for (path, part, message) in [
            ("nope", "nope", "acevo.test.VideoSettings"),
            ("graphics.nope", "nope", "acevo.test.Graphics"),
            ("", "", "acevo.test.VideoSettings"),
        ] {
            match set_to(&[], path, "1") {
                Err(SettingsError::UnknownField {
                    path: named,
                    part: named_part,
                    message: named_message,
                }) => assert_eq!(
                    (named.as_str(), named_part.as_str(), named_message.as_str()),
                    (path, part, message)
                ),
                other => panic!("{path} gave {other:?}"),
            }
        }
    }

    #[test]
    fn a_path_through_a_number_to_a_message_or_into_a_list_fails() {
        assert!(matches!(
            set_to(&[], "name.x", "1"),
            Err(SettingsError::NotAMessage { path, part }) if path == "name.x" && part == "name"
        ));
        assert!(matches!(
            set_to(&[], "graphics", "1"),
            Err(SettingsError::WholeMessage { path }) if path == "graphics"
        ));
        assert!(matches!(
            set_to(&[], "sizes", "1"),
            Err(SettingsError::List { path, part }) if path == "sizes" && part == "sizes"
        ));
        assert!(matches!(
            set_to(&[], "presets.poolSize", "1"),
            Err(SettingsError::List { path, part }) if path == "presets.poolSize" && part == "presets"
        ));
    }

    #[test]
    fn set_fails_on_bytes_that_are_not_protobuf() {
        assert!(matches!(
            set_to(&[0x0a, 0x05], "vsync", "true"),
            Err(SettingsError::Wire(_))
        ));
        assert!(matches!(
            set_to(&len(1, &[0x0a, 0x05]), "graphics.poolSize", "1"),
            Err(SettingsError::Wire(_))
        ));
    }

    #[test]
    fn the_video_settings_live_in_saved_games() {
        assert_eq!(
            default_file(Path::new("C:\\Users\\someone")),
            Path::new("C:\\Users\\someone\\Saved Games\\ACE\\video.videosettings")
        );
    }

    #[test]
    fn a_stamp_is_zero_padded_so_it_sorts_by_time() {
        assert_eq!(stamp(2026, 1, 2, 3, 4, 5), "20260102-030405");
        assert_eq!(stamp(2026, 12, 16, 17, 30, 59), "20261216-173059");
    }

    /// A fresh folder of its own for each test that touches files.
    fn scratch() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "acevo-tools-settings-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        if folder.exists() {
            fs::remove_dir_all(&folder).unwrap();
        }
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_backup_never_overwrites_one_taken_in_the_same_second() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        fs::write(&file, b"one").unwrap();
        let first = backup(&file, "20261216-173000").unwrap();
        fs::write(&file, b"two").unwrap();
        let second = backup(&file, "20261216-173000").unwrap();
        let third = backup(&file, "20261216-173000").unwrap();
        assert_eq!(
            first,
            folder.join("video.videosettings.bak-20261216-173000")
        );
        assert_eq!(
            second,
            folder.join("video.videosettings.bak-20261216-173000-1")
        );
        assert_eq!(
            third,
            folder.join("video.videosettings.bak-20261216-173000-2")
        );
        assert_eq!(fs::read(first).unwrap(), b"one");
        assert_eq!(fs::read(second).unwrap(), b"two");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_latest_backup_is_the_last_by_name_of_this_files_own() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        assert_eq!(latest_backup(&file).unwrap(), None);
        for name in [
            "video.videosettings.bak-20260912-155348",
            "video.videosettings.bak-20261213-165603",
            "video.videosettings.bak-20261213-165603-1",
            "video.videosettings.bak-20260912-160110",
            "vr.videosettings.bak-20991231-000000",
            "video.videosettings",
        ] {
            fs::write(folder.join(name), b"").unwrap();
        }
        assert_eq!(
            latest_backup(&file).unwrap(),
            Some(folder.join("video.videosettings.bak-20261213-165603-1"))
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_write_keeps_the_old_bytes_in_its_backup() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        fs::write(&file, b"old").unwrap();
        let copy = write_with_backup(&file, b"new", "20261216-173000").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(fs::read(copy).unwrap(), b"old");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_restore_backs_up_what_it_replaces() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        let source = folder.join("video.videosettings.bak-20260912-155348");
        fs::write(&source, b"saved").unwrap();
        fs::write(&file, b"current").unwrap();
        let copy = restore(&file, &source, "20261216-173000").unwrap().unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"saved");
        assert_eq!(fs::read(copy).unwrap(), b"current");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_restore_with_no_file_to_replace_takes_no_backup() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        let source = folder.join("saved");
        fs::write(&source, b"saved").unwrap();
        assert_eq!(restore(&file, &source, "20261216-173000").unwrap(), None);
        assert_eq!(fs::read(&file).unwrap(), b"saved");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_restore_from_a_missing_backup_fails_and_touches_nothing() {
        let folder = scratch();
        let file = folder.join("video.videosettings");
        fs::write(&file, b"current").unwrap();
        let error = restore(&file, &folder.join("nope"), "20261216-173000").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(fs::read(&file).unwrap(), b"current");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }
}

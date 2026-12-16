//! The game's protobuf schema, read from the descriptors compiled into `AssettoCorsaEVO.exe`.
//!
//! The exe carries each `.proto` it was built with as a serialized `FileDescriptorProto`. They are
//! found by their file name field, cut where their fields stop parsing, and read into one schema.

use std::collections::BTreeMap;
use std::string::FromUtf8Error;

use thiserror::Error;

use crate::wire::{self, MAX_DEPTH, MAX_FIELD_NUMBER, Value, WireError, WireType};

/// The highest field of a `FileDescriptorProto` the cut accepts.
const HIGHEST_FILE_FIELD: u32 = 12;

/// The tags of the fields that may follow a file's name, its fields 2 to 6 as length delimited.
const TAGS_AFTER_NAME: [u8; 5] = [0x12, 0x1a, 0x22, 0x2a, 0x32];

const PROTO_SUFFIX: &[u8] = b".proto";

/// Errors from looking up a name in the schema.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SchemaError {
    #[error("no message named {0} in the game's schema")]
    UnknownMessage(String),
    #[error("the message name {name} is ambiguous, it could be {candidates}")]
    AmbiguousMessage { name: String, candidates: String },
    #[error("no enum named {0} in the game's schema")]
    UnknownEnum(String),
}

/// Why a byte run that looked like a descriptor was left out.
#[derive(Debug, Error)]
enum DescriptorError {
    #[error(transparent)]
    Wire(#[from] WireError),
    #[error(transparent)]
    NotUtf8(#[from] FromUtf8Error),
    #[error("field type {0} is not one protobuf knows")]
    FieldType(u64),
    #[error("field number {0} is out of range")]
    FieldNumber(u64),
    #[error("messages nest deeper than {MAX_DEPTH}")]
    TooDeep,
}

/// The type of a field, numbered as in `FieldDescriptorProto.Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Double,
    Float,
    Int64,
    Uint64,
    Int32,
    Fixed64,
    Fixed32,
    Bool,
    String,
    Group,
    Message,
    Bytes,
    Uint32,
    Enum,
    Sfixed32,
    Sfixed64,
    Sint32,
    Sint64,
}

impl FieldType {
    fn from_number(number: u64) -> Result<Self, DescriptorError> {
        Ok(match number {
            1 => Self::Double,
            2 => Self::Float,
            3 => Self::Int64,
            4 => Self::Uint64,
            5 => Self::Int32,
            6 => Self::Fixed64,
            7 => Self::Fixed32,
            8 => Self::Bool,
            9 => Self::String,
            10 => Self::Group,
            11 => Self::Message,
            12 => Self::Bytes,
            13 => Self::Uint32,
            14 => Self::Enum,
            15 => Self::Sfixed32,
            16 => Self::Sfixed64,
            17 => Self::Sint32,
            18 => Self::Sint64,
            other => return Err(DescriptorError::FieldType(other)),
        })
    }

    /// The wire type of one value of a number type, which a repeated field may also pack.
    /// Strings, bytes, messages and groups have none.
    pub fn scalar_wire(self) -> Option<WireType> {
        match self {
            Self::Int64
            | Self::Uint64
            | Self::Int32
            | Self::Bool
            | Self::Uint32
            | Self::Enum
            | Self::Sint32
            | Self::Sint64 => Some(WireType::Varint),
            Self::Double | Self::Fixed64 | Self::Sfixed64 => Some(WireType::I64),
            Self::Float | Self::Fixed32 | Self::Sfixed32 => Some(WireType::I32),
            Self::String | Self::Group | Self::Message | Self::Bytes => None,
        }
    }
}

/// One field of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub number: u32,
    pub repeated: bool,
    pub kind: FieldType,
    /// The full name of the message or enum type with a leading dot, empty for other types.
    pub type_name: String,
}

/// A message type, its full name without a leading dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Message {
    pub fn field_named(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name == name)
    }

    pub fn field_numbered(&self, number: u32) -> Option<&Field> {
        self.fields.iter().find(|field| field.number == number)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumValue {
    pub name: String,
    pub number: i32,
}

/// An enum type, its full name without a leading dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enum {
    pub name: String,
    pub values: Vec<EnumValue>,
}

impl Enum {
    /// The first value name with this number.
    pub fn value_name(&self, number: i32) -> Option<&str> {
        self.values
            .iter()
            .find(|value| value.number == number)
            .map(|value| value.name.as_str())
    }

    pub fn value_number(&self, name: &str) -> Option<i32> {
        self.values
            .iter()
            .find(|value| value.name == name)
            .map(|value| value.number)
    }
}

/// One `.proto` file found in the exe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtoFile {
    pub name: String,
    pub package: String,
    pub dependencies: Vec<String>,
}

/// Every message and enum of the files found, by full name.
#[derive(Debug, Default)]
pub struct Schema {
    files: Vec<ProtoFile>,
    messages: BTreeMap<String, Message>,
    enums: BTreeMap<String, Enum>,
}

#[derive(Default)]
struct FileProto {
    name: String,
    package: String,
    dependencies: Vec<String>,
    messages: Vec<MessageProto>,
    enums: Vec<Enum>,
}

#[derive(Default)]
struct MessageProto {
    name: String,
    fields: Vec<Field>,
    nested: Vec<MessageProto>,
    enums: Vec<Enum>,
}

impl Schema {
    /// Reads every descriptor found in the exe bytes. A byte run that only looked like one is
    /// left out, and a file found twice counts once, the first one found.
    pub fn from_exe(exe: &[u8]) -> Self {
        let mut schema = Self::default();
        for (start, _) in exe.iter().enumerate().filter(|&(_, &byte)| byte == 0x0a) {
            if let Some(file) = descriptor_at(exe, start)
                && !schema.files.iter().any(|known| known.name == file.name)
            {
                schema.add_file(file);
            }
        }
        schema
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// The files found, in the order they sit in the exe.
    pub fn files(&self) -> &[ProtoFile] {
        &self.files
    }

    /// The message with this full name, or the only one whose name ends in it after a dot, so
    /// `VideoSettings` finds `package.VideoSettings`.
    pub fn message(&self, name: &str) -> Result<&Message, SchemaError> {
        let name = name.strip_prefix('.').unwrap_or(name);
        if let Some(message) = self.messages.get(name) {
            return Ok(message);
        }
        let suffix = format!(".{name}");
        let found: Vec<&Message> = self
            .messages
            .values()
            .filter(|message| message.name.ends_with(&suffix))
            .collect();
        match found.as_slice() {
            [message] => Ok(*message),
            [] => Err(SchemaError::UnknownMessage(name.to_owned())),
            [_, _, ..] => Err(SchemaError::AmbiguousMessage {
                name: name.to_owned(),
                candidates: found
                    .iter()
                    .map(|message| message.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            }),
        }
    }

    /// The message a field's `type_name` names, fully qualified with or without the leading dot.
    pub fn message_type(&self, type_name: &str) -> Result<&Message, SchemaError> {
        self.messages
            .get(type_name.strip_prefix('.').unwrap_or(type_name))
            .ok_or_else(|| SchemaError::UnknownMessage(type_name.to_owned()))
    }

    /// The enum a field's `type_name` names, fully qualified with or without the leading dot.
    pub fn enum_type(&self, type_name: &str) -> Result<&Enum, SchemaError> {
        self.enums
            .get(type_name.strip_prefix('.').unwrap_or(type_name))
            .ok_or_else(|| SchemaError::UnknownEnum(type_name.to_owned()))
    }

    fn add_file(&mut self, file: FileProto) {
        for message in file.messages {
            self.add_message(&file.package, message);
        }
        for enumeration in file.enums {
            self.add_enum(&file.package, enumeration);
        }
        self.files.push(ProtoFile {
            name: file.name,
            package: file.package,
            dependencies: file.dependencies,
        });
    }

    fn add_message(&mut self, scope: &str, message: MessageProto) {
        let name = full_name(scope, &message.name);
        for nested in message.nested {
            self.add_message(&name, nested);
        }
        for enumeration in message.enums {
            self.add_enum(&name, enumeration);
        }
        self.messages.entry(name.clone()).or_insert(Message {
            name,
            fields: message.fields,
        });
    }

    fn add_enum(&mut self, scope: &str, enumeration: Enum) {
        let name = full_name(scope, &enumeration.name);
        self.enums.entry(name.clone()).or_insert(Enum {
            name,
            values: enumeration.values,
        });
    }
}

fn full_name(scope: &str, name: &str) -> String {
    if scope.is_empty() {
        name.to_owned()
    } else {
        format!("{scope}.{name}")
    }
}

/// The file whose descriptor starts at `start`, if one does.
///
/// It starts as protodesc.py's pattern says, field 1 of 3 to 120 printable characters and
/// `.proto`, then one of fields 2 to 6. Its length byte must cover exactly that name, and the
/// descriptor cut where its fields stop parsing must read back with that same name.
fn descriptor_at(exe: &[u8], start: usize) -> Option<FileProto> {
    let rest = exe.get(start..)?;
    let [0x0a, length, ref after @ ..] = *rest else {
        return None;
    };
    let name = after.get(..usize::from(length)).unwrap_or(after);
    if !looks_like_a_name(after) || !name.ends_with(PROTO_SUFFIX) {
        return None;
    }
    let Ok(file) = parse_file(exe.get(start..descriptor_end(exe, start))?) else {
        return None;
    };
    (file.name.as_bytes() == name).then_some(file)
}

/// Whether the bytes open with 3 to 120 printable characters, `.proto` and a tag of fields 2 to 6.
fn looks_like_a_name(bytes: &[u8]) -> bool {
    let printable = bytes
        .iter()
        .take(127)
        .take_while(|byte| (0x20..=0x7e).contains(*byte))
        .count();
    (3..=120).any(|base| {
        base + PROTO_SUFFIX.len() <= printable
            && bytes.get(base..base + PROTO_SUFFIX.len()) == Some(PROTO_SUFFIX)
            && bytes
                .get(base + PROTO_SUFFIX.len())
                .is_some_and(|tag| TAGS_AFTER_NAME.contains(tag))
    })
}

/// Where the descriptor starting at `start` stops, the first byte that is not one of its fields.
fn descriptor_end(data: &[u8], start: usize) -> usize {
    let mut at = start;
    // Each field takes at least two bytes, so the walk ends well inside this bound.
    for _ in start..data.len() {
        match wire::read_field(data, at) {
            Ok(field)
                if field.number <= HIGHEST_FILE_FIELD
                    && matches!(field.value, Value::Varint(_) | Value::Len(_)) =>
            {
                at += field.encoded.len();
            }
            Ok(_) | Err(_) => break,
        }
    }
    at
}

fn parse_file(data: &[u8]) -> Result<FileProto, DescriptorError> {
    let mut file = FileProto::default();
    for field in wire::fields(data)? {
        match (field.number, field.value) {
            (1, Value::Len(bytes)) => file.name = text(bytes)?,
            (2, Value::Len(bytes)) => file.package = text(bytes)?,
            (3, Value::Len(bytes)) => file.dependencies.push(text(bytes)?),
            (4, Value::Len(bytes)) => file.messages.push(parse_message(bytes, 1)?),
            (5, Value::Len(bytes)) => file.enums.push(parse_enum(bytes)?),
            _ => {}
        }
    }
    Ok(file)
}

fn parse_message(data: &[u8], depth: usize) -> Result<MessageProto, DescriptorError> {
    if depth > MAX_DEPTH {
        return Err(DescriptorError::TooDeep);
    }
    let mut message = MessageProto::default();
    for field in wire::fields(data)? {
        match (field.number, field.value) {
            (1, Value::Len(bytes)) => message.name = text(bytes)?,
            (2, Value::Len(bytes)) => message.fields.push(parse_field(bytes)?),
            (3, Value::Len(bytes)) => message.nested.push(parse_message(bytes, depth + 1)?),
            (4, Value::Len(bytes)) => message.enums.push(parse_enum(bytes)?),
            _ => {}
        }
    }
    Ok(message)
}

fn parse_field(data: &[u8]) -> Result<Field, DescriptorError> {
    let (mut name, mut number, mut label, mut kind, mut type_name) =
        (String::new(), 0, 0, 0, String::new());
    for field in wire::fields(data)? {
        match (field.number, field.value) {
            (1, Value::Len(bytes)) => name = text(bytes)?,
            (3, Value::Varint(value)) => number = value,
            (4, Value::Varint(value)) => label = value,
            (5, Value::Varint(value)) => kind = value,
            (6, Value::Len(bytes)) => type_name = text(bytes)?,
            _ => {}
        }
    }
    let number = match u32::try_from(number) {
        Ok(number) if (1..=MAX_FIELD_NUMBER).contains(&number) => number,
        Ok(_) | Err(_) => return Err(DescriptorError::FieldNumber(number)),
    };
    Ok(Field {
        name,
        number,
        repeated: label == 3,
        kind: FieldType::from_number(kind)?,
        type_name,
    })
}

fn parse_enum(data: &[u8]) -> Result<Enum, DescriptorError> {
    let mut enumeration = Enum {
        name: String::new(),
        values: Vec::new(),
    };
    for field in wire::fields(data)? {
        match (field.number, field.value) {
            (1, Value::Len(bytes)) => enumeration.name = text(bytes)?,
            (2, Value::Len(bytes)) => enumeration.values.push(parse_enum_value(bytes)?),
            _ => {}
        }
    }
    Ok(enumeration)
}

fn parse_enum_value(data: &[u8]) -> Result<EnumValue, DescriptorError> {
    let mut value = EnumValue {
        name: String::new(),
        number: 0,
    };
    for field in wire::fields(data)? {
        match (field.number, field.value) {
            (1, Value::Len(bytes)) => value.name = text(bytes)?,
            (2, Value::Varint(number)) => value.number = wire::low32(number).cast_signed(),
            _ => {}
        }
    }
    Ok(value)
}

fn text(bytes: &[u8]) -> Result<String, DescriptorError> {
    Ok(String::from_utf8(bytes.to_vec())?)
}

/// Builds descriptors and fake exe bytes for the tests of this module and the ones that use it.
#[cfg(test)]
pub(crate) mod build {
    use crate::wire::{Value, write_field};

    pub(crate) const DOUBLE: u64 = 1;
    pub(crate) const FLOAT: u64 = 2;
    pub(crate) const INT64: u64 = 3;
    pub(crate) const UINT64: u64 = 4;
    pub(crate) const INT32: u64 = 5;
    pub(crate) const FIXED64: u64 = 6;
    pub(crate) const FIXED32: u64 = 7;
    pub(crate) const BOOL: u64 = 8;
    pub(crate) const STRING: u64 = 9;
    pub(crate) const GROUP: u64 = 10;
    pub(crate) const MESSAGE: u64 = 11;
    pub(crate) const BYTES: u64 = 12;
    pub(crate) const UINT32: u64 = 13;
    pub(crate) const ENUM: u64 = 14;
    pub(crate) const SFIXED32: u64 = 15;
    pub(crate) const SFIXED64: u64 = 16;
    pub(crate) const SINT32: u64 = 17;
    pub(crate) const SINT64: u64 = 18;

    pub(crate) fn len(number: u32, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        write_field(number, &Value::Len(payload), &mut out);
        out
    }

    pub(crate) fn varint(number: u32, value: u64) -> Vec<u8> {
        let mut out = Vec::new();
        write_field(number, &Value::Varint(value), &mut out);
        out
    }

    pub(crate) fn string(number: u32, text: &str) -> Vec<u8> {
        len(number, text.as_bytes())
    }

    fn described_field(name: &str, number: u64, label: u64, kind: u64, type_name: &str) -> Vec<u8> {
        let mut out = string(1, name);
        out.extend(varint(3, number));
        out.extend(varint(4, label));
        out.extend(varint(5, kind));
        if !type_name.is_empty() {
            out.extend(string(6, type_name));
        }
        out
    }

    /// A `FieldDescriptorProto` with label optional.
    pub(crate) fn field(name: &str, number: u64, kind: u64, type_name: &str) -> Vec<u8> {
        described_field(name, number, 1, kind, type_name)
    }

    /// A `FieldDescriptorProto` with label repeated.
    pub(crate) fn repeated(name: &str, number: u64, kind: u64, type_name: &str) -> Vec<u8> {
        described_field(name, number, 3, kind, type_name)
    }

    /// A `DescriptorProto`.
    pub(crate) fn message(
        name: &str,
        fields: &[Vec<u8>],
        nested: &[Vec<u8>],
        enums: &[Vec<u8>],
    ) -> Vec<u8> {
        let mut out = string(1, name);
        for field in fields {
            out.extend(len(2, field));
        }
        for message in nested {
            out.extend(len(3, message));
        }
        for enumeration in enums {
            out.extend(len(4, enumeration));
        }
        out
    }

    /// An `EnumDescriptorProto`.
    pub(crate) fn enumeration(name: &str, values: &[(&str, i32)]) -> Vec<u8> {
        let mut out = string(1, name);
        for (value_name, number) in values {
            let mut value = string(1, value_name);
            value.extend(varint(2, i64::from(*number).cast_unsigned()));
            out.extend(len(2, &value));
        }
        out
    }

    /// A `FileDescriptorProto` of proto3 syntax.
    pub(crate) fn file(
        name: &str,
        package: &str,
        dependencies: &[&str],
        messages: &[Vec<u8>],
        enums: &[Vec<u8>],
    ) -> Vec<u8> {
        let mut out = string(1, name);
        if !package.is_empty() {
            out.extend(string(2, package));
        }
        for dependency in dependencies {
            out.extend(string(3, dependency));
        }
        for message in messages {
            out.extend(len(4, message));
        }
        for enumeration in enums {
            out.extend(len(5, enumeration));
        }
        out.extend(string(12, "proto3"));
        out
    }

    /// Exe bytes with the descriptors laid out among junk, each followed by bytes that stop its fields.
    pub(crate) fn exe(files: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"MZ\x90\x00\x03\x00\x0a\x05junk\x0a\x0a\x0a".to_vec();
        for file in files {
            out.extend(b"\x00\x00\x00\x00");
            out.extend(file);
            out.extend(b"\x00\x0a\x41.rdata\x00\x0a");
        }
        out.extend(b"\x00\x00\xff\xfe");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::build::*;
    use super::*;

    fn video_file() -> Vec<u8> {
        file(
            "acevo/video.proto",
            "acevo.test",
            &[],
            &[
                message(
                    "Graphics",
                    &[
                        field("quality", 1, ENUM, ".acevo.test.Quality"),
                        field("sharpness", 2, FLOAT, ""),
                        repeated("levels", 4, INT32, ""),
                        field("upscaling", 5, MESSAGE, ".acevo.test.Graphics.Upscaling"),
                        field("mode", 6, ENUM, ".acevo.test.Graphics.Mode"),
                    ],
                    &[message(
                        "Upscaling",
                        &[field("scale", 1, DOUBLE, "")],
                        &[],
                        &[],
                    )],
                    &[enumeration("Mode", &[("Mode_Off", 0), ("Mode_On", 1)])],
                ),
                message(
                    "VideoSettings",
                    &[field("graphics", 1, MESSAGE, ".acevo.test.Graphics")],
                    &[],
                    &[],
                ),
            ],
            &[enumeration(
                "Quality",
                &[("Quality_Low", 0), ("Quality_High", 1), ("Quality_Bad", -1)],
            )],
        )
    }

    fn names(schema: &Schema) -> Vec<&str> {
        schema
            .files()
            .iter()
            .map(|file| file.name.as_str())
            .collect()
    }

    fn message_names(schema: &Schema) -> Vec<&str> {
        schema.messages.keys().map(String::as_str).collect()
    }

    #[test]
    fn finds_a_descriptor_among_junk() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        assert_eq!(schema.file_count(), 1);
        assert_eq!(names(&schema), ["acevo/video.proto"]);
        assert_eq!(schema.files()[0].package, "acevo.test");
        assert_eq!(
            message_names(&schema),
            [
                "acevo.test.Graphics",
                "acevo.test.Graphics.Upscaling",
                "acevo.test.VideoSettings"
            ]
        );
    }

    #[test]
    fn finds_several_files_and_their_dependencies() {
        let base = file(
            "acevo/base.proto",
            "acevo.test",
            &[],
            &[message("Base", &[], &[], &[])],
            &[],
        );
        let video = file(
            "acevo/top.proto",
            "acevo.test",
            &["acevo/base.proto", "other.proto"],
            &[],
            &[],
        );
        let schema = Schema::from_exe(&exe(&[base, video]));
        assert_eq!(schema.file_count(), 2);
        assert_eq!(names(&schema), ["acevo/base.proto", "acevo/top.proto"]);
        assert_eq!(schema.files()[0].dependencies, Vec::<String>::new());
        assert_eq!(
            schema.files()[1].dependencies,
            ["acevo/base.proto", "other.proto"]
        );
    }

    #[test]
    fn an_exe_without_descriptors_gives_an_empty_schema() {
        let schema = Schema::from_exe(b"MZ\x0a\x0a\x00 nothing.proto here");
        assert_eq!(schema.file_count(), 0);
        assert!(schema.message("VideoSettings").is_err());
    }

    #[test]
    fn resolves_a_message_by_short_full_and_dotted_name() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        for name in [
            "VideoSettings",
            "acevo.test.VideoSettings",
            ".acevo.test.VideoSettings",
            "test.VideoSettings",
        ] {
            assert_eq!(
                schema.message(name).unwrap().name,
                "acevo.test.VideoSettings",
                "{name}"
            );
        }
        for name in [
            "Upscaling",
            "Graphics.Upscaling",
            "acevo.test.Graphics.Upscaling",
        ] {
            assert_eq!(
                schema.message(name).unwrap().name,
                "acevo.test.Graphics.Upscaling",
                "{name}"
            );
        }
    }

    #[test]
    fn a_partial_last_name_does_not_resolve() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        assert_eq!(
            schema.message("Settings"),
            Err(SchemaError::UnknownMessage("Settings".to_owned()))
        );
        assert_eq!(
            schema.message("oSettings"),
            Err(SchemaError::UnknownMessage("oSettings".to_owned()))
        );
        assert_eq!(
            schema.message(""),
            Err(SchemaError::UnknownMessage(String::new()))
        );
    }

    #[test]
    fn an_ambiguous_short_name_names_every_candidate() {
        let first = file(
            "first.proto",
            "first",
            &[],
            &[message("Settings", &[], &[], &[])],
            &[],
        );
        let second = file(
            "second.proto",
            "second",
            &[],
            &[message("Settings", &[], &[], &[])],
            &[],
        );
        let schema = Schema::from_exe(&exe(&[first, second]));
        assert_eq!(
            schema.message("Settings"),
            Err(SchemaError::AmbiguousMessage {
                name: "Settings".to_owned(),
                candidates: "first.Settings, second.Settings".to_owned()
            })
        );
        assert_eq!(
            schema.message("second.Settings").unwrap().name,
            "second.Settings"
        );
    }

    #[test]
    fn a_file_without_a_package_gives_bare_names() {
        let bare = file(
            "bare.proto",
            "",
            &[],
            &[message(
                "Outer",
                &[],
                &[message("Inner", &[], &[], &[])],
                &[enumeration("Kind", &[("A", 0)])],
            )],
            &[enumeration("Top", &[("B", 0)])],
        );
        let schema = Schema::from_exe(&exe(&[bare]));
        assert_eq!(message_names(&schema), ["Outer", "Outer.Inner"]);
        assert_eq!(schema.enum_type(".Outer.Kind").unwrap().name, "Outer.Kind");
        assert_eq!(schema.enum_type(".Top").unwrap().name, "Top");
    }

    #[test]
    fn reads_fields_with_their_number_label_type_and_type_name() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        let graphics = schema.message("acevo.test.Graphics").unwrap();
        let quality = graphics.field_named("quality").unwrap();
        assert_eq!(
            *quality,
            Field {
                name: "quality".to_owned(),
                number: 1,
                repeated: false,
                kind: FieldType::Enum,
                type_name: ".acevo.test.Quality".to_owned()
            }
        );
        let levels = graphics.field_numbered(4).unwrap();
        assert_eq!(levels.name, "levels");
        assert!(levels.repeated);
        assert_eq!(levels.kind, FieldType::Int32);
        assert_eq!(levels.type_name, "");
        assert_eq!(
            graphics.field_named("sharpness").unwrap().kind,
            FieldType::Float
        );
        assert_eq!(graphics.field_named("nothing"), None);
        assert_eq!(graphics.field_numbered(3), None);
        let names: Vec<&str> = graphics
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["quality", "sharpness", "levels", "upscaling", "mode"]
        );
    }

    #[test]
    fn resolves_field_type_names_to_messages_and_enums() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        assert_eq!(
            schema
                .message_type(".acevo.test.Graphics.Upscaling")
                .unwrap()
                .name,
            "acevo.test.Graphics.Upscaling"
        );
        assert_eq!(
            schema.message_type("acevo.test.Graphics").unwrap().name,
            "acevo.test.Graphics"
        );
        assert_eq!(
            schema.message_type(".Upscaling"),
            Err(SchemaError::UnknownMessage(".Upscaling".to_owned()))
        );
        let mode = schema.enum_type(".acevo.test.Graphics.Mode").unwrap();
        assert_eq!(mode.name, "acevo.test.Graphics.Mode");
        assert_eq!(
            schema.enum_type(".Mode"),
            Err(SchemaError::UnknownEnum(".Mode".to_owned()))
        );
    }

    #[test]
    fn enum_values_resolve_both_ways() {
        let schema = Schema::from_exe(&exe(&[video_file()]));
        let quality = schema.enum_type(".acevo.test.Quality").unwrap();
        assert_eq!(
            quality.values,
            [
                EnumValue {
                    name: "Quality_Low".to_owned(),
                    number: 0
                },
                EnumValue {
                    name: "Quality_High".to_owned(),
                    number: 1
                },
                EnumValue {
                    name: "Quality_Bad".to_owned(),
                    number: -1
                },
            ]
        );
        assert_eq!(quality.value_name(1), Some("Quality_High"));
        assert_eq!(quality.value_name(-1), Some("Quality_Bad"));
        assert_eq!(quality.value_name(2), None);
        assert_eq!(quality.value_number("Quality_Low"), Some(0));
        assert_eq!(quality.value_number("Quality_Bad"), Some(-1));
        assert_eq!(quality.value_number("quality_low"), None);
    }

    #[test]
    fn an_alias_resolves_to_the_first_name() {
        let aliased = file(
            "enum.proto",
            "",
            &[],
            &[],
            &[enumeration("E", &[("FIRST", 1), ("SECOND", 1)])],
        );
        let schema = Schema::from_exe(&exe(&[aliased]));
        let values = schema.enum_type(".E").unwrap();
        assert_eq!(values.value_name(1), Some("FIRST"));
        assert_eq!(values.value_number("SECOND"), Some(1));
    }

    #[test]
    fn every_field_type_is_read() {
        let kinds = [
            (DOUBLE, FieldType::Double),
            (FLOAT, FieldType::Float),
            (INT64, FieldType::Int64),
            (UINT64, FieldType::Uint64),
            (INT32, FieldType::Int32),
            (FIXED64, FieldType::Fixed64),
            (FIXED32, FieldType::Fixed32),
            (BOOL, FieldType::Bool),
            (STRING, FieldType::String),
            (GROUP, FieldType::Group),
            (MESSAGE, FieldType::Message),
            (BYTES, FieldType::Bytes),
            (UINT32, FieldType::Uint32),
            (ENUM, FieldType::Enum),
            (SFIXED32, FieldType::Sfixed32),
            (SFIXED64, FieldType::Sfixed64),
            (SINT32, FieldType::Sint32),
            (SINT64, FieldType::Sint64),
        ];
        let fields: Vec<Vec<u8>> = kinds
            .iter()
            .map(|(kind, _)| field(&format!("f{kind}"), *kind, *kind, ""))
            .collect();
        let all = file(
            "all.proto",
            "",
            &[],
            &[message("All", &fields, &[], &[])],
            &[],
        );
        let schema = Schema::from_exe(&exe(&[all]));
        let read: Vec<FieldType> = schema
            .message("All")
            .unwrap()
            .fields
            .iter()
            .map(|field| field.kind)
            .collect();
        let expected: Vec<FieldType> = kinds.iter().map(|(_, kind)| *kind).collect();
        assert_eq!(read, expected);
    }

    #[test]
    fn field_types_know_their_scalar_wire_type() {
        use FieldType as T;
        for kind in [
            T::Int64,
            T::Uint64,
            T::Int32,
            T::Bool,
            T::Uint32,
            T::Enum,
            T::Sint32,
            T::Sint64,
        ] {
            assert_eq!(kind.scalar_wire(), Some(WireType::Varint), "{kind:?}");
        }
        for kind in [T::Double, T::Fixed64, T::Sfixed64] {
            assert_eq!(kind.scalar_wire(), Some(WireType::I64), "{kind:?}");
        }
        for kind in [T::Float, T::Fixed32, T::Sfixed32] {
            assert_eq!(kind.scalar_wire(), Some(WireType::I32), "{kind:?}");
        }
        for kind in [T::String, T::Group, T::Message, T::Bytes] {
            assert_eq!(kind.scalar_wire(), None, "{kind:?}");
        }
    }

    #[test]
    fn a_file_with_an_unknown_field_type_is_left_out() {
        for kind in [0, 19] {
            let bad = file(
                "bad.proto",
                "",
                &[],
                &[message("Bad", &[field("x", 1, kind, "")], &[], &[])],
                &[],
            );
            let schema = Schema::from_exe(&exe(&[bad, video_file()]));
            assert_eq!(names(&schema), ["acevo/video.proto"], "type {kind}");
        }
    }

    #[test]
    fn a_file_with_a_field_number_out_of_range_is_left_out() {
        for number in [0, 536_870_912, u64::MAX] {
            let bad = file(
                "bad.proto",
                "",
                &[],
                &[message("Bad", &[field("x", number, INT32, "")], &[], &[])],
                &[],
            );
            assert_eq!(
                Schema::from_exe(&exe(&[bad])).file_count(),
                0,
                "number {number}"
            );
        }
        let highest = file(
            "okay.proto",
            "",
            &[],
            &[message(
                "Ok",
                &[field("x", 536_870_911, INT32, "")],
                &[],
                &[],
            )],
            &[],
        );
        let schema = Schema::from_exe(&exe(&[highest]));
        assert_eq!(schema.message("Ok").unwrap().fields[0].number, 536_870_911);
    }

    #[test]
    fn a_file_whose_fields_do_not_parse_is_left_out() {
        let mut broken_message = string(1, "Broken");
        broken_message.extend([0x13, 0x14]);
        let mut bad = string(1, "bad.proto");
        bad.extend(len(4, &broken_message));
        let schema = Schema::from_exe(&exe(&[bad, video_file()]));
        assert_eq!(names(&schema), ["acevo/video.proto"]);
    }

    #[test]
    fn a_broken_enum_or_field_or_value_leaves_the_file_out() {
        let broken = [0x0a, 0x05, b'x'];
        let mut value_broken = string(1, "E");
        value_broken.extend(len(2, &broken));
        let cases = [
            file("bad.proto", "", &[], &[], &[broken.to_vec()]),
            file(
                "bad.proto",
                "",
                &[],
                &[message("M", &[broken.to_vec()], &[], &[])],
                &[],
            ),
            file(
                "bad.proto",
                "",
                &[],
                &[message("M", &[], &[broken.to_vec()], &[])],
                &[],
            ),
            file(
                "bad.proto",
                "",
                &[],
                &[message("M", &[], &[], &[broken.to_vec()])],
                &[],
            ),
            file("bad.proto", "", &[], &[], &[value_broken]),
        ];
        for (index, bad) in cases.into_iter().enumerate() {
            assert_eq!(
                Schema::from_exe(&exe(&[bad])).file_count(),
                0,
                "case {index}"
            );
        }
    }

    #[test]
    fn a_name_that_is_not_utf8_leaves_the_file_out() {
        let bad_name = [0x0a, 0x02, 0xff, 0xfe];
        let mut value = bad_name.to_vec();
        value.extend(varint(2, 1));
        let mut enum_with_bad_value = string(1, "E");
        enum_with_bad_value.extend(len(2, &value));
        let cases = [
            file("bad.proto", "", &[], &[bad_name.to_vec()], &[]),
            file("bad.proto", "", &[], &[], &[bad_name.to_vec()]),
            file(
                "bad.proto",
                "",
                &[],
                &[message("M", &[bad_name.to_vec()], &[], &[])],
                &[],
            ),
            file("bad.proto", "", &[], &[], &[enum_with_bad_value]),
            [string(1, "bad.proto"), vec![0x12, 0x01, 0xff]].concat(),
            [string(1, "bad.proto"), vec![0x1a, 0x01, 0xff]].concat(),
        ];
        for (index, bad) in cases.into_iter().enumerate() {
            assert_eq!(
                Schema::from_exe(&exe(&[bad])).file_count(),
                0,
                "case {index}"
            );
        }
        let mut field_with_bad_type_name = field("x", 1, MESSAGE, "");
        field_with_bad_type_name.extend([0x32, 0x01, 0xff]);
        let bad = file(
            "bad.proto",
            "",
            &[],
            &[message("M", &[field_with_bad_type_name], &[], &[])],
            &[],
        );
        assert_eq!(Schema::from_exe(&exe(&[bad])).file_count(), 0);
    }

    #[test]
    fn fields_of_the_wrong_wire_type_are_skipped() {
        let mut odd_field = varint(1, 5);
        odd_field.extend(field("real", 7, BOOL, ""));
        odd_field.extend(len(3, &[1]));
        odd_field.extend(len(4, &[1]));
        odd_field.extend(len(5, &[1]));
        odd_field.extend(varint(6, 1));
        let mut odd_message = varint(1, 3);
        odd_message.extend(string(1, "Odd"));
        odd_message.extend(varint(2, 1));
        odd_message.extend(varint(3, 1));
        odd_message.extend(varint(4, 1));
        odd_message.extend(len(2, &odd_field));
        let mut odd_enum = varint(1, 3);
        odd_enum.extend(string(1, "OddEnum"));
        odd_enum.extend(varint(2, 1));
        let mut odd_value = varint(1, 4);
        odd_value.extend(string(1, "V"));
        odd_value.extend(len(2, &[1]));
        odd_value.extend(varint(2, 9));
        odd_enum.extend(len(2, &odd_value));
        let mut odd_file = string(1, "odd.proto");
        odd_file.extend(len(4, &odd_message));
        odd_file.extend(varint(2, 1));
        odd_file.extend(varint(3, 1));
        odd_file.extend(varint(4, 1));
        odd_file.extend(varint(5, 1));
        odd_file.extend(len(5, &odd_enum));
        odd_file.extend(len(8, b"\x08\x01"));
        let schema = Schema::from_exe(&exe(&[odd_file]));
        assert_eq!(names(&schema), ["odd.proto"]);
        assert_eq!(schema.files()[0].package, "");
        let odd = schema.message("Odd").unwrap();
        assert_eq!(
            odd.fields,
            [Field {
                name: "real".to_owned(),
                number: 7,
                repeated: false,
                kind: FieldType::Bool,
                type_name: String::new()
            }]
        );
        let odd_enum = schema.enum_type(".OddEnum").unwrap();
        assert_eq!(
            odd_enum.values,
            [EnumValue {
                name: "V".to_owned(),
                number: 9
            }]
        );
    }

    /// A file of its own that a cut running too far would swallow, renaming the file before it.
    fn later_file() -> Vec<u8> {
        [string(1, "zzz.proto"), string(2, "z")].concat()
    }

    #[test]
    fn a_later_name_inside_the_cut_leaves_the_file_out() {
        let mut overrun = file("one.proto", "", &[], &[message("One", &[], &[], &[])], &[]);
        overrun.extend(later_file());
        let schema = Schema::from_exe(&exe(&[overrun]));
        assert_eq!(names(&schema), ["zzz.proto"]);
        assert!(schema.message("One").is_err());
    }

    #[test]
    fn the_cut_stops_at_a_field_number_past_twelve_or_zero() {
        for junk in [vec![0x68, 0x01], vec![0x00, 0x08, 0x01], vec![0x6a, 0x00]] {
            let mut bytes = b"\x00".to_vec();
            bytes.extend(video_file());
            bytes.extend(&junk);
            bytes.extend(later_file());
            let schema = Schema::from_exe(&bytes);
            assert_eq!(
                names(&schema),
                ["acevo/video.proto", "zzz.proto"],
                "{junk:?}"
            );
        }
    }

    #[test]
    fn the_cut_takes_field_twelve() {
        let mut bytes = video_file();
        bytes.extend(varint(12, 1));
        bytes.extend(string(12, "proto3"));
        bytes.extend(later_file());
        assert_eq!(names(&Schema::from_exe(&bytes)), ["zzz.proto"]);
    }

    #[test]
    fn the_cut_stops_at_wire_types_other_than_varint_and_length() {
        for wire in [1_u8, 3, 4, 5, 6, 7] {
            let mut bytes = video_file();
            bytes.push(0x08 | wire);
            bytes.extend(later_file());
            assert_eq!(
                names(&Schema::from_exe(&bytes)),
                ["acevo/video.proto", "zzz.proto"],
                "wire {wire}"
            );
        }
    }

    #[test]
    fn the_cut_stops_where_a_varint_or_a_length_runs_past_the_end() {
        for tail in [
            vec![0x08],
            vec![0x08, 0x80],
            vec![0x22, 0x05, 0x00],
            vec![0x22],
            vec![0x88],
        ] {
            let mut bytes = video_file();
            bytes.extend(&tail);
            assert_eq!(
                names(&Schema::from_exe(&bytes)),
                ["acevo/video.proto"],
                "{tail:?}"
            );
        }
        let mut long = video_file();
        long.push(0x08);
        long.extend([0x80; 10]);
        long.push(0x00);
        assert_eq!(names(&Schema::from_exe(&long)), ["acevo/video.proto"]);
        let mut huge = video_file();
        huge.push(0x22);
        huge.extend([0xff; 9]);
        huge.push(0x01);
        assert_eq!(names(&Schema::from_exe(&huge)), ["acevo/video.proto"]);
    }

    #[test]
    fn the_cut_reads_varint_fields_to_their_end() {
        let mut bytes = video_file();
        bytes.extend(varint(10, 300));
        bytes.extend(later_file());
        assert_eq!(names(&Schema::from_exe(&bytes)), ["zzz.proto"]);
    }

    #[test]
    fn the_same_file_found_twice_counts_once_and_the_first_wins() {
        let first = file(
            "same.proto",
            "",
            &[],
            &[message("First", &[], &[], &[])],
            &[],
        );
        let second = file(
            "same.proto",
            "",
            &[],
            &[message("Second", &[], &[], &[])],
            &[],
        );
        let schema = Schema::from_exe(&exe(&[first, second]));
        assert_eq!(schema.file_count(), 1);
        assert!(schema.message("First").is_ok());
        assert!(schema.message("Second").is_err());
    }

    #[test]
    fn the_same_symbol_in_two_files_keeps_the_first() {
        let first = file(
            "one.proto",
            "p",
            &[],
            &[message("M", &[field("a", 1, INT32, "")], &[], &[])],
            &[enumeration("E", &[("A", 0)])],
        );
        let second = file(
            "two.proto",
            "p",
            &[],
            &[message("M", &[field("b", 1, INT32, "")], &[], &[])],
            &[enumeration("E", &[("B", 0)])],
        );
        let schema = Schema::from_exe(&exe(&[first, second]));
        assert_eq!(schema.file_count(), 2);
        assert_eq!(schema.message("p.M").unwrap().fields[0].name, "a");
        assert_eq!(schema.enum_type(".p.E").unwrap().values[0].name, "A");
    }

    #[test]
    fn a_name_needs_three_to_a_hundred_and_twenty_characters_before_dot_proto() {
        for (base, found) in [(2, false), (3, true), (120, true), (121, false)] {
            let name = format!("{}.proto", "n".repeat(base));
            let schema = Schema::from_exe(&exe(&[file(&name, "p", &[], &[], &[])]));
            assert_eq!(schema.file_count(), usize::from(found), "{base} characters");
        }
    }

    #[test]
    fn a_name_must_be_printable() {
        for bad in ['\u{1f}', '\u{7f}'] {
            let name = format!("ab{bad}c.proto");
            let schema = Schema::from_exe(&exe(&[file(&name, "p", &[], &[], &[])]));
            assert_eq!(schema.file_count(), 0, "{bad:?}");
        }
        let edges = format!("{}{}c.proto", ' ', '~');
        let schema = Schema::from_exe(&exe(&[file(&edges, "p", &[], &[], &[])]));
        assert_eq!(schema.file_count(), 1);
    }

    #[test]
    fn the_name_must_be_followed_by_a_field_two_to_six() {
        for (next, found) in [
            (0x12, true),
            (0x1a, true),
            (0x22, true),
            (0x2a, true),
            (0x32, true),
            (0x3a, false),
            (0x10, false),
        ] {
            let mut bytes = string(1, "abc.proto");
            bytes.extend([next, 0x00]);
            let schema = Schema::from_exe(&exe(&[bytes]));
            assert_eq!(schema.file_count(), usize::from(found), "{next:#x}");
        }
        let schema = Schema::from_exe(&string(1, "abc.proto"));
        assert_eq!(schema.file_count(), 0);
    }

    #[test]
    fn the_length_byte_must_name_the_whole_name() {
        let mut short = vec![0x0a, 0x05];
        short.extend(b"abc.proto\x12\x00");
        let mut zero = vec![0x0a, 0x00];
        zero.extend(b"abc.proto\x12\x00");
        let mut high = vec![0x0a, 0x89];
        high.extend(b"abc.proto\x12\x00");
        let mut overlong = vec![0x0a, 0x7f];
        overlong.extend(b"abc.proto\x12\x00");
        for (index, bytes) in [short, zero, high, overlong].into_iter().enumerate() {
            assert_eq!(
                Schema::from_exe(&exe(&[bytes])).file_count(),
                0,
                "case {index}"
            );
        }
    }

    #[test]
    fn finds_a_descriptor_right_after_a_newline_byte() {
        let name = format!("{}.proto", "long_name_".repeat(4));
        let mut bytes = vec![0x0a];
        bytes.extend(file(&name, "p", &[], &[], &[]));
        assert_eq!(Schema::from_exe(&bytes).file_count(), 1);
    }

    #[test]
    fn a_name_at_the_very_end_of_the_exe_is_not_a_descriptor() {
        let mut bytes = vec![0x0a, 0x09];
        bytes.extend(b"abc.proto");
        assert_eq!(Schema::from_exe(&bytes).file_count(), 0);
        let mut clipped = vec![0x0a, 0x20];
        clipped.extend(b"abc.proto\x12");
        assert_eq!(Schema::from_exe(&clipped).file_count(), 0);
    }

    fn nested_chain(depth: usize) -> Vec<u8> {
        let mut inner = message(&format!("Level{depth}"), &[], &[], &[]);
        for level in (1..depth).rev() {
            inner = message(&format!("Level{level}"), &[], &[inner], &[]);
        }
        inner
    }

    #[test]
    fn messages_may_nest_a_hundred_deep_and_no_deeper() {
        let deep = Schema::from_exe(&exe(&[file(
            "deep.proto",
            "",
            &[],
            &[nested_chain(MAX_DEPTH)],
            &[],
        )]));
        assert_eq!(deep.file_count(), 1);
        assert!(deep.message("Level100").is_ok());
        let deeper = Schema::from_exe(&exe(&[file(
            "deep.proto",
            "",
            &[],
            &[nested_chain(MAX_DEPTH + 1)],
            &[],
        )]));
        assert_eq!(deeper.file_count(), 0);
    }
}

//! Gives a DLL the name and the version Windows shows in its properties, under
//! Details. A build script calls it, so it is in nothing a player gets.
//!
//! The linker takes them in the form of a `.res` file. Windows' `rc.exe` makes
//! such files too, but lies in a folder no build tool finds by itself, so the
//! few hundred bytes are put together here, by what Microsoft documents as
//! `RESOURCEHEADER` and `VS_VERSIONINFO`.

#[cfg(test)]
mod tests;

use std::io;
use std::num::TryFromIntError;
use std::path::Path;

/// What Windows shows of a DLL.
#[derive(Clone, Copy, Debug)]
pub struct Details<'a> {
    /// The name of its file.
    pub file: &'a str,
    /// What it is, in a few words.
    pub description: &'a str,
    /// Its version, three numbers and any mark behind them.
    pub version: &'a str,
}

/// Why a DLL cannot get its details.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0:?} does not begin with three numbers of up to 65535, which Windows wants")]
    Version(String),
    #[error("the details are too long for Windows, {0}")]
    TooLong(#[from] TryFromIntError),
    #[error("the details could not be written, {0}")]
    Write(#[from] io::Error),
}

/// Writes the details into this folder and answers the line that has cargo
/// hand them to the linker.
pub fn write(details: &Details<'_>, folder: &Path) -> Result<String, Error> {
    let file = folder.join("details.res");
    std::fs::write(&file, resource(details)?)?;
    Ok(format!("cargo::rustc-link-arg-cdylib={}", file.display()))
}

/// American English, the language Windows falls back to for any other.
const LANGUAGE: u16 = 0x0409;

/// The kind of resource a version is, `RT_VERSION`.
const VERSION: u16 = 16;

/// The bytes of a `.res` file with these details, which begins with an empty
/// resource to tell it from the kind of Windows 3.
fn resource(details: &Details<'_>) -> Result<Vec<u8>, Error> {
    let words = [
        ("FileDescription", details.description),
        ("FileVersion", details.version),
        ("OriginalFilename", details.file),
        ("ProductName", "ACEvoPerf"),
        ("ProductVersion", details.version),
    ];
    let words: Vec<_> = words
        .iter()
        .map(|(key, value)| block(key, &Value::Text(value), &[]))
        .collect::<Result<_, _>>()?;
    // the language and, as 1200, that the words are UTF-16
    let words = block("040904b0", &Value::None, &words)?;
    let words = block("StringFileInfo", &Value::None, &[words])?;
    let language = [LANGUAGE, 1200].map(u16::to_le_bytes);
    let language = block("Translation", &Value::Bytes(language.as_flattened()), &[])?;
    let language = block("VarFileInfo", &Value::None, &[language])?;
    let numbers = numbers(details.version)?;
    let version = block(
        "VS_VERSION_INFO",
        &Value::Bytes(&numbers),
        &[words, language],
    )?;
    // 0x30 is what every resource has said since Windows stopped reading it
    Ok([
        entry(0, 0, 0, 0, &[])?,
        entry(VERSION, 1, 0x30, LANGUAGE, &version)?,
    ]
    .concat())
}

/// One resource behind the header that says what it is.
fn entry(kind: u16, name: u16, flags: u16, language: u16, data: &[u8]) -> Result<Vec<u8>, Error> {
    let header = 32_u32;
    // a number in place of a name has this word in front
    let number = u16::MAX;
    let mut bytes = Vec::new();
    bytes.extend(u32::try_from(data.len())?.to_le_bytes());
    bytes.extend(header.to_le_bytes());
    for word in [number, kind, number, name, 0, 0, flags, language] {
        bytes.extend(word.to_le_bytes());
    }
    // a version of its own and a note, which it has none of
    bytes.extend([0; 8]);
    bytes.extend(data);
    Ok(bytes)
}

/// The `VS_FIXEDFILEINFO` of a version, the one part in numbers.
fn numbers(version: &str) -> Result<Vec<u8>, Error> {
    let plain = version.split(['-', ' ']).next().unwrap_or_default();
    let parts: Option<Vec<u16>> = plain.split('.').map(|part| part.parse().ok()).collect();
    let Some(Ok([major, minor, patch])) = parts.map(<[u16; 3]>::try_from) else {
        return Err(Error::Version(version.to_owned()));
    };
    // VS_FF_PRERELEASE
    let marks = if plain == version { 0 } else { 2 };
    let version = [minor, major, 0, patch];
    let mut bytes = Vec::new();
    // what every such block begins with, and the version of its form
    bytes.extend(0xFEEF_04BD_u32.to_le_bytes());
    bytes.extend(0x0001_0000_u32.to_le_bytes());
    // the file's and the product's
    for word in [version, version].as_flattened() {
        bytes.extend(word.to_le_bytes());
    }
    // which marks count and which it has, that it is for Windows, and a DLL,
    // and then no kind of DLL and no date
    for number in [0x3F, marks, 0x0004_0004, 2, 0, 0, 0_u32] {
        bytes.extend(number.to_le_bytes());
    }
    Ok(bytes)
}

/// What a block holds beside the blocks inside it.
enum Value<'a> {
    None,
    Text(&'a str),
    Bytes(&'a [u8]),
}

/// One block of a version, its length, that of its value, whether it is text,
/// its key, its value and the blocks inside it. The value and each block inside
/// begin at a multiple of four bytes.
fn block(key: &str, value: &Value<'_>, inside: &[Vec<u8>]) -> Result<Vec<u8>, Error> {
    let (length, is_text, value) = match *value {
        Value::None => (0, 1, Vec::new()),
        Value::Text(text) => (text.encode_utf16().count() + 1, 1, wide(text)),
        Value::Bytes(bytes) => (bytes.len(), 0, bytes.to_vec()),
    };
    let mut bytes = Vec::new();
    for word in [0, u16::try_from(length)?, is_text] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.extend(wide(key));
    for part in [value].iter().chain(inside) {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        bytes.extend(part);
    }
    let length = u16::try_from(bytes.len())?;
    if let Some(front) = bytes.first_chunk_mut() {
        *front = length.to_le_bytes();
    }
    Ok(bytes)
}

/// A text as Windows keeps it, with a zero at its end.
fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

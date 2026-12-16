//! A cooked texture's header, the `TextureMetadata` protobuf the package
//! keeps as `<name>.texture` beside the `<name>.texturemips` tiles, printed
//! as the old `texture_mips.py show` printed it, then the tiles each mip
//! takes in the game's 64 KB tile pool.

use std::io::{self, Write};

use thiserror::Error;

use crate::wire::{self, RawField, Value, WireError, WireType};

/// The header's fields as `texture_mips.py` named them.
const FIELD_NAMES: [(u32, &str); 10] = [
    (1, "width"),
    (2, "height"),
    (3, "mipLevels"),
    (4, "format"),
    (6, "depthOrArraySize"),
    (7, "isCubemap"),
    (8, "isVolume"),
    (10, "sourceImages"),
    (11, "conversionSettings"),
    (12, "tilingInfo"),
];

/// The fields of `tilingInfo`.
const TILING_NAMES: [(u32, &str); 7] = [
    (1, "tileWidthInTexels"),
    (2, "tileHeightInTexels"),
    (3, "tileDepthInTexels"),
    (4, "tileOffsetForSubresource"),
    (5, "tileCountForSubresource"),
    (6, "legacyTileRowPitch"),
    (7, "rowPitchForTile"),
];

const MIP_LEVELS: u32 = 3;
const TILING: u32 = 12;
const TILE_OFFSETS: u32 = 4;
const TILE_COUNTS: u32 = 5;

/// A tile of the game's tile pool, in KB.
const TILE_KB: u64 = 64;

/// What the tile lines need from the header.
#[derive(Default)]
struct Tiles {
    mip_levels: u64,
    offsets: Vec<u64>,
    counts: Vec<u64>,
}

/// Why a texture header could not be shown.
#[derive(Debug, Error)]
pub enum TextureError {
    #[error("the header is not one this tool can read, {0}")]
    Wire(#[from] WireError),
    #[error("could not write the output, {0}")]
    Output(#[from] io::Error),
}

/// Prints the header's fields, its tiling expanded, and the tiles each
/// subresource takes.
pub fn show(header: &[u8], out: &mut dyn Write) -> Result<(), TextureError> {
    let mut text = Vec::new();
    let mut tiles = Tiles::default();
    for field in wire::fields(header)? {
        let label = label(&FIELD_NAMES, field.number);
        if let Value::Varint(value) = field.value {
            writeln!(text, "  {label:18} = {value}")?;
            if field.number == MIP_LEVELS {
                tiles.mip_levels = value;
            }
            continue;
        }
        let bytes = value_bytes(&field);
        writeln!(text, "  {label:18} = <{} bytes>", bytes.len())?;
        if field.number == TILING {
            tiling(bytes, &mut tiles, &mut text)?;
        }
    }
    tile_lines(&tiles, &mut text)?;
    out.write_all(&text)?;
    Ok(())
}

/// Prints the tiling's fields, a list for every one that is not a single
/// number, and keeps the tile offsets and counts.
fn tiling(bytes: &[u8], tiles: &mut Tiles, text: &mut Vec<u8>) -> Result<(), TextureError> {
    for field in wire::fields(bytes)? {
        let label = label(&TILING_NAMES, field.number);
        if let Value::Varint(value) = field.value {
            writeln!(text, "      {label:26} = {value}")?;
            continue;
        }
        let values = wire::packed(value_bytes(&field), WireType::Varint)?;
        let listed: Vec<String> = values.iter().map(u64::to_string).collect();
        writeln!(text, "      {label:26} = [{}]", listed.join(", "))?;
        if field.number == TILE_OFFSETS {
            tiles.offsets = values;
        } else if field.number == TILE_COUNTS {
            tiles.counts = values;
        }
    }
    Ok(())
}

/// The tiles each subresource takes, mip by mip of each array slice, as
/// D3D12 numbers subresources.
fn tile_lines(tiles: &Tiles, text: &mut Vec<u8>) -> Result<(), TextureError> {
    if tiles.counts.is_empty() {
        return Ok(());
    }
    writeln!(text)?;
    writeln!(text, "  tiles in the {TILE_KB} KB tile pool")?;
    for (index, (count, offset)) in (0_u64..).zip(tiles.counts.iter().zip(&tiles.offsets)) {
        let mip = index.checked_rem(tiles.mip_levels).unwrap_or(index);
        let slice = index.checked_div(tiles.mip_levels).unwrap_or_default();
        let size = megabytes(*count);
        writeln!(
            text,
            "      mip {mip} slice {slice}: {count} tiles from tile {offset}, {size}"
        )?;
    }
    let total = tiles
        .counts
        .iter()
        .fold(0_u64, |sum, count| sum.saturating_add(*count));
    writeln!(text, "      all: {total} tiles, {}", megabytes(total))?;
    Ok(())
}

/// Tiles in MB to a tenth, rounded down.
fn megabytes(tiles: u64) -> String {
    let tenths = tiles.saturating_mul(TILE_KB).saturating_mul(10) / 1024;
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

fn label(names: &[(u32, &str)], number: u32) -> String {
    names
        .iter()
        .find(|(known, _)| *known == number)
        .map_or_else(|| format!("field{number}"), |(_, name)| (*name).to_owned())
}

/// The bytes a field's value took, which for a fixed size number are its
/// four or eight bytes as stored.
fn value_bytes<'a>(field: &RawField<'a>) -> &'a [u8] {
    let size = match field.value {
        Value::Len(bytes) => return bytes,
        Value::Varint(_) => 0,
        Value::I32(_) => 4,
        Value::I64(_) => 8,
    };
    field
        .encoded
        .get(field.encoded.len().saturating_sub(size)..)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Value, write_field, write_varint};

    fn field(number: u32, value: Value<'_>) -> Vec<u8> {
        let mut out = Vec::new();
        write_field(number, &value, &mut out);
        out
    }

    fn packed(values: &[u64]) -> Vec<u8> {
        let mut out = Vec::new();
        for &value in values {
            write_varint(value, &mut out);
        }
        out
    }

    fn shown(header: &[u8]) -> String {
        let mut out = Vec::new();
        show(header, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    /// A 512 by 256 texture of three mips laid out as the game cooks one.
    fn header() -> Vec<u8> {
        let tiling = [
            field(1, Value::Varint(128)),
            field(2, Value::Varint(128)),
            field(4, Value::Len(&packed(&[0, 8, 10]))),
            field(5, Value::Len(&packed(&[8, 2, 1]))),
            field(7, Value::Len(&packed(&[512; 11]))),
        ]
        .concat();
        [
            field(1, Value::Varint(512)),
            field(2, Value::Varint(256)),
            field(3, Value::Varint(3)),
            field(4, Value::Varint(71)),
            field(10, Value::Len(b"src")),
            field(12, Value::Len(&tiling)),
        ]
        .concat()
    }

    #[test]
    fn show_prints_each_field_then_the_tiling_then_the_tiles_by_mip() {
        assert_eq!(
            shown(&header()),
            "  width              = 512\n\
             \x20 height             = 256\n\
             \x20 mipLevels          = 3\n\
             \x20 format             = 71\n\
             \x20 sourceImages       = <3 bytes>\n\
             \x20 tilingInfo         = <40 bytes>\n\
             \x20     tileWidthInTexels          = 128\n\
             \x20     tileHeightInTexels         = 128\n\
             \x20     tileOffsetForSubresource   = [0, 8, 10]\n\
             \x20     tileCountForSubresource    = [8, 2, 1]\n\
             \x20     rowPitchForTile            = [512, 512, 512, 512, 512, 512, 512, 512, 512, 512, 512]\n\
             \n\
             \x20 tiles in the 64 KB tile pool\n\
             \x20     mip 0 slice 0: 8 tiles from tile 0, 0.5 MB\n\
             \x20     mip 1 slice 0: 2 tiles from tile 8, 0.1 MB\n\
             \x20     mip 2 slice 0: 1 tiles from tile 10, 0.0 MB\n\
             \x20     all: 11 tiles, 0.6 MB\n"
        );
    }

    #[test]
    fn a_field_the_tool_does_not_name_shows_its_number() {
        let header = [field(5, Value::Varint(1)), field(9, Value::Len(&[1, 2]))].concat();
        assert_eq!(
            shown(&header),
            "  field5             = 1\n  field9             = <2 bytes>\n"
        );
        let tiling = field(9, Value::Varint(4));
        assert_eq!(
            shown(&field(12, Value::Len(&tiling))),
            "  tilingInfo         = <2 bytes>\n      field9                     = 4\n"
        );
    }

    #[test]
    fn fixed_size_values_show_their_byte_count_and_read_as_varints_in_the_tiling() {
        let header = [
            field(6, Value::I32(1)),
            field(7, Value::I64(1)),
            field(12, Value::Len(&field(3, Value::I32(0x0201)))),
        ]
        .concat();
        assert_eq!(
            shown(&header),
            "  depthOrArraySize   = <4 bytes>\n\
             \x20 isCubemap          = <8 bytes>\n\
             \x20 tilingInfo         = <5 bytes>\n\
             \x20     tileDepthInTexels          = [1, 2, 0, 0]\n"
        );
    }

    #[test]
    fn a_cube_map_names_each_face_by_its_slice() {
        let tiling = [
            field(4, Value::Len(&packed(&[0, 4, 5, 9]))),
            field(5, Value::Len(&packed(&[4, 1, 4, 1]))),
        ]
        .concat();
        let header = [field(3, Value::Varint(2)), field(12, Value::Len(&tiling))].concat();
        let text = shown(&header);
        assert!(text.contains("      mip 0 slice 0: 4 tiles from tile 0, 0.2 MB\n"));
        assert!(text.contains("      mip 1 slice 0: 1 tiles from tile 4, 0.0 MB\n"));
        assert!(text.contains("      mip 0 slice 1: 4 tiles from tile 5, 0.2 MB\n"));
        assert!(text.contains("      mip 1 slice 1: 1 tiles from tile 9, 0.0 MB\n"));
        assert!(text.ends_with("      all: 10 tiles, 0.6 MB\n"));
    }

    #[test]
    fn with_no_mip_count_each_subresource_counts_as_its_own_mip() {
        let tiling = [
            field(4, Value::Len(&packed(&[0, 16]))),
            field(5, Value::Len(&packed(&[16, 32]))),
        ]
        .concat();
        let text = shown(&field(12, Value::Len(&tiling)));
        assert!(text.contains("      mip 0 slice 0: 16 tiles from tile 0, 1.0 MB\n"));
        assert!(text.contains("      mip 1 slice 0: 32 tiles from tile 16, 2.0 MB\n"));
        assert!(text.ends_with("      all: 48 tiles, 3.0 MB\n"));
    }

    #[test]
    fn a_header_without_tile_counts_has_no_tile_lines() {
        let text = shown(&field(1, Value::Varint(4)));
        assert_eq!(text, "  width              = 4\n");
    }

    #[test]
    fn a_header_that_does_not_parse_fails() {
        let mut out = Vec::new();
        assert!(matches!(
            show(&[0x0a, 0x05], &mut out),
            Err(TextureError::Wire(_))
        ));
        let bad_tiling = field(12, Value::Len(&field(4, Value::Len(&[0x80]))));
        assert!(matches!(
            show(&bad_tiling, &mut out),
            Err(TextureError::Wire(_))
        ));
        assert!(matches!(
            show(&field(12, Value::Len(&[0x0a, 0x05])), &mut out),
            Err(TextureError::Wire(_))
        ));
    }
}

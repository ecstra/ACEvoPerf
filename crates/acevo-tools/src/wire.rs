//! The protobuf wire format, read and written by hand.

use thiserror::Error;

/// The most bytes a varint may take, enough for 64 bits.
pub const MAX_VARINT_BYTES: usize = 10;

/// The deepest messages may nest inside each other, the limit protobuf's own parsers use.
pub const MAX_DEPTH: usize = 100;

/// The highest field number protobuf allows.
pub const MAX_FIELD_NUMBER: u32 = (1 << 29) - 1;

/// Errors from reading protobuf wire data.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum WireError {
    #[error("the data ends inside a varint at byte {0}")]
    VarintEnd(usize),
    #[error("the varint at byte {0} is longer than 10 bytes")]
    VarintTooLong(usize),
    #[error("field number {number} at byte {at} is out of range")]
    FieldNumber { number: u64, at: usize },
    #[error("field {number} at byte {at} is a group, which is not supported")]
    Group { number: u32, at: usize },
    #[error("unknown wire type {wire} at byte {at}")]
    UnknownWireType { wire: u8, at: usize },
    #[error("field {number} needs {needed} bytes at byte {at} but only {left} remain")]
    Truncated {
        number: u32,
        at: usize,
        needed: u64,
        left: usize,
    },
    #[error("packed data of {len} bytes does not split into values of {size} bytes")]
    PackedLength { len: usize, size: usize },
    #[error("length delimited values cannot be packed")]
    NotPackable,
}

/// How a field's value is laid out after its tag. Groups are not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireType {
    /// Wire type 0, a varint.
    Varint,
    /// Wire type 1, eight bytes little endian.
    I64,
    /// Wire type 2, a varint length and that many bytes.
    Len,
    /// Wire type 5, four bytes little endian.
    I32,
}

impl WireType {
    /// The three bits that stand for this wire type in a tag.
    pub fn bits(self) -> u8 {
        match self {
            Self::Varint => 0,
            Self::I64 => 1,
            Self::Len => 2,
            Self::I32 => 5,
        }
    }
}

/// One field's value as it sits on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value<'a> {
    Varint(u64),
    I64(u64),
    Len(&'a [u8]),
    I32(u32),
}

impl Value<'_> {
    pub fn wire_type(&self) -> WireType {
        match self {
            Self::Varint(_) => WireType::Varint,
            Self::I64(_) => WireType::I64,
            Self::Len(_) => WireType::Len,
            Self::I32(_) => WireType::I32,
        }
    }

    /// The value as a number, the fixed ones zero extended. A length delimited value has none.
    pub fn number(&self) -> Option<u64> {
        match *self {
            Self::Varint(value) | Self::I64(value) => Some(value),
            Self::I32(value) => Some(u64::from(value)),
            Self::Len(_) => None,
        }
    }
}

/// One field of a message, with the exact bytes it took, tag included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawField<'a> {
    pub number: u32,
    pub value: Value<'a>,
    pub encoded: &'a [u8],
}

/// Reads the varint at `at` and returns it with the index of the byte after it.
///
/// A tenth byte's bits past the 64th are dropped, as protobuf's parsers do.
pub fn read_varint(data: &[u8], at: usize) -> Result<(u64, usize), WireError> {
    let rest = data.get(at..).unwrap_or_default();
    let mut value = 0_u64;
    for (index, byte) in rest.iter().take(MAX_VARINT_BYTES).enumerate() {
        value |= u64::from(byte & 0x7f) << (7 * index);
        if byte & 0x80 == 0 {
            return Ok((value, at + index + 1));
        }
    }
    if rest.len() >= MAX_VARINT_BYTES {
        Err(WireError::VarintTooLong(at))
    } else {
        Err(WireError::VarintEnd(at))
    }
}

/// Appends `value` as a varint.
pub fn write_varint(mut value: u64, out: &mut Vec<u8>) {
    // A u64 takes at most ten bytes, so the loop returns before its bound runs out.
    for _ in 0..MAX_VARINT_BYTES {
        let [low, ..] = value.to_le_bytes();
        value >>= 7;
        if value == 0 {
            out.push(low);
            return;
        }
        out.push(low | 0x80);
    }
}

/// Maps a signed number to an unsigned one so small negatives stay short, as sint fields do.
pub fn zigzag_encode(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)).cast_unsigned()
}

/// Undoes [`zigzag_encode`].
pub fn zigzag_decode(value: u64) -> i64 {
    (value >> 1).cast_signed() ^ (value & 1).cast_signed().wrapping_neg()
}

/// Reads the tag at `at` and returns its field number, its wire type and the index after it.
pub fn read_tag(data: &[u8], at: usize) -> Result<(u32, WireType, usize), WireError> {
    let (key, after) = read_varint(data, at)?;
    let number = match u32::try_from(key >> 3) {
        Ok(number) if (1..=MAX_FIELD_NUMBER).contains(&number) => number,
        Ok(_) | Err(_) => {
            return Err(WireError::FieldNumber {
                number: key >> 3,
                at,
            });
        }
    };
    let wire = match key & 7 {
        0 => WireType::Varint,
        1 => WireType::I64,
        2 => WireType::Len,
        5 => WireType::I32,
        3 | 4 => return Err(WireError::Group { number, at }),
        other => {
            let [wire, ..] = other.to_le_bytes();
            return Err(WireError::UnknownWireType { wire, at });
        }
    };
    Ok((number, wire, after))
}

/// Appends the tag for field `number` of wire type `wire`.
pub fn write_tag(number: u32, wire: WireType, out: &mut Vec<u8>) {
    // The shift leaves the low three bits free, so adding the wire type is the
    // same as or-ing it in.
    write_varint((u64::from(number) << 3) + u64::from(wire.bits()), out);
}

/// Appends field `number` holding `value`, tag included.
pub fn write_field(number: u32, value: &Value<'_>, out: &mut Vec<u8>) {
    write_tag(number, value.wire_type(), out);
    match *value {
        Value::Varint(value) => write_varint(value, out),
        Value::I64(value) => out.extend_from_slice(&value.to_le_bytes()),
        Value::Len(bytes) => {
            write_varint(bytes.len() as u64, out);
            out.extend_from_slice(bytes);
        }
        Value::I32(value) => out.extend_from_slice(&value.to_le_bytes()),
    }
}

/// Reads the field at `at`, tag and value. The next field starts `encoded.len()` bytes later.
pub fn read_field(data: &[u8], at: usize) -> Result<RawField<'_>, WireError> {
    let (number, wire, after) = read_tag(data, at)?;
    let (value, end) = match wire {
        WireType::Varint => {
            let (value, end) = read_varint(data, after)?;
            (Value::Varint(value), end)
        }
        WireType::I64 => {
            let bytes = fixed::<8>(data, after, number)?;
            (Value::I64(u64::from_le_bytes(*bytes)), after + 8)
        }
        WireType::Len => {
            let (len, start) = read_varint(data, after)?;
            let bytes = take(data, start, len, number)?;
            (Value::Len(bytes), start + bytes.len())
        }
        WireType::I32 => {
            let bytes = fixed::<4>(data, after, number)?;
            (Value::I32(u32::from_le_bytes(*bytes)), after + 4)
        }
    };
    let encoded = take(data, at, (end - at) as u64, number)?;
    Ok(RawField {
        number,
        value,
        encoded,
    })
}

/// Splits a message into its fields in wire order, each with the exact bytes it took.
pub fn fields(data: &[u8]) -> Result<Vec<RawField<'_>>, WireError> {
    let mut found = Vec::new();
    let mut at = 0;
    // Each field takes at least two bytes, so a message holds fewer fields
    // than it has bytes and the bound never cuts a good read short.
    for _ in 0..data.len() {
        if at >= data.len() {
            break;
        }
        let field = read_field(data, at)?;
        at += field.encoded.len();
        found.push(field);
    }
    Ok(found)
}

/// The low 32 bits, which is how protobuf reads a 32 bit field from a varint.
pub fn low32(value: u64) -> u32 {
    let [a, b, c, d, ..] = value.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// Decodes a packed run of numbers of wire type `wire`, the fixed ones zero extended.
pub fn packed(data: &[u8], wire: WireType) -> Result<Vec<u64>, WireError> {
    match wire {
        WireType::Varint => {
            let mut values = Vec::new();
            let mut at = 0;
            // Each varint takes at least one byte, so a run holds no more
            // values than bytes.
            for _ in 0..data.len() {
                if at >= data.len() {
                    break;
                }
                let (value, next) = read_varint(data, at)?;
                values.push(value);
                at = next;
            }
            Ok(values)
        }
        WireType::I64 => {
            let (chunks, rest) = data.as_chunks::<8>();
            whole(rest, data.len(), 8)?;
            Ok(chunks
                .iter()
                .map(|chunk| u64::from_le_bytes(*chunk))
                .collect())
        }
        WireType::I32 => {
            let (chunks, rest) = data.as_chunks::<4>();
            whole(rest, data.len(), 4)?;
            Ok(chunks
                .iter()
                .map(|chunk| u64::from(u32::from_le_bytes(*chunk)))
                .collect())
        }
        WireType::Len => Err(WireError::NotPackable),
    }
}

fn whole(rest: &[u8], len: usize, size: usize) -> Result<(), WireError> {
    if rest.is_empty() {
        Ok(())
    } else {
        Err(WireError::PackedLength { len, size })
    }
}

fn take(data: &[u8], at: usize, len: u64, number: u32) -> Result<&[u8], WireError> {
    let rest = data.get(at..).unwrap_or_default();
    let truncated = WireError::Truncated {
        number,
        at,
        needed: len,
        left: rest.len(),
    };
    match usize::try_from(len) {
        Ok(len) => rest.get(..len).ok_or(truncated),
        Err(_) => Err(truncated),
    }
}

fn fixed<const N: usize>(data: &[u8], at: usize, number: u32) -> Result<&[u8; N], WireError> {
    let rest = data.get(at..).unwrap_or_default();
    rest.first_chunk::<N>().ok_or(WireError::Truncated {
        number,
        at,
        needed: N as u64,
        left: rest.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(bytes: &[u8]) -> Result<(u64, usize), WireError> {
        read_varint(bytes, 0)
    }

    fn encoded(value: u64) -> Vec<u8> {
        let mut out = Vec::new();
        write_varint(value, &mut out);
        out
    }

    #[test]
    fn reads_varints_of_one_and_more_bytes() {
        assert_eq!(varint(&[0x00]), Ok((0, 1)));
        assert_eq!(varint(&[0x01]), Ok((1, 1)));
        assert_eq!(varint(&[0x7f]), Ok((127, 1)));
        assert_eq!(varint(&[0x80, 0x01]), Ok((128, 2)));
        assert_eq!(varint(&[0xac, 0x02, 0x55]), Ok((300, 2)));
        assert_eq!(read_varint(&[0xff, 0x96, 0x01, 0x00], 1), Ok((150, 3)));
    }

    #[test]
    fn reads_a_ten_byte_varint_and_drops_bits_past_sixty_four() {
        let mut max = vec![0xff; 9];
        max.push(0x01);
        assert_eq!(varint(&max), Ok((u64::MAX, 10)));
        let mut high = vec![0x80; 9];
        high.push(0x7f);
        assert_eq!(varint(&high), Ok((1 << 63, 10)));
    }

    #[test]
    fn rejects_a_varint_longer_than_ten_bytes() {
        assert_eq!(varint(&[0xff; 10]), Err(WireError::VarintTooLong(0)));
        let mut long = vec![0x80; 10];
        long.push(0x00);
        assert_eq!(
            read_varint(&[[0x05].as_slice(), &long].concat(), 1),
            Err(WireError::VarintTooLong(1))
        );
    }

    #[test]
    fn reports_a_varint_cut_off_by_the_end() {
        assert_eq!(varint(&[]), Err(WireError::VarintEnd(0)));
        assert_eq!(varint(&[0x80]), Err(WireError::VarintEnd(0)));
        assert_eq!(varint(&[0xff; 9]), Err(WireError::VarintEnd(0)));
        assert_eq!(read_varint(&[0x01], 1), Err(WireError::VarintEnd(1)));
        assert_eq!(read_varint(&[0x01], 5), Err(WireError::VarintEnd(5)));
    }

    #[test]
    fn writes_varints() {
        assert_eq!(encoded(0), [0x00]);
        assert_eq!(encoded(1), [0x01]);
        assert_eq!(encoded(127), [0x7f]);
        assert_eq!(encoded(128), [0x80, 0x01]);
        assert_eq!(encoded(255), [0xff, 0x01]);
        assert_eq!(encoded(300), [0xac, 0x02]);
        assert_eq!(encoded(16_384), [0x80, 0x80, 0x01]);
        let mut max = vec![0xff; 9];
        max.push(0x01);
        assert_eq!(encoded(u64::MAX), max);
    }

    #[test]
    fn varints_round_trip() {
        for value in [0, 1, 127, 128, 300, 1 << 35, (1 << 63) + 5, u64::MAX] {
            let bytes = encoded(value);
            assert_eq!(varint(&bytes), Ok((value, bytes.len())));
        }
    }

    #[test]
    fn zigzag_maps_signed_to_unsigned() {
        let pairs: [(i64, u64); 8] = [
            (0, 0),
            (-1, 1),
            (1, 2),
            (-2, 3),
            (2_147_483_647, 4_294_967_294),
            (-2_147_483_648, 4_294_967_295),
            (i64::MAX, u64::MAX - 1),
            (i64::MIN, u64::MAX),
        ];
        for (signed, unsigned) in pairs {
            assert_eq!(zigzag_encode(signed), unsigned, "encode {signed}");
            assert_eq!(zigzag_decode(unsigned), signed, "decode {unsigned}");
        }
    }

    #[test]
    fn reads_tags_of_each_wire_type() {
        assert_eq!(read_tag(&[0x08], 0), Ok((1, WireType::Varint, 1)));
        assert_eq!(read_tag(&[0x11], 0), Ok((2, WireType::I64, 1)));
        assert_eq!(read_tag(&[0x1a], 0), Ok((3, WireType::Len, 1)));
        assert_eq!(read_tag(&[0x25], 0), Ok((4, WireType::I32, 1)));
        assert_eq!(read_tag(&[0x00, 0x85, 0x01], 1), Ok((16, WireType::I32, 3)));
    }

    #[test]
    fn reads_the_highest_field_number() {
        assert_eq!(
            read_tag(&[0xf8, 0xff, 0xff, 0xff, 0x0f], 0),
            Ok((536_870_911, WireType::Varint, 5))
        );
    }

    #[test]
    fn rejects_field_numbers_out_of_range() {
        assert_eq!(
            read_tag(&[0x00], 0),
            Err(WireError::FieldNumber { number: 0, at: 0 })
        );
        assert_eq!(
            read_tag(&[0x02], 0),
            Err(WireError::FieldNumber { number: 0, at: 0 })
        );
        assert_eq!(
            read_tag(&[0x80, 0x80, 0x80, 0x80, 0x10], 0),
            Err(WireError::FieldNumber {
                number: 536_870_912,
                at: 0
            })
        );
        assert_eq!(
            read_tag(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01], 0),
            Err(WireError::FieldNumber {
                number: 1 << 32,
                at: 0
            })
        );
    }

    #[test]
    fn rejects_groups_and_unknown_wire_types() {
        assert_eq!(
            read_tag(&[0x0b], 0),
            Err(WireError::Group { number: 1, at: 0 })
        );
        assert_eq!(
            read_tag(&[0x01, 0x14], 1),
            Err(WireError::Group { number: 2, at: 1 })
        );
        assert_eq!(
            read_tag(&[0x0e], 0),
            Err(WireError::UnknownWireType { wire: 6, at: 0 })
        );
        assert_eq!(
            read_tag(&[0x0f], 0),
            Err(WireError::UnknownWireType { wire: 7, at: 0 })
        );
        assert_eq!(read_tag(&[0x80], 0), Err(WireError::VarintEnd(0)));
    }

    #[test]
    fn writes_tags() {
        let mut out = Vec::new();
        write_tag(1, WireType::Varint, &mut out);
        write_tag(1, WireType::I64, &mut out);
        write_tag(2, WireType::Len, &mut out);
        write_tag(16, WireType::I32, &mut out);
        assert_eq!(out, [0x08, 0x09, 0x12, 0x85, 0x01]);
    }

    #[test]
    fn writes_fields_of_each_wire_type() {
        let mut out = Vec::new();
        write_field(1, &Value::Varint(300), &mut out);
        assert_eq!(out, [0x08, 0xac, 0x02]);
        out.clear();
        write_field(2, &Value::I64(0x0102_0304_0506_0708), &mut out);
        assert_eq!(out, [0x11, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01]);
        out.clear();
        write_field(3, &Value::Len(b"abc"), &mut out);
        assert_eq!(out, [0x1a, 0x03, b'a', b'b', b'c']);
        out.clear();
        write_field(4, &Value::I32(0x0102_0304), &mut out);
        assert_eq!(out, [0x25, 0x04, 0x03, 0x02, 0x01]);
        out.clear();
        write_field(5, &Value::Len(&[]), &mut out);
        assert_eq!(out, [0x2a, 0x00]);
        out.clear();
        write_field(6, &Value::Len(&[7; 200]), &mut out);
        assert_eq!(out.get(..3), Some([0x32, 0xc8, 0x01].as_slice()));
        assert_eq!(out.len(), 203);
    }

    #[test]
    fn values_know_their_wire_type_and_number() {
        assert_eq!(Value::Varint(5).wire_type(), WireType::Varint);
        assert_eq!(Value::I64(5).wire_type(), WireType::I64);
        assert_eq!(Value::Len(b"x").wire_type(), WireType::Len);
        assert_eq!(Value::I32(5).wire_type(), WireType::I32);
        assert_eq!(Value::Varint(5).number(), Some(5));
        assert_eq!(Value::I64(6).number(), Some(6));
        assert_eq!(Value::I32(7).number(), Some(7));
        assert_eq!(Value::Len(b"x").number(), None);
    }

    #[test]
    fn splits_a_message_into_fields_with_their_exact_bytes() {
        let data = [
            0x08, 0x96, 0x01, // 1: 150
            0x11, 1, 0, 0, 0, 0, 0, 0, 0x80, // 2: fixed64
            0x1a, 0x02, b'h', b'i', // 3: "hi"
            0x25, 0x00, 0x00, 0x80, 0x3f, // 4: fixed32 1.0f
            0x08, 0x80, 0x00, // 1: 0 written in two bytes
        ];
        let fields = fields(&data).unwrap();
        assert_eq!(fields.len(), 5);
        assert_eq!(
            fields[0],
            RawField {
                number: 1,
                value: Value::Varint(150),
                encoded: &data[0..3]
            }
        );
        assert_eq!(
            fields[1],
            RawField {
                number: 2,
                value: Value::I64(0x8000_0000_0000_0001),
                encoded: &data[3..12]
            }
        );
        assert_eq!(
            fields[2],
            RawField {
                number: 3,
                value: Value::Len(b"hi"),
                encoded: &data[12..16]
            }
        );
        assert_eq!(
            fields[3],
            RawField {
                number: 4,
                value: Value::I32(0x3f80_0000),
                encoded: &data[16..21]
            }
        );
        assert_eq!(
            fields[4],
            RawField {
                number: 1,
                value: Value::Varint(0),
                encoded: &data[21..24]
            }
        );
        let rejoined: Vec<u8> = fields
            .iter()
            .flat_map(|field| field.encoded.iter().copied())
            .collect();
        assert_eq!(rejoined, data);
    }

    #[test]
    fn an_empty_message_has_no_fields() {
        assert_eq!(fields(&[]), Ok(Vec::new()));
    }

    #[test]
    fn a_length_may_end_exactly_at_the_end() {
        let data = [0x0a, 0x00, 0x12, 0x01, 0x07];
        let fields = fields(&data).unwrap();
        assert_eq!(fields[0].value, Value::Len(&[]));
        assert_eq!(fields[1].value, Value::Len(&[0x07]));
        assert_eq!(fields[1].encoded, &data[2..]);
    }

    #[test]
    fn reports_fields_cut_off_by_the_end() {
        assert_eq!(
            fields(&[0x08, 0x01, 0x12, 0x03, b'a', b'b']),
            Err(WireError::Truncated {
                number: 2,
                at: 4,
                needed: 3,
                left: 2
            })
        );
        assert_eq!(
            fields(&[0x25, 1, 2, 3]),
            Err(WireError::Truncated {
                number: 4,
                at: 1,
                needed: 4,
                left: 3
            })
        );
        assert_eq!(
            fields(&[0x11, 1, 2, 3, 4, 5, 6, 7]),
            Err(WireError::Truncated {
                number: 2,
                at: 1,
                needed: 8,
                left: 7
            })
        );
        assert_eq!(fields(&[0x08]), Err(WireError::VarintEnd(1)));
        assert_eq!(fields(&[0x0a]), Err(WireError::VarintEnd(1)));
        let mut huge = vec![0x0a];
        huge.extend([0xff; 9]);
        huge.push(0x01);
        assert_eq!(
            fields(&huge),
            Err(WireError::Truncated {
                number: 1,
                at: 11,
                needed: u64::MAX,
                left: 0
            })
        );
    }

    #[test]
    fn rejects_groups_inside_a_message() {
        assert_eq!(
            fields(&[0x08, 0x01, 0x13, 0x14]),
            Err(WireError::Group { number: 2, at: 2 })
        );
    }

    #[test]
    fn written_fields_read_back_as_written() {
        let mut out = Vec::new();
        write_field(7, &Value::Varint(u64::MAX), &mut out);
        write_field(8, &Value::I32(9), &mut out);
        write_field(536_870_911, &Value::Len(b"z"), &mut out);
        write_field(9, &Value::I64(10), &mut out);
        let fields = fields(&out).unwrap();
        let read: Vec<(u32, Value<'_>)> = fields
            .iter()
            .map(|field| (field.number, field.value))
            .collect();
        assert_eq!(
            read,
            [
                (7, Value::Varint(u64::MAX)),
                (8, Value::I32(9)),
                (536_870_911, Value::Len(b"z")),
                (9, Value::I64(10))
            ]
        );
    }

    #[test]
    fn reads_one_field_at_an_offset() {
        let data = [0x08, 0x01, 0x12, 0x02, b'o', b'k', 0x08];
        let field = read_field(&data, 2).unwrap();
        assert_eq!(
            field,
            RawField {
                number: 2,
                value: Value::Len(b"ok"),
                encoded: &data[2..6]
            }
        );
        assert_eq!(read_field(&data, 6), Err(WireError::VarintEnd(7)));
        assert_eq!(read_field(&data, 7), Err(WireError::VarintEnd(7)));
    }

    #[test]
    fn takes_the_low_32_bits() {
        assert_eq!(low32(0x1234_5678_9abc_def0), 0x9abc_def0);
        assert_eq!(low32(u64::MAX), u32::MAX);
        assert_eq!(low32(7), 7);
    }

    #[test]
    fn decodes_packed_varints() {
        assert_eq!(
            packed(&[0x01, 0xac, 0x02, 0x00], WireType::Varint),
            Ok(vec![1, 300, 0])
        );
        assert_eq!(packed(&[], WireType::Varint), Ok(Vec::new()));
        assert_eq!(
            packed(&[0x01, 0x80], WireType::Varint),
            Err(WireError::VarintEnd(1))
        );
    }

    #[test]
    fn decodes_packed_fixed_values() {
        assert_eq!(
            packed(&[1, 0, 0, 0, 0, 0, 0, 0x80], WireType::I32),
            Ok(vec![1, 0x8000_0000])
        );
        assert_eq!(
            packed(
                &[1, 0, 0, 0, 0, 0, 0, 0x80, 2, 0, 0, 0, 0, 0, 0, 0],
                WireType::I64
            ),
            Ok(vec![0x8000_0000_0000_0001, 2])
        );
        assert_eq!(packed(&[], WireType::I32), Ok(Vec::new()));
        assert_eq!(
            packed(&[1, 0, 0, 0, 2], WireType::I32),
            Err(WireError::PackedLength { len: 5, size: 4 })
        );
        assert_eq!(
            packed(&[1, 0, 0, 0], WireType::I64),
            Err(WireError::PackedLength { len: 4, size: 8 })
        );
    }

    #[test]
    fn length_delimited_values_are_never_packed() {
        assert_eq!(packed(&[0x01], WireType::Len), Err(WireError::NotPackable));
    }
}

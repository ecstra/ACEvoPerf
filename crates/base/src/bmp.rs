//! Pictures as Windows' own `.bmp` files, which any program opens and which
//! need no packing, so the game loses no time to it. The testbench writes
//! them and the tools read them.

/// The header of the file and of the picture, 14 and 40 bytes.
const HEADER: usize = 54;
/// The header of the picture alone, whose length names its kind.
const PICTURE_HEADER: u32 = 40;
/// Blue, green and red, a byte each.
pub const TEXEL: usize = 3;
const BITS: u16 = 24;

/// A picture, its rows from the top, each texel its blue, green and red.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub texels: Vec<u8>,
}

/// Why a file is no picture the tools read.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BmpError {
    #[error("it is no .bmp file")]
    NotBmp,
    #[error("it is not of 24 bits a texel, unpacked and from the bottom up")]
    OtherKind,
    #[error("it ends early")]
    Short,
    #[error("its texels do not match its size")]
    Size,
}

/// The bytes a row takes in the file, which fill up to four.
fn row_bytes(width: usize) -> Option<usize> {
    width.checked_mul(TEXEL)?.checked_next_multiple_of(4)
}

/// The whole file of a picture.
pub fn write(picture: &Picture) -> Result<Vec<u8>, BmpError> {
    let Picture {
        width,
        height,
        texels,
    } = picture;
    let texel_row = width.checked_mul(TEXEL).ok_or(BmpError::Size)?;
    if texel_row == 0 || texel_row.checked_mul(*height) != Some(texels.len()) {
        return Err(BmpError::Size);
    }
    let row = row_bytes(*width).ok_or(BmpError::Size)?;
    let body = row.checked_mul(*height).ok_or(BmpError::Size)?;
    let whole = body.checked_add(HEADER).ok_or(BmpError::Size)?;
    let word = |number: usize| u32::try_from(number).ok().ok_or(BmpError::Size);
    let mut file = Vec::with_capacity(whole);
    file.extend(b"BM");
    file.extend(word(whole)?.to_le_bytes());
    file.extend([0; 4]);
    file.extend(word(HEADER)?.to_le_bytes());
    file.extend(PICTURE_HEADER.to_le_bytes());
    file.extend(word(*width)?.to_le_bytes());
    file.extend(word(*height)?.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(BITS.to_le_bytes());
    file.resize(HEADER, 0);
    for line in texels.chunks(texel_row).rev() {
        file.extend(line);
        file.extend(std::iter::repeat_n(0, row.saturating_sub(texel_row)));
    }
    Ok(file)
}

/// Reads a file `write` wrote.
pub fn read(file: &[u8]) -> Result<Picture, BmpError> {
    if !file.starts_with(b"BM") {
        return Err(BmpError::NotBmp);
    }
    let (header, body) = file.split_at_checked(HEADER).ok_or(BmpError::Short)?;
    // the fields after the two letters, the length and four empty bytes, all but the last of four bytes each
    let field = |at: usize| {
        let bytes = header.get(at..)?.first_chunk::<4>()?;
        usize::try_from(i32::from_le_bytes(*bytes)).ok()
    };
    let kind = [
        field(10) == Some(HEADER),
        header.get(28..30) == Some(&BITS.to_le_bytes()[..]),
        field(30) == Some(0),
    ];
    let size = field(18).zip(field(22));
    let (Some((width, height)), [true, true, true]) = (size, kind) else {
        return Err(BmpError::OtherKind);
    };
    let rows = width
        .checked_mul(TEXEL)
        .filter(|&texel_row| texel_row > 0)
        .zip(row_bytes(width));
    let (texel_row, row) = rows.ok_or(BmpError::OtherKind)?;
    let needed = row.checked_mul(height).ok_or(BmpError::Size)?;
    let body = body.get(..needed).ok_or(BmpError::Short)?;
    let texels = body
        .chunks_exact(row)
        .rev()
        .flat_map(|line| line.iter().take(texel_row))
        .copied()
        .collect();
    Ok(Picture {
        width,
        height,
        texels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: usize, height: usize) -> Picture {
        let texels = (0..width * height * TEXEL)
            .map(|index| u8::try_from(index % 251).unwrap())
            .collect();
        Picture {
            width,
            height,
            texels,
        }
    }

    #[test]
    fn a_picture_of_any_width_comes_back_as_it_was() {
        for (width, height) in [(1, 1), (2, 3), (3, 2), (4, 1), (5, 7), (64, 40)] {
            let picture = picture(width, height);
            let file = write(&picture).unwrap();
            assert_eq!(read(&file), Ok(picture), "{width} by {height}");
        }
    }

    #[test]
    fn the_file_is_laid_out_as_windows_reads_it() {
        // two rows of one texel, the lower one first, each filled up to four bytes
        let picture = Picture {
            width: 1,
            height: 2,
            texels: vec![1, 2, 3, 4, 5, 6],
        };
        let file = write(&picture).unwrap();
        assert_eq!(file.len(), 62);
        assert_eq!(file[..2], *b"BM");
        assert_eq!(file[2..6], 62_u32.to_le_bytes());
        assert_eq!(file[10..14], 54_u32.to_le_bytes());
        assert_eq!(file[14..18], 40_u32.to_le_bytes());
        assert_eq!(file[18..22], 1_u32.to_le_bytes());
        assert_eq!(file[22..26], 2_u32.to_le_bytes());
        assert_eq!(file[26..28], 1_u16.to_le_bytes());
        assert_eq!(file[28..30], 24_u16.to_le_bytes());
        assert_eq!(file[54..], [4, 5, 6, 0, 1, 2, 3, 0]);
    }

    #[test]
    fn a_picture_whose_texels_do_not_match_its_size_is_not_written() {
        for (width, height, texels) in [(2, 2, 11), (2, 2, 13), (0, 0, 0), (0, 4, 0)] {
            let picture = Picture {
                width,
                height,
                texels: vec![0; texels],
            };
            assert_eq!(write(&picture), Err(BmpError::Size), "{width} by {height}");
        }
    }

    #[test]
    fn what_is_no_such_file_is_refused() {
        let file = write(&picture(5, 4)).unwrap();
        assert_eq!(read(b""), Err(BmpError::NotBmp));
        assert_eq!(read(b"PNG and more"), Err(BmpError::NotBmp));
        assert_eq!(read(&file[..20]), Err(BmpError::Short));
        assert_eq!(read(&file[..file.len() - 1]), Err(BmpError::Short));
        let mut other = file.clone();
        other[28] = 32;
        assert_eq!(read(&other), Err(BmpError::OtherKind));
        // a height below zero says the rows run from the top
        let mut upside_down = file.clone();
        upside_down[22..26].copy_from_slice(&(-4_i32).to_le_bytes());
        assert_eq!(read(&upside_down), Err(BmpError::OtherKind));
        let mut packed = file.clone();
        packed[30] = 1;
        assert_eq!(read(&packed), Err(BmpError::OtherKind));
        let mut empty = file;
        empty[18..22].copy_from_slice(&[0; 4]);
        assert_eq!(read(&empty), Err(BmpError::OtherKind));
    }
}

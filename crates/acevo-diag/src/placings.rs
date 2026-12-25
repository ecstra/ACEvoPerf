//! A row for each texture a loading thread placed, to see what makes the
//! graphics driver slow at it (BUG-034).

use std::time::Duration;

use acevo_hook::tile_placing::Placed;

/// The file's name and its header.
pub const FILE: (&str, &str) = (
    "acevo_placings.csv",
    "end_counter,tiles,stretches,regions,took_ms,longest_ms,parts\n",
);

/// The row for a texture that was placed by the time `counter` says. A part
/// is its tiles and how long it took in milliseconds.
pub fn row(counter: i64, placed: &Placed) -> String {
    let ms = |took: Duration| took.as_secs_f64() * 1_000.0;
    let took = placed.parts.iter().map(|part| part.took).sum();
    let longest = placed.parts.iter().map(|part| part.took).max();
    let parts: Vec<_> = placed
        .parts
        .iter()
        .map(|part| format!("{}:{:.3}", part.tiles, ms(part.took)))
        .collect();
    format!(
        "{counter},{},{},{},{:.3},{:.3},{}\n",
        placed.tiles,
        placed.stretches,
        placed.regions,
        ms(took),
        ms(longest.unwrap_or_default()),
        parts.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use acevo_hook::tile_placing::Part;

    use super::*;

    #[test]
    fn a_row_has_the_texture_s_tiles_and_each_of_its_parts() {
        let placed = Placed {
            tiles: 84,
            stretches: 84,
            regions: 3,
            parts: vec![
                Part {
                    tiles: 32,
                    took: Duration::from_micros(94),
                },
                Part {
                    tiles: 52,
                    took: Duration::from_micros(12_346),
                },
            ],
        };
        let row = row(4_225, &placed);
        assert_eq!(row, "4225,84,84,3,12.440,12.346,32:0.094 52:12.346\n");
        assert_eq!(FILE.1.split(',').count(), row.split(',').count());
    }
}

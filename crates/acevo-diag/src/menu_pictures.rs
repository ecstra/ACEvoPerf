//! The menu's pictures as `acevo_menu_pictures.csv` rows, to see which of them
//! outlive the page that showed them and who still holds them.

use acevo_core::log::WallClock;
use acevo_hook::menu_pictures::MenuPictures;

/// The menu's pictures' file and its first line.
pub const MENU_PICTURES: (&str, &str) = (
    "acevo_menu_pictures.csv",
    "counter,time,waiting,handed,handed_tiles,thumbnails,numbered,named,unused,unused_bytes\n",
);

/// One row of `acevo_menu_pictures.csv`, with the engine's own counts empty
/// where the engine is not the one the mod knows.
pub fn menu_pictures_row(counter: i64, at: WallClock, pictures: &MenuPictures) -> String {
    let engine = pictures.engine.map_or(",,,".to_owned(), |engine| {
        format!(
            "{},{},{},{}",
            engine.numbered, engine.named, engine.unused, engine.unused_bytes
        )
    });
    format!(
        "{counter},{:02}:{:02}:{:02}.{:03},{},{},{},{},{engine}\n",
        at.hour,
        at.minute,
        at.second,
        at.millis,
        pictures.waiting,
        pictures.handed,
        pictures.handed_tiles,
        pictures.thumbnails,
    )
}

#[cfg(test)]
mod tests {
    use acevo_hook::menu_pictures::EnginePictures;

    use super::*;

    const AT: WallClock = WallClock {
        hour: 22,
        minute: 41,
        second: 7,
        millis: 25,
    };

    #[test]
    fn a_row_has_a_value_for_every_column_in_its_order() {
        let pictures = MenuPictures {
            waiting: 12,
            handed: 280,
            handed_tiles: 4_490,
            thumbnails: 278,
            engine: Some(EnginePictures {
                numbered: 310,
                named: 295,
                unused: 7,
                unused_bytes: 7_340_032,
            }),
        };
        let row = menu_pictures_row(12_345, AT, &pictures);
        assert_eq!(
            row,
            "12345,22:41:07.025,12,280,4490,278,310,295,7,7340032\n"
        );
        assert_eq!(row.split(',').count(), MENU_PICTURES.1.split(',').count());
    }

    #[test]
    fn an_unknown_engine_leaves_its_columns_empty() {
        let pictures = MenuPictures {
            waiting: 0,
            handed: 10,
            handed_tiles: 571,
            thumbnails: 1,
            engine: None,
        };
        let row = menu_pictures_row(1, AT, &pictures);
        assert_eq!(row, "1,22:41:07.025,0,10,571,1,,,,\n");
        assert_eq!(row.split(',').count(), MENU_PICTURES.1.split(',').count());
    }
}

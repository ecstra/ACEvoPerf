//! How many pictures the game's store of car pictures has, read along the
//! way the game itself takes to it.

use acevo_sys::game::layout;

use crate::process::{read_pointer, read_words};

/// The pictures in the store that hangs on the client, the object that holds
/// the platform object. Nothing where the way there does not read as the
/// game's, whose menu's object starts with a pointer to `table`.
pub(super) fn held(client: usize, table: usize) -> Option<u64> {
    let parts = read_pointer(client.checked_add(layout::CLIENT_PARTS)?)?;
    let menu = read_pointer(parts.checked_add(layout::PARTS_MENU)?)?;
    if read_pointer(menu)? != table {
        return None;
    }
    let holder = read_pointer(menu.checked_add(layout::MENU_HOLDER)?)?;
    let interface = read_pointer(holder)?;
    let [pictures] = read_words(interface.checked_add(layout::CAR_PICTURES)?)?;
    Some(pictures)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: usize = 0x7FF7_34BC_6F00;

    /// The client and all on the way to the interface object, laid out as
    /// the game's.
    struct Laid {
        client: Vec<usize>,
        parts: Vec<usize>,
        menu: Vec<usize>,
        holder: Vec<usize>,
        interface: Vec<usize>,
    }

    impl Laid {
        fn new(pictures: usize) -> Laid {
            let object = |at: usize, value: usize| {
                let mut words = vec![0; at / 8 + 1];
                words[at / 8] = value;
                words
            };
            let interface = object(layout::CAR_PICTURES, pictures);
            let holder = object(0, interface.as_ptr().addr());
            let mut menu = object(layout::MENU_HOLDER, holder.as_ptr().addr());
            menu[0] = TABLE;
            let parts = object(layout::PARTS_MENU, menu.as_ptr().addr());
            let client = object(layout::CLIENT_PARTS, parts.as_ptr().addr());
            Laid {
                client,
                parts,
                menu,
                holder,
                interface,
            }
        }

        fn held(&self) -> Option<u64> {
            held(self.client.as_ptr().addr(), TABLE)
        }
    }

    #[test]
    fn the_store_is_counted_along_the_game_s_own_way() {
        for pictures in [0, 1, 278] {
            assert_eq!(
                Laid::new(pictures).held(),
                Some(u64::try_from(pictures).unwrap())
            );
        }
    }

    #[test]
    fn a_menu_of_another_kind_is_left_alone() {
        let mut laid = Laid::new(278);
        laid.menu[0] = TABLE + 8;
        assert_eq!(laid.held(), None);
    }

    #[test]
    fn a_way_that_ends_early_gives_nothing() {
        type Break = fn(&mut Laid);
        let breaks: [Break; 4] = [
            |laid| laid.client[layout::CLIENT_PARTS / 8] = 0,
            |laid| laid.parts[layout::PARTS_MENU / 8] = 0,
            |laid| laid.menu[layout::MENU_HOLDER / 8] = 0,
            |laid| laid.holder[0] = 0,
        ];
        for (index, cut) in breaks.into_iter().enumerate() {
            let mut laid = Laid::new(278);
            cut(&mut laid);
            assert_eq!(laid.held(), None, "cut {index}");
            assert_eq!(laid.interface.last(), Some(&278));
        }
        assert_eq!(held(0, TABLE), None);
        assert_eq!(held(usize::MAX, TABLE), None);
    }
}

//! Where the game makes a texture from the description beside its data.

use base::game_build::Version;
use engine::patch::Thunk;

/// Every texture of the game's files goes through one function. It gets the
/// texture's name and its description, a message of `Renderer.proto`, makes
/// the texture as large as that says and has its levels loaded.
pub struct Places {
    /// The function, with room for the texture into `rcx`, what names it into
    /// `rdx`, the description into `r8`, and four values more. It answers the
    /// texture.
    pub make: Thunk,
    /// Its reading of the name.
    pub name: (usize, &'static [u8]),
    /// Its reading of whether the texture is one of tiles, and of where those
    /// lie in the file.
    pub tiles: (usize, &'static [u8]),
    /// Its reading of the sizes.
    pub sizes: (usize, &'static [u8]),
    /// The copying of the lists of tiles, one after the other, and of one.
    pub lists: (usize, &'static [u8]),
    pub list: (usize, &'static [u8]),
    /// What kind of picture it is, a volume, a cube or an array.
    pub kind: (usize, &'static [u8]),
}

// how the game keeps a name and a description

/// In what names a texture, its path. The letters lie in place where the
/// room is no more than `NAME_IN_PLACE`, and else a pointer to them does.
pub const NAME: usize = 0x10;
pub const NAME_LENGTH: usize = NAME + 0x10;
pub const NAME_ROOM: usize = NAME + 0x18;
pub const NAME_IN_PLACE: usize = 7;

/// A description, and in it the pointer to where its tiles lie, nought
/// where the file has none.
pub const DESCRIPTION_BYTES: usize = 0x48;
pub const TILES: usize = 0x20;
pub const WIDTH: usize = 0x28;
pub const HEIGHT: usize = 0x2C;
pub const LEVELS: usize = 0x30;
pub const FORMAT: usize = 0x34;
/// How many pictures it has, or how deep it is.
pub const PICTURES: usize = 0x38;
/// Whether it is a cube, a volume and one of tiles, a byte each.
pub const IS_CUBE: usize = 0x3C;
pub const IS_VOLUME: usize = 0x3D;
pub const IS_TILED: usize = 0x3E;

/// Where the tiles lie, and in it three lists of whole numbers. For each
/// level the first tile in the file, for each level how many it has, and
/// for each tile of the file how long a row of it is.
pub const TILES_BYTES: usize = 0x68;
pub const FIRST_TILES: usize = 0x10;
pub const TILE_COUNTS: usize = 0x28;
pub const TILE_ROWS: usize = 0x40;

/// In a list, how many numbers it has and the pointer to them.
pub const LIST_LENGTH: usize = 0x00;
pub const LIST_NUMBERS: usize = 0x08;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }
}

static V0_10_2: Places = Places {
    make: Thunk {
        at: 0x15_1F8B,
        jump: [0xE9, 0x80, 0x15, 0xD4, 0x01],
        function: 0x1E9_3510,
        bytes: &[
            0x40, 0x55, // push rbp
            0x53, // push rbx
            0x56, // push rsi
            0x57, // push rdi
            0x41, 0x54, // push r12
            0x41, 0x55, // push r13
            0x41, 0x56, // push r14
            0x41, 0x57, // push r15
            0x48, 0x8D, 0xAC, 0x24, 0xC8, 0xFE, 0xFF, 0xFF, // lea rbp,[rsp-138h]
            0x48, 0x81, 0xEC, 0x38, 0x02, 0x00, 0x00, // sub rsp,238h
        ],
    },
    name: (
        0x1E9_3618,
        &[
            0x48, 0x8D, 0x5A, 0x10, // lea rbx,[rdx+10h]
            0x4C, 0x3B, 0xF3, // cmp r14,rbx
            0x74, 0x19, // je
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0x48, 0x83, 0x7B, 0x18, 0x07, // cmp qword ptr [rbx+18h],7
            0x76, 0x03, // jbe
            0x48, 0x8B, 0x13, // mov rdx,[rbx]
            0x4C, 0x8B, 0x43, 0x10, // mov r8,[rbx+10h]
        ],
    ),
    tiles: (
        0x1E9_3651,
        &[
            0x80, 0x7F, 0x3E, 0x00, // cmp byte ptr [rdi+3Eh],0
            0x0F, 0x84, 0x6F, 0x02, 0x00, 0x00, // je
            0x48, 0x8D, 0x85, 0xB0, 0x00, 0x00, 0x00, // lea rax,[rbp+0B0h]
            0x48, 0x89, 0x45, 0xC8, // mov [rbp-38h],rax
            0x48, 0x8B, 0x47, 0x20, // mov rax,[rdi+20h]
        ],
    ),
    sizes: (
        0x1E9_36A4,
        &[
            0x8B, 0x47, 0x34, // mov eax,[rdi+34h]
            0x89, 0x45, 0x94, // mov [rbp-6Ch],eax
            0x8B, 0x47, 0x30, // mov eax,[rdi+30h]
            0x89, 0x45, 0x8C, // mov [rbp-74h],eax
            0x80, 0x7F, 0x3D, 0x00, // cmp byte ptr [rdi+3Dh],0
            0x74, 0x0B, // je
            0xBB, 0x01, 0x00, 0x00, 0x00, // mov ebx,1
            0x44, 0x8B, 0x67, 0x38, // mov r12d,[rdi+38h]
            0xEB, 0x09, // jmp
            0x8B, 0x5F, 0x38, // mov ebx,[rdi+38h]
            0x41, 0xBC, 0x01, 0x00, 0x00, 0x00, // mov r12d,1
            0x8B, 0x47, 0x2C, // mov eax,[rdi+2Ch]
            0x89, 0x45, 0x90, // mov [rbp-70h],eax
            0x8B, 0x47, 0x28, // mov eax,[rdi+28h]
            0x89, 0x45, 0x80, // mov [rbp-80h],eax
        ],
    ),
    lists: (
        0x1E2_51EF,
        &[
            0x48, 0x83, 0xC2, 0x10, // add rdx,10h
            0x48, 0x83, 0xC1, 0x10, // add rcx,10h
            0xE8, 0x4B, 0xED, 0x1F, 0xFE, // call
            0x90, // nop
            0x33, 0xC0, // xor eax,eax
            0x89, 0x43, 0x20, // mov [rbx+20h],eax
            0x48, 0x8D, 0x55, 0x28, // lea rdx,[rbp+28h]
            0x48, 0x8D, 0x4B, 0x28, // lea rcx,[rbx+28h]
            0xE8, 0x38, 0xED, 0x1F, 0xFE, // call
            0x90, // nop
            0x33, 0xC0, // xor eax,eax
            0x89, 0x43, 0x38, // mov [rbx+38h],eax
            0x48, 0x8D, 0x55, 0x40, // lea rdx,[rbp+40h]
            0x48, 0x8D, 0x4B, 0x40, // lea rcx,[rbx+40h]
        ],
    ),
    list: (
        0x2E8_9609,
        &[
            0x8B, 0x12, // mov edx,[rdx]
            0x85, 0xD2, // test edx,edx
            0x74, 0x1D, // je
            0xE8, 0xDF, 0x70, 0x32, 0xFD, // call
            0x8B, 0x0F, // mov ecx,[rdi]
            0x01, 0x0B, // add [rbx],ecx
            0x4C, 0x63, 0x07, // movsxd r8,dword ptr [rdi]
            0x48, 0x8B, 0x57, 0x08, // mov rdx,[rdi+8]
            0x48, 0x8B, 0x4B, 0x08, // mov rcx,[rbx+8]
            0x49, 0xC1, 0xE0, 0x02, // shl r8,2
        ],
    ),
    kind: (
        0x1EA_5C30,
        &[
            0x80, 0x79, 0x3D, 0x00, // cmp byte ptr [rcx+3Dh],0
            0x74, 0x06, // je
            0xB8, 0x08, 0x00, 0x00, 0x00, // mov eax,8
            0xC3, // ret
            0x80, 0x79, 0x3C, 0x00, // cmp byte ptr [rcx+3Ch],0
            0x74, 0x06, // je
            0xB8, 0x09, 0x00, 0x00, 0x00, // mov eax,9
            0xC3, // ret
            0x33, 0xC0, // xor eax,eax
            0x83, 0x79, 0x38, 0x01, // cmp dword ptr [rcx+38h],1
        ],
    ),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thunk_goes_to_the_function() {
        for Places { make, .. } in Version::ALL.into_iter().filter_map(Places::of) {
            assert_eq!(make.goes_to(), Some(make.function));
        }
    }

    #[test]
    fn the_bytes_name_the_places_the_mod_reads() {
        for place in Version::ALL.into_iter().filter_map(Places::of) {
            let at = |(_, bytes): (usize, &[u8]), at: usize| usize::from(bytes[at]);
            assert_eq!(at(place.name, 3), NAME);
            assert_eq!(NAME + at(place.name, 15), NAME_ROOM);
            assert_eq!(at(place.name, 16), NAME_IN_PLACE);
            assert_eq!(NAME + at(place.name, 25), NAME_LENGTH);
            assert_eq!(at(place.tiles, 2), IS_TILED);
            assert_eq!(at(place.tiles, 24), TILES);
            assert_eq!(at(place.sizes, 2), FORMAT);
            assert_eq!(at(place.sizes, 8), LEVELS);
            assert_eq!(at(place.sizes, 14), IS_VOLUME);
            assert_eq!(at(place.sizes, 26), PICTURES);
            assert_eq!(at(place.sizes, 31), PICTURES);
            assert_eq!(at(place.sizes, 40), HEIGHT);
            assert_eq!(at(place.sizes, 46), WIDTH);
            assert_eq!(at(place.lists, 3), FIRST_TILES);
            assert_eq!(at(place.lists, 22), TILE_COUNTS);
            assert_eq!(at(place.lists, 41), TILE_ROWS);
            assert_eq!(at(place.list, 1), 0x12, "the length lies at the front");
            assert_eq!(at(place.list, 21), LIST_NUMBERS);
            assert_eq!(at(place.kind, 2), IS_VOLUME);
            assert_eq!(at(place.kind, 14), IS_CUBE);
            assert_eq!(at(place.kind, 28), PICTURES);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

//! Where the game decides how much of the clouds a frame draws, and where it
//! starts the fog anew.
//!
//! One function records the fog and the clouds of a frame. It draws a part of
//! the clouds, 64 to 144 of them by their quality, and all where it is told of
//! one of three things, that the renderer was changed, that it is the first
//! frame, or that the camera changed. For that it sets a count of whole
//! frames, 32, and starts at the first part. Where a frame draws all of the
//! clouds, the fog leaves out what it kept of the frames before.

use base::game_build::Version;
use engine::patch::CodeSpot;

pub struct Places {
    /// The three questions, with the object of the fog and the clouds in `rsi`
    /// and a pointer to the views in `r13`, `cmp byte ptr [rbp+1C90h],dil`,
    /// `jne`, `cmp byte ptr [rsi+4870h],dil`, `jne`, and then the camera's,
    /// `mov rax,[r13]`, `cmp byte ptr [rax+13Ch],dil` and `je` past what it
    /// does. The camera's two instructions give way.
    pub camera: CodeSpot,
    /// Whether the frame draws all of the clouds, `cmp dword ptr
    /// [rsi+4558h],1`, `jne` past starting the fog anew. The question gives
    /// way.
    pub fog: CodeSpot,
    /// The views right before, `mov rdx,[r13]` and `add rdx,100h`, which shows
    /// that they are still where they were.
    pub views: usize,
    pub views_bytes: [u8; 11],
    /// Where the view is told that the camera changed, `movzx ecx,byte ptr
    /// [rbx+2E0h]` and `mov [rax+13Ch],cl`.
    pub told: usize,
    pub told_bytes: [u8; 13],
    /// Where the height and the depth of the camera's place are read,
    /// `mov rcx,[r13]` and `vmovss xmm0,[rcx+108h]`.
    pub place: usize,
    pub place_bytes: [u8; 12],
    /// Where the way to the sun is read, `mov rax,[r13]` and
    /// `vmovss xmm11,[rax+118h]`, and the one to the moon,
    /// `vmovss xmm11,[rax+124h]`.
    pub sun: usize,
    pub sun_bytes: [u8; 12],
    pub moon: usize,
    pub moon_bytes: [u8; 8],
    /// Where a round of the clouds takes the weather, `mov eax,[rsi+4544h]`.
    pub weather: usize,
    pub weather_bytes: [u8; 6],
    /// Where the texture of the high clouds is taken, `mov rcx,[rsi+4790h]`
    /// and `test rcx,rcx`.
    pub high_clouds: usize,
    pub high_clouds_bytes: [u8; 10],
}

/// In the object of the fog and the clouds, the part that is due, a `u32`, how
/// many parts there are, a `u32`, the whole frames left, a `u32`, the weather,
/// an `f32`, and the texture of the high clouds, a pointer.
pub const CLOUDS_PART: usize = 0x4554;
pub const CLOUDS_PARTS: usize = 0x4558;
pub const CLOUDS_WHOLE_FRAMES: usize = 0x455C;
pub const CLOUDS_WEATHER: usize = 0x4544;
pub const CLOUDS_HIGH: usize = 0x4790;

/// In a view, the camera's place, the way to the sun and the one to the moon,
/// three `f32` each, and whether the camera changed with this frame, a byte.
pub const VIEW_PLACE: usize = 0x100;
pub const VIEW_SUN: usize = 0x118;
pub const VIEW_MOON: usize = 0x124;
pub const VIEW_CHANGED: usize = 0x13C;

impl Places {
    /// The places in this version, where the mod knows them.
    pub fn of(version: Version) -> Option<&'static Places> {
        match version {
            Version::V0_10_1 => None,
            Version::V0_10_2 => Some(&V0_10_2),
        }
    }

    /// Every run of bytes, as `Image::check` takes them.
    pub fn runs(&self) -> [(usize, &[u8]); 9] {
        [
            self.camera.place(),
            self.fog.place(),
            (self.views, &self.views_bytes),
            (self.told, &self.told_bytes),
            (self.place, &self.place_bytes),
            (self.sun, &self.sun_bytes),
            (self.moon, &self.moon_bytes),
            (self.weather, &self.weather_bytes),
            (self.high_clouds, &self.high_clouds_bytes),
        ]
    }
}

static V0_10_2: Places = Places {
    camera: CodeSpot {
        run: 0x221_F4B8,
        bytes: &[
            0x40, 0x38, 0xBD, 0x90, 0x1C, 0x00, 0x00, // cmp [rbp+1C90h],dil
            0x75, 0x16, // jne
            0x40, 0x38, 0xBE, 0x70, 0x48, 0x00, 0x00, // cmp [rsi+4870h],dil
            0x75, 0x0D, // jne
            0x49, 0x8B, 0x45, 0x00, // mov rax,[r13]
            0x40, 0x38, 0xB8, 0x3C, 0x01, 0x00, 0x00, // cmp [rax+13Ch],dil
            0x74, 0x10, // je
            0xC7, 0x86, 0x5C, 0x45, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, // mov [rsi+455Ch],20h
            0x89, 0xBE, 0x54, 0x45, 0x00, 0x00, // mov [rsi+4554h],edi
            0x8B, 0x86, 0x5C, 0x45, 0x00, 0x00, // mov eax,[rsi+455Ch]
        ],
        at: 18,
        len: 11,
    },
    fog: CodeSpot {
        run: 0x222_461A,
        bytes: &[
            0x83, 0xBE, 0x58, 0x45, 0x00, 0x00, 0x01, // cmp dword ptr [rsi+4558h],1
            0x75, 0x0F, // jne
            0xC7, 0x86, 0xCC, 0x02, 0x00, 0x00, 0x00, 0x00, 0x80, 0x3F, // mov [rsi+2CCh],1.0
            0xC4, 0xC1, 0x78, 0x28, 0xCE, // vmovaps xmm1,xmm14
            0x48, 0x63, 0x45, 0xC8, // movsxd rax,[rbp-38h]
        ],
        at: 0,
        len: 7,
    },
    views: 0x222_4520,
    views_bytes: [
        0x49, 0x8B, 0x55, 0x00, // mov rdx,[r13]
        0x48, 0x81, 0xC2, 0x00, 0x01, 0x00, 0x00, // add rdx,100h
    ],
    told: 0x1FB_DBC4,
    told_bytes: [
        0x0F, 0xB6, 0x8B, 0xE0, 0x02, 0x00, 0x00, // movzx ecx,byte ptr [rbx+2E0h]
        0x88, 0x88, 0x3C, 0x01, 0x00, 0x00, // mov [rax+13Ch],cl
    ],
    place: 0x222_1701,
    place_bytes: [
        0x49, 0x8B, 0x4D, 0x00, // mov rcx,[r13]
        0xC5, 0xFA, 0x10, 0x81, 0x08, 0x01, 0x00, 0x00, // vmovss xmm0,[rcx+108h]
    ],
    sun: 0x221_FD9D,
    sun_bytes: [
        0x49, 0x8B, 0x45, 0x00, // mov rax,[r13]
        0xC5, 0x7A, 0x10, 0x98, 0x18, 0x01, 0x00, 0x00, // vmovss xmm11,[rax+118h]
    ],
    moon: 0x221_FDF0,
    moon_bytes: [
        0xC5, 0x7A, 0x10, 0x98, 0x24, 0x01, 0x00, 0x00, // vmovss xmm11,[rax+124h]
    ],
    weather: 0x221_FA56,
    weather_bytes: [
        0x8B, 0x86, 0x44, 0x45, 0x00, 0x00, // mov eax,[rsi+4544h]
    ],
    high_clouds: 0x222_2C99,
    high_clouds_bytes: [
        0x48, 0x8B, 0x8E, 0x90, 0x47, 0x00, 0x00, // mov rcx,[rsi+4790h]
        0x48, 0x85, 0xC9, // test rcx,rcx
    ],
};

#[cfg(test)]
mod tests {
    use engine::patch::code::displacement;

    use super::*;

    #[test]
    fn each_place_in_the_objects_is_the_one_its_instruction_names() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            let camera = places.camera.bytes;
            assert_eq!(displacement(camera, 25), Some(VIEW_CHANGED));
            assert_eq!(displacement(camera, 33), Some(CLOUDS_WHOLE_FRAMES));
            assert_eq!(displacement(camera, 43), Some(CLOUDS_PART));
            assert_eq!(displacement(camera, 49), Some(CLOUDS_WHOLE_FRAMES));
            assert_eq!(displacement(places.fog.bytes, 2), Some(CLOUDS_PARTS));
            assert_eq!(displacement(&places.told_bytes, 9), Some(VIEW_CHANGED));
            assert_eq!(displacement(&places.views_bytes, 7), Some(VIEW_PLACE));
            // the third of the three
            assert_eq!(displacement(&places.place_bytes, 8), Some(VIEW_PLACE + 8));
            assert_eq!(displacement(&places.sun_bytes, 8), Some(VIEW_SUN));
            assert_eq!(displacement(&places.moon_bytes, 4), Some(VIEW_MOON));
            assert_eq!(displacement(&places.weather_bytes, 2), Some(CLOUDS_WEATHER));
            assert_eq!(
                displacement(&places.high_clouds_bytes, 3),
                Some(CLOUDS_HIGH)
            );
        }
    }

    #[test]
    fn what_gives_way_are_the_questions_alone() {
        for places in Version::ALL.into_iter().filter_map(Places::of) {
            // the camera's ends right before its jump, which goes past the setting of the count
            let camera = &places.camera;
            let own = camera.own().unwrap();
            assert_eq!((own.len(), own[..2].to_vec()), (11, vec![0x49, 0x8B]));
            let behind = camera.at + camera.len;
            assert_eq!(camera.bytes[behind], 0x74);
            let past = behind + 2 + usize::from(camera.bytes[behind + 1]);
            assert_eq!(camera.bytes[past..][..2], [0x8B, 0x86]);
            // and the two questions before it jump to that setting
            for at in [7, 16] {
                let to = at + 2 + usize::from(camera.bytes[at + 1]);
                assert_eq!((camera.bytes[at], to), (0x75, behind + 2));
            }
            assert_eq!(places.fog.own().unwrap().len(), 7);
            assert_eq!(places.fog.bytes[7], 0x75);
        }
    }

    #[test]
    fn the_version_players_have_is_known() {
        assert!(Places::of(Version::V0_10_2).is_some());
    }
}

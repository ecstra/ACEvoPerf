//! The format a texture is made in, where another than its own is placed
//! quicker. NVIDIA's driver keeps two kinds of memory apart, one for textures
//! of one number of 32 bits or of eight bits a channel and one for all others,
//! and a tile of the game's one pool that goes from one kind to the other
//! costs it up to a millisecond and a half. The ground's heights and the
//! windshield of every car are of the first kind, nearly all else is of the
//! second. A format of as many bits that is of the second kind holds the same
//! bytes, and the shaders read them in the texture's own format as before. A
//! copy into a texture of the own format is what Direct3D does not allow, so
//! only a texture that is never copied may be made like this.

use engine::sys::d3d12::{
    D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE,
    D3d12ResourceDesc, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R11G11B10_FLOAT,
    DXGI_FORMAT_R16G16_UINT, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R16G16B16A16_UNORM,
    DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G32_UINT,
};

/// Every state in which shaders read a texture and nothing else does.
const READ_BY_SHADERS: i32 =
    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;

/// The format to make a texture in that is asked for like this, in `state`,
/// where its own is one the driver places slowly. Only for one that shaders
/// alone read, since what is drawn into needs a format of its own.
pub(super) fn quicker(desc: &D3d12ResourceDesc, state: i32) -> Option<u32> {
    let is_read_alone = desc.flags == 0 && state != 0 && state & !READ_BY_SHADERS == 0;
    let is_plain = desc.dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.layout == D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE
        && desc.sample_desc.count == 1;
    if !is_read_alone || !is_plain {
        return None;
    }
    match desc.format {
        DXGI_FORMAT_R32_UINT
        | DXGI_FORMAT_R32_FLOAT
        | DXGI_FORMAT_R8G8B8A8_UNORM
        | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        | DXGI_FORMAT_B8G8R8A8_UNORM
        | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
        | DXGI_FORMAT_R11G11B10_FLOAT => Some(DXGI_FORMAT_R16G16_UINT),
        DXGI_FORMAT_R16G16B16A16_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT => {
            Some(DXGI_FORMAT_R32G32_UINT)
        }
        _ => None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use engine::sys::d3d12::DxgiSampleDesc;

    use super::*;

    /// A texture as the game asks for one it loads a tile at a time.
    pub(in crate::batched_uploads::hook) fn asked(format: u32) -> D3d12ResourceDesc {
        D3d12ResourceDesc {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: 2048,
            height: 2048,
            depth_or_array_size: 1,
            mip_levels: 1,
            format,
            sample_desc: DxgiSampleDesc {
                count: 1,
                quality: 0,
            },
            layout: D3D12_TEXTURE_LAYOUT_64KB_UNDEFINED_SWIZZLE,
            ..D3d12ResourceDesc::default()
        }
    }

    #[test]
    fn a_slow_format_gives_way_to_a_quick_one_of_as_many_bits() {
        // 36 and 17 are R16G16_UINT and R32G32_UINT, of 32 and of 64 bits a texel
        for (own, made) in [
            (42, Some(36)),
            (41, Some(36)),
            (28, Some(36)),
            (29, Some(36)),
            (87, Some(36)),
            (91, Some(36)),
            (26, Some(36)),
            (10, Some(17)),
            (11, Some(17)),
            // BC1, BC7, one number of 8 bits, four of 32 and two of 16
            (71, None),
            (99, None),
            (61, None),
            (2, None),
            (34, None),
            (36, None),
        ] {
            assert_eq!(quicker(&asked(own), 0xC0), made, "format {own}");
        }
    }

    #[test]
    fn only_what_shaders_alone_read_is_made_in_another_format() {
        for (state, is_made) in [
            (0xC0, true),
            (0x40, true),
            (0x80, true),
            // common, a render target, a copy's end and a source besides
            (0, false),
            (0x4, false),
            (0x400, false),
            (0x8C0, false),
        ] {
            assert_eq!(quicker(&asked(28), state).is_some(), is_made, "{state:#X}");
        }
        let changes: [fn(&mut D3d12ResourceDesc); 4] = [
            |desc| desc.flags = 4,
            |desc| desc.dimension = 4,
            |desc| desc.layout = 0,
            |desc| desc.sample_desc.count = 4,
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut desc = asked(28);
            change(&mut desc);
            assert_eq!(quicker(&desc, 0xC0), None, "change {index}");
        }
    }
}

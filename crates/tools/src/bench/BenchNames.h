// The names of Direct3D 12 that PIX's exported program uses and the headers
// of an older Windows SDK lack, with the values of Microsoft's own newer
// header. The export asks for them only where the card offers them.
#pragma once

#include <d3d12.h>

#ifndef D3D12_TIGHT_ALIGNMENT_MAX_COMMITTED_BUFFER_ALIGNMENT
#define D3D12_TIGHT_ALIGNMENT_MAX_COMMITTED_BUFFER_ALIGNMENT 4096
#define D3D12_TIGHT_ALIGNMENT_MAX_PLACED_BUFFER_ALIGNMENT 256
constexpr D3D12_RESOURCE_FLAGS D3D12_RESOURCE_FLAG_USE_TIGHT_ALIGNMENT = D3D12_RESOURCE_FLAGS(0x400);
#endif

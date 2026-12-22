// What the changes to PIX's exported program call. `acevo-tools bench add`
// puts this file and BenchPlayer.cpp into the export.
#pragma once

#include <d3d12.h>
#include <vector>

namespace Bench
{
    // Follows each texture's state, since a copy has to name it.
    void Note(UINT count, const D3D12_RESOURCE_BARRIER* barriers);

    template <class List>
    void Barriers(List const& list, UINT count, const D3D12_RESOURCE_BARRIER* barriers)
    {
        Note(count, barriers);
        list->ResourceBarrier(count, barriers);
    }

    // The first and the last thing in each command list of the frame.
    void Opened(ID3D12GraphicsCommandList* list);
    void Closing(ID3D12GraphicsCommandList* list);

    // The numbers a compute shader of the frame is about to be given.
    void Constants(std::vector<BYTE>& values);

    // Plays the frame as the environment asks and ends the process.
    void Play();
}

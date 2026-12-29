// Plays a captured frame for `acevo-tools bench`. It finds everything by the
// names the game gave its objects, so it fits every capture.
//
// The environment says what to play:
//   BENCH_OUT     the folder for the results, which is there already
//   BENCH_SWAP    NAME=FILE, the compute shader to swap and what for
//   BENCH_UNHIDE  the depth picture to empty first, so nothing counts as hidden
//   BENCH_LAST    the depth picture to save as the game's last frame left it
//   BENCH_ROUNDS  how often to time both shaders, or nothing for the pictures
// done.txt is written last, so a run that broke off is told from a whole one.
#include "pch.h"
#include "FrameResources.h"
#include "Helpers.h"
#include "RenderFrame.h"

#include <algorithm>
#include <array>
#include <cstdio>
#include <fstream>
#include <map>

using namespace Helpers;

namespace Bench
{
    // How many frames in a row play with the same shader while timing. Only
    // the last one counts, since the culling looks at the frame before.
    static const UINT HOLD = 3;
    static const UINT MOST_LISTS = 1024;

    static std::unordered_map<ID3D12Resource*, D3D12_RESOURCE_STATES> states;
    static std::unordered_set<ID3D12Resource*> touched;
    static ComPtr<ID3D12QueryHeap> stamps;
    static std::unordered_map<ID3D12GraphicsCommandList*, UINT> open;
    static UINT lists = 0;
    static UINT steps = 0;

    struct Failure : std::runtime_error
    {
        using std::runtime_error::runtime_error;
    };

    static std::string Asked(const char* name)
    {
        std::string value(32767, '\0');
        value.resize(GetEnvironmentVariableA(name, value.data(), DWORD(value.size())));
        return value;
    }

    static std::string Out(const std::string& file) { return Asked("BENCH_OUT") + "\\" + file; }

    static std::string NameOf(ID3D12Object* object)
    {
        wchar_t wide[512] = {};
        UINT size = sizeof(wide) - sizeof(wchar_t);
        if (FAILED(object->GetPrivateData(WKPDID_D3DDebugObjectNameW, &size, wide)))
            return {};
        char name[1024] = {};
        WideCharToMultiByte(CP_UTF8, 0, wide, -1, name, sizeof(name) - 1, nullptr, nullptr);
        return name;
    }

    void Note(UINT count, const D3D12_RESOURCE_BARRIER* barriers)
    {
        for (UINT i = 0; i < count; ++i)
        {
            const auto& barrier = barriers[i];
            if (barrier.Type != D3D12_RESOURCE_BARRIER_TYPE_TRANSITION || barrier.Flags & D3D12_RESOURCE_BARRIER_FLAG_BEGIN_ONLY)
                continue;
            const auto& change = barrier.Transition;
            if (change.Subresource != 0 && change.Subresource != D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES)
                continue;
            states[change.pResource] = change.StateAfter;
            touched.insert(change.pResource);
        }
    }

    void Opened(ID3D12GraphicsCommandList* list)
    {
        // DirectStorage's copies run beside the drawing, and Direct3D drops the
        // device where a copy list takes this kind of time stamp.
        if (!stamps || lists == MOST_LISTS || list->GetType() == D3D12_COMMAND_LIST_TYPE_COPY)
            return;
        open[list] = lists;
        list->EndQuery(stamps.Get(), D3D12_QUERY_TYPE_TIMESTAMP, 2 * lists++);
    }

    void Closing(ID3D12GraphicsCommandList* list)
    {
        auto at = open.find(list);
        if (at == open.end())
            return;
        list->EndQuery(stamps.Get(), D3D12_QUERY_TYPE_TIMESTAMP, 2 * at->second + 1);
        open.erase(at);
    }

    // What the game's culling is told of its view. The matrices take a place
    // relative to the camera as a row vector.
    struct CullingView
    {
        float now[4][4];
        UINT unusedBefore[8];
        UINT drawPastNearPlane;
        UINT unusedExtent;
        UINT depthSize[2];
        float before[4][4];
        float cameraNegated[3];
        UINT unusedAfter[7];
    };
    static_assert(sizeof(CullingView) == 216);

    // The camera goes half a metre from frame to frame at 108 km/h and 60 fps.
    static const float LONGEST_STEP = 0.5f;

    using Column = std::array<float, 3>;
    static Column ColumnOf(const float (&view)[4][4], int index) { return { view[0][index], view[1][index], view[2][index] }; }
    static float Dot(const Column& a, const Column& b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
    static Column Cross(const Column& a, const Column& b)
    {
        return { a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0] };
    }

    // PIX holds the game for a fifth of a second as it captures, so the camera
    // of a drive went 5 to 16 m since the last frame, which costs the culling
    // more than any real drive does. While timing, the depth it tests against
    // is that of the same frame played before. So the last camera is put where
    // this frame's is, and this one goes on from there by a real step.
    void Constants(std::vector<BYTE>& values)
    {
        if (!stamps || values.size() != sizeof(CullingView))
            return;
        CullingView view;
        memcpy(&view, values.data(), sizeof(view));
        // Other shaders have as many numbers. Only a view looks ahead by a
        // length of one in both frames.
        auto ahead = ColumnOf(view.now, 3), aheadBefore = ColumnOf(view.before, 3);
        auto isOne = [](float length) { return fabsf(length - 1) < 0.01f; };
        if (view.drawPastNearPlane || !isOne(Dot(ahead, ahead)) || !isOne(Dot(aheadBefore, aheadBefore)))
            return;
        auto x = ColumnOf(view.before, 0), y = ColumnOf(view.before, 1);
        auto byX = Cross(y, aheadBefore), byY = Cross(aheadBefore, x), byAhead = Cross(x, y);
        Column went;
        for (int i = 0; i < 3; ++i)
            went[i] = (view.before[3][0] * byX[i] + view.before[3][1] * byY[i] + view.before[3][3] * byAhead[i]) / Dot(x, byX);
        auto length = sqrtf(Dot(went, went));
        // A view that is not the picture's has no last frame of its own.
        if (!(length < 100))
            return;
        for (auto& part : went)
            part *= (std::min)(1.0f, LONGEST_STEP / (std::max)(length, 0.001f));
        memcpy(view.before, view.now, sizeof(view.now));
        for (int j = 0; j < 4; ++j)
            view.before[3][j] += Dot(went, { view.now[0][j], view.now[1][j], view.now[2][j] });
        for (int i = 0; i < 3; ++i)
            view.cameraNegated[i] -= went[i];
        memcpy(values.data(), &view, sizeof(view));
        ++steps;
    }

    // Records and runs a list of the player's own, after the frame's.
    template <class Record>
    static void Run(Record record)
    {
        static ComPtr<ID3D12CommandAllocator> allocator;
        static ComPtr<ID3D12GraphicsCommandList> list;
        if (!list)
        {
            ThrowIfFailed(g_device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(&allocator)));
            ThrowIfFailed(g_device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, allocator.Get(), nullptr, IID_PPV_ARGS(&list)));
            ThrowIfFailed(list->Close());
        }
        ThrowIfFailed(allocator->Reset());
        ThrowIfFailed(list->Reset(allocator.Get(), nullptr));
        record(list.Get());
        ThrowIfFailed(list->Close());
        ID3D12CommandList* all[] = { list.Get() };
        GetCommandQueue(1)->ExecuteCommandLists(1, all);
        FlushCommandQueue(1);
    }

    static ComPtr<ID3D12Resource> Readback(UINT64 size)
    {
        ComPtr<ID3D12Resource> buffer;
        auto heap = CD3DX12_HEAP_PROPERTIES(D3D12_HEAP_TYPE_READBACK);
        auto desc = CD3DX12_RESOURCE_DESC::Buffer(size);
        ThrowIfFailed(g_device->CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, nullptr, IID_PPV_ARGS(&buffer)));
        return buffer;
    }

    static D3D12_RESOURCE_BARRIER Change(ID3D12Resource* resource, D3D12_RESOURCE_STATES from, D3D12_RESOURCE_STATES to, UINT mip)
    {
        return CD3DX12_RESOURCE_BARRIER::Transition(resource, from, to, mip);
    }

    // Every texture the frame drew into or wrote, by the game's name for it.
    static std::vector<std::pair<std::string, ID3D12Resource*>> Drawn(UINT& leftOut)
    {
        std::map<ApiObjectId, ID3D12Resource*> inOrder;
        for (const auto& [id, resource] : g_resources)
            if (resource && touched.count(resource.Get()))
                inOrder[id] = resource.Get();
        std::vector<std::pair<std::string, ID3D12Resource*>> drawn;
        std::map<std::string, UINT> seen;
        const auto written = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        for (const auto& [id, resource] : inOrder)
        {
            auto desc = resource->GetDesc();
            if (desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || !(desc.Flags & written))
                continue;
            if (desc.SampleDesc.Count > 1)
            {
                ++leftOut;
                continue;
            }
            auto name = NameOf(resource);
            auto nth = ++seen[name];
            drawn.emplace_back(nth > 1 ? name + " " + std::to_string(nth) : name, resource);
        }
        return drawn;
    }

    // Writes a texture's texels into a file, row by row, and answers how many
    // rows and how many bytes a row it has.
    static std::pair<UINT, UINT64> Save(ID3D12Resource* texture, const std::string& file)
    {
        auto desc = texture->GetDesc();
        D3D12_PLACED_SUBRESOURCE_FOOTPRINT place;
        UINT rows;
        UINT64 row, size;
        g_device->GetCopyableFootprints(&desc, 0, 1, 0, &place, &rows, &row, &size);
        auto buffer = Readback(size);
        Run([&](ID3D12GraphicsCommandList* list) {
            auto state = states[texture];
            auto before = Change(texture, state, D3D12_RESOURCE_STATE_COPY_SOURCE, 0);
            auto after = Change(texture, D3D12_RESOURCE_STATE_COPY_SOURCE, state, 0);
            if (state != D3D12_RESOURCE_STATE_COPY_SOURCE)
                list->ResourceBarrier(1, &before);
            CD3DX12_TEXTURE_COPY_LOCATION to(buffer.Get(), place), from(texture, 0);
            list->CopyTextureRegion(&to, 0, 0, 0, &from, nullptr);
            if (state != D3D12_RESOURCE_STATE_COPY_SOURCE)
                list->ResourceBarrier(1, &after);
        });
        std::ofstream picture(Out(file), std::ios::binary);
        char* bytes = nullptr;
        ThrowIfFailed(buffer->Map(0, nullptr, reinterpret_cast<void**>(&bytes)));
        for (UINT y = 0; y < rows; ++y)
            picture.write(bytes + size_t(y) * place.Footprint.RowPitch, std::streamsize(row));
        buffer->Unmap(0, nullptr);
        if (!picture)
            throw Failure("a picture could not be written");
        return { rows, row };
    }

    static void SavePictures()
    {
        UINT leftOut = 0;
        auto drawn = Drawn(leftOut);
        std::ofstream table(Out("pictures.csv"));
        table << "file,width,height,texel,name\n";
        for (size_t i = 0; i < drawn.size(); ++i)
        {
            auto desc = drawn[i].second->GetDesc();
            // The ending is Direct3D's number for the format.
            auto file = std::to_string(i) + ".dxgi" + std::to_string(desc.Format);
            auto [rows, row] = Save(drawn[i].second, file);
            table << file << ',' << desc.Width << ',' << rows << ',' << row / desc.Width << ',' << drawn[i].first << '\n';
        }
        std::ofstream(Out("left_out.txt")) << leftOut;
        if (!table)
            throw Failure("the list of pictures could not be written");
    }

    // The depth picture the culling tests against. Before the frame plays it
    // still holds what the game itself drew in the frame before.
    static ID3D12Resource* DepthCalled(const std::string& name)
    {
        ID3D12Resource* depth = nullptr;
        for (const auto& [id, resource] : g_resources)
            if (resource && NameOf(resource.Get()) == name && resource->GetDesc().Flags & D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET)
                depth = resource.Get();
        if (!depth || !states.count(depth))
            throw Failure("the frame has no depth picture called " + name);
        return depth;
    }

    // A far depth picture that is all far away hides nothing.
    static void Unhide(const std::string& name)
    {
        auto* depth = DepthCalled(name);
        auto desc = depth->GetDesc();
        D3D12_DESCRIPTOR_HEAP_DESC heapDesc = { D3D12_DESCRIPTOR_HEAP_TYPE_RTV, desc.MipLevels, D3D12_DESCRIPTOR_HEAP_FLAG_NONE, 0 };
        ComPtr<ID3D12DescriptorHeap> heap;
        ThrowIfFailed(g_device->CreateDescriptorHeap(&heapDesc, IID_PPV_ARGS(&heap)));
        Run([&](ID3D12GraphicsCommandList* list) {
            auto state = states[depth];
            auto size = g_device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
            for (UINT mip = 0; mip < desc.MipLevels; ++mip)
            {
                CD3DX12_CPU_DESCRIPTOR_HANDLE view(heap->GetCPUDescriptorHandleForHeapStart(), INT(mip), size);
                D3D12_RENDER_TARGET_VIEW_DESC viewDesc = {};
                viewDesc.Format = desc.Format;
                viewDesc.ViewDimension = D3D12_RTV_DIMENSION_TEXTURE2D;
                viewDesc.Texture2D.MipSlice = mip;
                g_device->CreateRenderTargetView(depth, &viewDesc, view);
                auto before = Change(depth, state, D3D12_RESOURCE_STATE_RENDER_TARGET, mip);
                auto after = Change(depth, D3D12_RESOURCE_STATE_RENDER_TARGET, state, mip);
                const float farAway[4] = {};
                list->ResourceBarrier(1, &before);
                list->ClearRenderTargetView(view, farAway, 0, nullptr);
                list->ResourceBarrier(1, &after);
            }
        });
    }

    // One compute shader of the frame, the game's own and another in its place.
    struct Swap
    {
        ApiObjectId id = 0;
        ComPtr<ID3D12PipelineState> own, other;

        explicit Swap(const std::string& asked)
        {
            auto equals = asked.find('=');
            auto name = asked.substr(0, equals);
            std::ifstream file(asked.substr(equals + 1), std::ios::binary);
            std::vector<char> shader((std::istreambuf_iterator<char>(file)), {});
            if (shader.empty())
                throw Failure("the shader for " + name + " could not be read");
            ID3D12RootSignature* root = nullptr;
            for (const auto& [at, signature] : g_rootSignatures)
                if (signature && NameOf(signature.Get()) == name)
                    root = signature.Get();
            for (const auto& [at, pipeline] : g_psos)
                if (pipeline && NameOf(pipeline.Get()) == name)
                    id = at, own = pipeline;
            if (!own || !root)
                throw Failure("the frame has no compute shader called " + name);
            D3D12_COMPUTE_PIPELINE_STATE_DESC desc = {};
            desc.pRootSignature = root;
            desc.CS = { shader.data(), shader.size() };
            if (FAILED(g_device->CreateComputePipelineState(&desc, IID_PPV_ARGS(&other))))
                throw Failure("the graphics card refused the shader for " + name);
        }

        void Use(bool swapped) const { g_psos[id] = swapped ? other : own; }
    };

    // The GPU's time over the frame's lists, the gaps between them left out.
    static double Milliseconds(ID3D12Resource* back)
    {
        UINT64 frequency = 0;
        ThrowIfFailed(GetCommandQueue(1)->GetTimestampFrequency(&frequency));
        Run([&](ID3D12GraphicsCommandList* list) { list->ResolveQueryData(stamps.Get(), D3D12_QUERY_TYPE_TIMESTAMP, 0, 2 * lists, back, 0); });
        UINT64* ticks = nullptr;
        ThrowIfFailed(back->Map(0, nullptr, reinterpret_cast<void**>(&ticks)));
        UINT64 end = 0, busy = 0;
        for (UINT i = 0; i < lists; ++i)
        {
            auto from = (std::max)(ticks[2 * i], end), to = ticks[2 * i + 1];
            if (to > from)
                busy += to - from, end = to;
        }
        back->Unmap(0, nullptr);
        return busy * 1000.0 / frequency;
    }

    static void Time(const Swap& swap, UINT rounds)
    {
        D3D12_QUERY_HEAP_DESC desc = { D3D12_QUERY_HEAP_TYPE_TIMESTAMP, 2 * MOST_LISTS, 0 };
        ThrowIfFailed(g_device->CreateQueryHeap(&desc, IID_PPV_ARGS(&stamps)));
        auto back = Readback(2 * MOST_LISTS * sizeof(UINT64));
        auto start = g_resourceReader->Tell();
        std::ofstream table(Out("times.csv"));
        table << "swapped,ms\n";
        for (UINT frame = 0; frame < rounds * 2 * HOLD; ++frame)
        {
            bool swapped = frame / HOLD % 2 == 1;
            swap.Use(swapped);
            lists = 0;
            g_resourceReader->Seek(start);
            RenderFrame();
            auto ms = Milliseconds(back.Get());
            if (frame % HOLD == HOLD - 1)
                table << swapped << ',' << ms << '\n';
        }
        if (!steps)
            throw Failure("the frame's culling has no view the player knows, so its times would not be a real drive's");
        if (!table)
            throw Failure("the times could not be written");
    }

    void Play()
    {
        int code = 0;
        try
        {
            auto asked = Asked("BENCH_SWAP"), unhide = Asked("BENCH_UNHIDE"), rounds = Asked("BENCH_ROUNDS"), last = Asked("BENCH_LAST");
            if (!last.empty())
                Save(DepthCalled(last), "last");
            std::optional<Swap> swap;
            if (!asked.empty())
                swap.emplace(asked);
            if (!unhide.empty())
                Unhide(unhide);
            if (swap && !rounds.empty())
            {
                Time(*swap, UINT(std::stoul(rounds)));
            }
            else
            {
                if (swap)
                    swap->Use(true);
                touched.clear();
                RenderFrame();
                SavePictures();
            }
            std::ofstream(Out("done.txt")) << "done";
        }
        catch (const std::exception& error)
        {
            std::ofstream(Out("error.txt")) << error.what();
            code = 1;
        }
        // The program's own way out waits for a window nobody sees.
        TerminateProcess(GetCurrentProcess(), UINT(code));
    }
}

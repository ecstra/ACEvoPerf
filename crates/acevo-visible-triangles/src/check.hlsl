// Leaves out the triangles of the main pass that cannot show.
//
// It runs once the depth pass has drawn this frame's own depth. Each triangle
// of the things that stand in many places is put where the game's vertex
// shader is about to put it. One that lies outside of the picture, covers no
// pixel or lies behind what the depth pass drew is left out, and the main
// pass draws the rest. The depth is this frame's own, so nothing can be missed
// that a frame ago was hidden.
//
// Everything is counted on the card, so the game's code around it only ever
// draws what it finds in the lists written here. Where a list has no room the
// game's own draw takes its place, whole. So it does for all of them where the
// check cannot tell what shows, with more than one sample a pixel, with a
// picture for each eye, and on a driver that leaves the check itself out.
//
// The mod ships it compiled, one file for each entry point. How that is made
// after a change here stands in .agents/docs/ops/building-the-culling-shader.md.

#define ROOT \
    "RootConstants(num32BitConstants=4, b0)," \
    "CBV(b1), CBV(b2)," \
    "SRV(t0), SRV(t1), SRV(t2), SRV(t3), SRV(t4)," \
    "UAV(u0), UAV(u1), UAV(u2), UAV(u3), UAV(u4)," \
    "DescriptorTable(SRV(t0, space=1))," \
    "DescriptorTable(SRV(t0, space=2, numDescriptors=unbounded, flags=DESCRIPTORS_VOLATILE))"

// The triangles one group looks at.
static const uint PART = 256;
static const uint THREADS = 64;

// The bytes of one of the game's commands, of a draw's counts, and of the
// totals that stand before them.
static const uint COMMAND_BYTES = 32;
static const uint COUNT_BYTES = 8;
static const uint TOTALS_BYTES = 32;
static const uint WORK_BYTES = 40;

// Where the totals stand, the words taken of the list of corners, the draws
// that have work, the triangles looked at and kept, the draws that had work
// and went back to the game's own, and why the whole pass did.
static const uint WORDS_TAKEN = 0;
static const uint WORK_FOUND = 4;
static const uint TRIANGLES_SEEN = 8;
static const uint TRIANGLES_KEPT = 12;
static const uint SENT_BACK = 16;
static const uint REST = 20;

// Why the check rests for a pass.
static const uint REST_NOT = 0;
static const uint REST_SAMPLES = 1;
static const uint REST_TWO_EYES = 2;
static const uint REST_OTHER_PICTURE = 3;

// A leaf may stand elsewhere than its model says by this much, for each metre
// a second of the game's wind and with its gusts, and never by less than the
// room below. The game's vertex shader moves it by less than that.
static const float SWAY_BY_WIND = 0.75;
static const float SWAY_AT_LEAST = 0.3;

// The card snaps a corner to a 256th of a pixel.
static const float SNAP_PIXELS = 0.02;

// How much nearer than the depth a triangle counts as lying on it.
static const float ON_IT = 1.002;

struct Draw
{
    uint2 vertices;
    uint2 indices;
    uint2 list;
    uint command;
    uint stride;
    uint firstCommand;
    uint mostCommands;
    uint2 unused;
};

cbuffer Own : register(b0)
{
    // The draw a group looks at, or the level of the depth it makes.
    uint which;
    uint draws;
    uint mostWords;
    // The size of the picture the levels have room for, its height in the
    // upper half.
    uint madeFor;
};

// The game's own values for the frame, as far as they are read here.
cbuffer Frame : register(b1)
{
    uint4 unusedFrame0[15];
    float3 unusedWindDirection;
    float windStrength;
    float unusedWindTime;
    float windGusts;
    float2 unusedWind0;
    float unusedWindBefore;
    float windEndsAt;
    float2 unusedWind1;
    uint4 unusedFrame1[72];
    int depthTexture;
    int3 unusedFrame2;
};

// The game's own values for the pass, as far as they are read here.
cbuffer Pass : register(b2)
{
    uint4 unusedPass0;
    float4x4 unusedViewProjection;
    float4x4 view;
    float4x4 unusedViewBefore;
    float4x4 projection;
    uint4 unusedPass1[16];
    float3 cameraInWorld;
    float unusedPass2;
    float3 eye;
    float unusedPass3;
    uint4 unusedPass4[3];
    float3 unusedPass5;
    float samples;
    uint4 unusedPass6[88];
    uint twoEyes;
};

StructuredBuffer<Draw> table : register(t0);
ByteAddressBuffer commands : register(t1);
ByteAddressBuffer vertices : register(t2);
ByteAddressBuffer indices : register(t3);
ByteAddressBuffer list : register(t4);
ByteAddressBuffer things : register(t0, space1);
Texture2D<float> textures[] : register(t0, space2);

RWByteAddressBuffer corners : register(u0);
RWByteAddressBuffer drawn : register(u1);
RWByteAddressBuffer counts : register(u2);
RWByteAddressBuffer work : register(u3);
globallycoherent RWByteAddressBuffer levels : register(u4);

uint2 pictureSize()
{
    uint2 size;
    textures[depthTexture].GetDimensions(size.x, size.y);
    return size;
}

// Why the check rests for this pass, if it does.
uint restsFor()
{
    if (samples > 1)
        return REST_SAMPLES;
    if (twoEyes != 0)
        return REST_TWO_EYES;
    uint2 size = pictureSize();
    return (size.x | size.y << 16) == madeFor ? REST_NOT : REST_OTHER_PICTURE;
}

// The levels of the depth are as wide and high as the next power of two, so
// a texel of level l covers exactly 2^l by 2^l pixels.
uint2 roundUp(uint2 size)
{
    return 1u << (firstbithigh(size - 1) + 1);
}

// How many levels there are above the picture itself, up to the one that is a
// single texel high or wide.
uint mostLevels(uint2 whole)
{
    return min(firstbithigh(whole.x), firstbithigh(whole.y));
}

// Where a texel of a level lies, the first level being half the picture.
uint levelAt(uint2 whole, uint level, uint2 texel)
{
    uint all = whole.x * whole.y;
    uint before = (all - (all >> (2 * (level - 1)))) / 3;
    return (before + texel.y * (whole.x >> level) + texel.x) * 4;
}

float depthOf(uint2 whole, uint level, uint2 texel)
{
    return level == 0 ? textures[depthTexture].Load(uint3(texel, 0)) : asfloat(levels.Load(levelAt(whole, level, texel)));
}

// Makes one level of the depth out of the one below it, each texel the
// farthest of its four. What lies outside of the picture covers nothing and
// counts as nearest, so it never makes a texel farther.
[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void levelMain(uint3 id : SV_DispatchThreadID)
{
    uint2 size = pictureSize();
    uint2 whole = roundUp(size);
    uint rest = restsFor();
    if (which == 1 && all(id.xy == 0))
    {
        counts.Store4(0, 0);
        counts.Store2(SENT_BACK, uint2(0, rest));
    }
    // in another picture's levels this one's would lie outside
    if (rest != REST_NOT || any(id.xy >= whole >> which))
        return;
    float farthest = 1;
    [unroll] for (uint i = 0; i < 4; ++i)
    {
        uint2 below = id.xy * 2 + uint2(i & 1, i >> 1);
        if (all(below << (which - 1) < size))
            farthest = min(farthest, depthOf(whole, which - 1, below));
    }
    levels.Store(levelAt(whole, which, id.xy), asuint(farthest));
}

// Reads how many things the card's own culling left of each draw and asks for
// a group for every part of every one.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void prepareMain(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= draws)
        return;
    Draw draw = table[id.x];
    uint2 indicesAndThings = commands.Load2(draw.command + 8);
    uint parts = (indicesAndThings.x / 3 + PART - 1) / PART;
    uint groups = parts * indicesAndThings.y;
    // the most groups a dispatch may have
    bool whole = groups > 65535 || restsFor() != REST_NOT;
    counts.Store2(TOTALS_BYTES + id.x * COUNT_BYTES, uint2(0, whole));
    if (whole || groups == 0)
        return;
    uint slot;
    counts.InterlockedAdd(WORK_FOUND, 1, slot);
    work.Store4(slot * WORK_BYTES, uint4(id.x, draw.vertices, draw.indices.x));
    work.Store4(slot * WORK_BYTES + 16, uint4(draw.indices.y, draw.list, groups));
    work.Store2(slot * WORK_BYTES + 32, uint2(1, 1));
}

uint cornerAt(uint index)
{
    uint word = indices.Load((index * 2) & ~3);
    return (index & 1) ? word >> 16 : word & 0xffff;
}

// Whether any of the triangle may show, its corners as the vertex shader gives
// them out but for a sway of up to `room` metres.
bool mayShow(float4 a, float4 b, float4 c, float room, float2 size, uint2 whole)
{
    if (max(a.w, max(b.w, c.w)) + room < 0)
        return false;
    float nearest = min(a.w, min(b.w, c.w)) - room;
    if (nearest <= 0.05)
        return true;
    float2 p = a.xy / a.w;
    float2 q = b.xy / b.w;
    float2 r = c.xy / c.w;
    float2 low = min(p, min(q, r));
    float2 high = max(p, max(q, r));
    float2 focal = float2(projection[0].x, projection[1].y) * size * 0.5;
    float2 grow = room * focal / nearest + SNAP_PIXELS;
    float2 from = float2(low.x * 0.5 + 0.5, 0.5 - high.y * 0.5) * size - grow;
    float2 to = float2(high.x * 0.5 + 0.5, 0.5 - low.y * 0.5) * size + grow;
    if (any(to < 0) || any(from > size))
        return false;
    // the first and the last pixel whose middle lies in between
    int2 first = (int2)ceil(max(from, 0) - 0.5);
    int2 last = (int2)floor(min(to, size) - 0.5);
    if (any(first > last))
        return false;
    uint span = (uint)max(last.x - first.x, last.y - first.y);
    uint level = span == 0 ? 0 : firstbithigh(span) + 1;
    if (level > mostLevels(whole))
        return true;
    uint2 f = (uint2)first >> level;
    uint2 l = (uint2)last >> level;
    float farthest = min(min(depthOf(whole, level, f), depthOf(whole, level, l)),
        min(depthOf(whole, level, uint2(f.x, l.y)), depthOf(whole, level, uint2(l.x, f.y))));
    // the depth of a distance, as the projection makes it
    float depth = projection[2].z / projection[2].w + projection[3].z / nearest;
    return depth * ON_IT >= farthest;
}

groupshared uint found;
groupshared uint firstWord;
groupshared uint halves[PART * 3 / 2];

[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void checkMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    Draw draw = table[which];
    uint2 constants = commands.Load2(draw.command);
    uint4 asked = commands.Load4(draw.command + 8);
    uint firstThing = commands.Load(draw.command + 24);
    uint triangles = asked.x / 3;
    uint parts = (triangles + PART - 1) / PART;
    uint nth = group.x / parts;
    uint part = group.x % parts;

    if (thread == 0)
        found = 0;
    [unroll] for (uint clear = 0; clear < 6; ++clear)
        halves[thread * 6 + clear] = 0;
    GroupMemoryBarrierWithGroupSync();

    uint2 entry = list.Load2((firstThing + nth) * 8);
    uint thing = (entry.x >> 8) * 32;
    uint4 place = things.Load4(thing);
    uint4 shape = things.Load4(thing + 16);
    float4 q = float4(f16tof32(shape.x >> 16), f16tof32(shape.x & 0xffff), f16tof32(shape.y >> 16), f16tof32(shape.y & 0xffff));
    float3 scale = float3(f16tof32(shape.z >> 16), f16tof32(shape.z & 0xffff), f16tof32(shape.w >> 16));
    float3 rowX = float3(1 - 2 * (q.y * q.y + q.z * q.z), 2 * (q.x * q.y - q.w * q.z), 2 * (q.w * q.y + q.x * q.z)) * scale;
    float3 rowY = float3(2 * (q.w * q.z + q.x * q.y), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z - q.w * q.x)) * scale;
    float3 rowZ = float3(2 * (q.x * q.z - q.w * q.y), 2 * (q.w * q.x + q.y * q.z), 1 - 2 * (q.x * q.x + q.y * q.y)) * scale;
    float3 at = asfloat(place.xyz) - cameraInWorld;

    // a thing that turns to the camera by itself is drawn whole
    bool turns = (entry.y & 7) != 0;
    float room = distance(at, eye) < windEndsAt ? max(SWAY_AT_LEAST, SWAY_BY_WIND * windStrength * (1 + 2 * windGusts)) : 0;
    uint2 size = pictureSize();
    uint2 whole = roundUp(size);

    uint3 keep[PART / THREADS];
    uint kept = 0;
    uint seen = 0;
    [loop] for (uint i = 0; i < PART / THREADS; ++i)
    {
        uint nthTriangle = part * PART + thread * (PART / THREADS) + i;
        if (nthTriangle >= triangles)
            break;
        ++seen;
        uint index = asked.z + nthTriangle * 3;
        uint3 corner = uint3(cornerAt(index), cornerAt(index + 1), cornerAt(index + 2));
        float4 clip[3];
        [unroll] for (uint j = 0; j < 3; ++j)
        {
            float3 own = asfloat(vertices.Load3((corner[j] + asked.w) * draw.stride));
            float3 stands = float3(dot(rowX, own), dot(rowY, own), dot(rowZ, own)) + at;
            clip[j] = mul(mul(float4(stands, 1), view), projection);
        }
        if (turns || mayShow(clip[0], clip[1], clip[2], room, size, whole))
            keep[kept++] = corner;
    }

    uint before = 0;
    if (kept)
        InterlockedAdd(found, kept, before);
    [loop] for (uint k = 0; k < kept * 3; ++k)
    {
        uint half_ = before * 3 + k;
        InterlockedOr(halves[half_ >> 1], keep[k / 3][k % 3] << ((half_ & 1) * 16));
    }
    GroupMemoryBarrierWithGroupSync();

    uint words = (found * 3 + 1) / 2;
    if (thread == 0 && found)
    {
        uint taken;
        counts.InterlockedAdd(WORDS_TAKEN, words, taken);
        firstWord = taken;
        uint slot;
        counts.InterlockedAdd(TOTALS_BYTES + which * COUNT_BYTES, 1, slot);
        if (slot < draw.mostCommands)
        {
            uint own = (draw.firstCommand + slot) * COMMAND_BYTES;
            drawn.Store4(own, uint4(constants, found * 3, 1));
            drawn.Store4(own + 16, uint4(taken * 2, asked.w, firstThing + nth, 0));
        }
    }
    GroupMemoryBarrierWithGroupSync();

    [loop] for (uint w = thread * 6; w < min(thread * 6 + 6, words); ++w)
        if (firstWord + w < mostWords)
            corners.Store((firstWord + w) * 4, halves[w]);

    uint ignored;
    uint seenHere = WaveActiveSum(seen);
    uint keptHere = WaveActiveSum(kept);
    if (WaveIsFirstLane())
    {
        counts.InterlockedAdd(TRIANGLES_SEEN, seenHere, ignored);
        counts.InterlockedAdd(TRIANGLES_KEPT, keptHere, ignored);
    }
}

// A draw that needed more commands than its share goes back to the game's own
// for this frame. All of them do where the list of corners had no room, and
// where there was work and the driver did none of it.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void settleMain(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= draws)
        return;
    uint count = TOTALS_BYTES + id.x * COUNT_BYTES;
    // what it asked for is kept, so a later frame sets that much aside
    uint asked = counts.Load(count);
    counts.Store(TOTALS_BYTES + draws * COUNT_BYTES + id.x * 4, asked);
    bool undone = counts.Load(WORK_FOUND) != 0 && counts.Load(TRIANGLES_SEEN) == 0;
    if (undone || counts.Load(WORDS_TAKEN) > mostWords || asked > table[id.x].mostCommands)
        counts.Store2(count, uint2(0, 1));
    // a draw of nothing is no draw that went back
    if (counts.Load(count + 4) != 0 && commands.Load(table[id.x].command + 12) != 0)
    {
        uint ignored;
        counts.InterlockedAdd(SENT_BACK, 1, ignored);
    }
}

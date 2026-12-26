// Leaves out the triangles of the depth pass and of the main pass that cannot
// show, for the things that stand in many places.
//
// Nothing knows what this frame hides before its depth is drawn. So the check
// looks twice. First it guesses, by holding each triangle where it was in the
// frame before against that frame's depth, and the game's own depth lists
// draw the ones that showed there. Then it holds all others, where they are
// now, against the depth so far, and a second set of lists draws those which
// that depth does not hide. So a wrong guess costs time and never a pixel. The
// main pass draws what the two looks drew, since it only draws where the
// depth is equal.
//
// Everything is counted on the card, so the game's code around it only ever
// draws what it finds in the lists written here. A guess that finds no room is
// left to the second look. Where that has none the model is drawn whole, as
// the game asked. So all of them are where the check cannot tell what shows,
// with more than one sample a pixel, with a picture for each eye, and on a
// driver that leaves the check itself out.
//
// The mod ships it compiled, one file for each entry point. How that is made
// after a change here stands in .agents/docs/ops/building-the-culling-shader.md.

#define ROOT \
    "RootConstants(num32BitConstants=6, b0)," \
    "CBV(b1), CBV(b2)," \
    "SRV(t0), SRV(t1), SRV(t2), SRV(t3), SRV(t4), SRV(t5), SRV(t6)," \
    "UAV(u0), UAV(u1), UAV(u2), UAV(u3), UAV(u4), UAV(u5), UAV(u6)," \
    "DescriptorTable(SRV(t0, space=1))," \
    "DescriptorTable(SRV(t0, space=2, numDescriptors=unbounded, flags=DESCRIPTORS_VOLATILE))"

// The triangles one group looks at, and each of its threads.
static const uint PART = 256;
static const uint THREADS = 64;
static const uint EACH = PART / THREADS;
static const uint MASK_WORDS = PART / 32;

// The bytes of one of the game's commands and of the work of one draw.
static const uint COMMAND_BYTES = 32;
static const uint WORK_BYTES = 40;

// Where the totals stand in the counts.
static const uint WORDS_TAKEN = 0;
static const uint WORK_FOUND = 4;
static const uint TRIANGLES_SEEN = 8;
static const uint TRIANGLES_GUESSED = 12;
static const uint TRIANGLES_ADDED = 16;
static const uint MASKS_TAKEN = 20;
static const uint REST = 24;
static const uint GROUPS_ASKED = 28;
static const uint GROUPS_GUESSED = 32;
static const uint GROUPS_LOOKED = 36;
static const uint SENT_BACK = 40;
static const uint WITHOUT_PARTNER = 44;
static const uint TOTALS_BYTES = 64;

// Behind them each draw of the depth pass has four words, the commands of the
// guess, whether the second look had no room, the commands of the second look
// and whether the whole model comes after them.
static const uint DEPTH_BYTES = 16;
static const uint GUESS = 0;
static const uint LOST = 4;
static const uint LOOK = 8;
// Then each draw of the main pass has two, its commands and whether the whole
// model comes after them. Then what the two looks asked for, for each draw.
static const uint MAIN_BYTES = 8;
static const uint ASKED_BYTES = 8;

// Why the check rests for a pass.
static const uint REST_NOT = 0;
static const uint REST_SAMPLES = 1;
static const uint REST_TWO_EYES = 2;
static const uint REST_OTHER_PICTURE = 3;

// The table that finds a draw of the depth pass by what it draws stands
// first in the keys, a power of two of places, then the key of each draw.
static const uint SLOTS = 8192;
static const uint KEY_BYTES = 32;

// A leaf may stand elsewhere than its model says by this much, for each metre
// a second of the game's wind and with its gusts, and never by less than the
// room below. The game's vertex shader moves it by less than that.
static const float SWAY_BY_WIND = 0.75;
static const float SWAY_AT_LEAST = 0.3;

// The card snaps a corner to a 256th of a pixel.
static const float SNAP_PIXELS = 0.02;

// How much nearer than the depth a triangle counts as lying on it.
static const float ON_IT = 1.002;

struct DepthDraw
{
    uint2 vertices;
    uint2 indices;
    uint2 list;
    uint command;
    uint stride;
    uint firstGuess;
    uint mostGuess;
    uint firstLook;
    uint mostLook;
};

struct MainDraw
{
    uint2 indices;
    uint command;
    uint first;
    uint most;
    uint3 unused;
};

cbuffer Own : register(b0)
{
    // The draw a group looks at, or the level of the depth it makes.
    uint which;
    // The draws of the depth pass.
    uint depthDraws;
    // The room of the lists, for draws of each pass, for words of corners and
    // for words of masks.
    uint mostDraws;
    uint mostWords;
    uint mostMasks;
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

// The game's own values for the pass, as far as they are read here. All
// matrices take a place relative to this frame's camera. Only the pass of the
// things that move has the frame before in the ones named so, the other two
// have this frame there again.
cbuffer Pass : register(b2)
{
    uint4 unusedPass0;
    float4x4 unusedViewProjection;
    float4x4 viewNow;
    float4x4 viewBefore;
    float4x4 projectionNow;
    float4x4 unusedPlain;
    float4x4 projectionBefore;
    uint4 unusedPass1[8];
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

StructuredBuffer<DepthDraw> depthTable : register(t0);
ByteAddressBuffer commands : register(t1);
ByteAddressBuffer vertices : register(t2);
ByteAddressBuffer indices : register(t3);
ByteAddressBuffer list : register(t4);
ByteAddressBuffer rows : register(t5);
StructuredBuffer<MainDraw> mainTable : register(t6);
ByteAddressBuffer things : register(t0, space1);
Texture2D<float> textures[] : register(t0, space2);

RWByteAddressBuffer corners : register(u0);
RWByteAddressBuffer drawn : register(u1);
RWByteAddressBuffer counts : register(u2);
RWByteAddressBuffer work : register(u3);
globallycoherent RWByteAddressBuffer levels : register(u4);
RWByteAddressBuffer masks : register(u5);
RWByteAddressBuffer keys : register(u6);

uint countsOf(uint draw)
{
    return TOTALS_BYTES + draw * DEPTH_BYTES;
}

uint countsOfMain(uint draw)
{
    return TOTALS_BYTES + mostDraws * DEPTH_BYTES + draw * MAIN_BYTES;
}

uint askedOf(uint draw)
{
    return TOTALS_BYTES + mostDraws * (DEPTH_BYTES + MAIN_BYTES) + draw * ASKED_BYTES;
}

uint2 pictureSize()
{
    return uint2(madeFor & 0xffff, madeFor >> 16);
}

// Why the check rests for this pass, if it does.
uint restsFor()
{
    if (samples > 1)
        return REST_SAMPLES;
    if (twoEyes != 0)
        return REST_TWO_EYES;
    uint2 size;
    textures[depthTexture].GetDimensions(size.x, size.y);
    return all(size == pictureSize()) ? REST_NOT : REST_OTHER_PICTURE;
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
    uint area = whole.x * whole.y;
    uint before = (area - (area >> (2 * (level - 1)))) / 3;
    return (before + texel.y * (whole.x >> level) + texel.x) * 4;
}

// Whether the depth is this frame's so far, copied row by row, or the one of
// the frame before, which the game's own texture still holds.
static bool soFar = true;

float depthOf(uint2 whole, uint level, uint2 texel)
{
    if (level != 0)
        return asfloat(levels.Load(levelAt(whole, level, texel)));
    if (!soFar)
        return textures[depthTexture].Load(uint3(texel, 0));
    uint pitch = (pictureSize().x * 4 + 255) & ~255;
    return asfloat(rows.Load(texel.y * pitch + texel.x * 4));
}

// Empties the totals and the table that finds a draw.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void startMain(uint3 id : SV_DispatchThreadID)
{
    if (id.x < TOTALS_BYTES / 4)
        counts.Store(id.x * 4, id.x == REST / 4 ? restsFor() : 0);
    if (id.x < SLOTS)
        keys.Store(id.x * 4, 0);
}

// Makes one level of the depth so far out of the one below it, each texel the
// farthest of its four. What lies outside of the picture covers nothing and
// counts as nearest, so it never makes a texel farther.
[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void levelsMain(uint3 id : SV_DispatchThreadID)
{
    uint2 size = pictureSize();
    uint2 whole = roundUp(size);
    if (any(id.xy >= whole >> which))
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

// What a draw draws, its part of a model and the things it is for. The card
// lists the things of each pass in an order of its own, so they are added up.
struct Key
{
    uint4 model;
    uint3 forWhat;
};

groupshared uint3 sums;

uint mixed(uint value)
{
    value = (value ^ (value >> 16)) * 0x85ebca6b;
    value = (value ^ (value >> 13)) * 0xc2b2ae35;
    return value ^ (value >> 16);
}

// The key of a draw, worked out by a whole group.
Key keyOf(uint2 indicesAt, uint command, uint thread)
{
    uint4 asked = commands.Load4(command + 8);
    uint firstThing = commands.Load(command + 24);
    if (thread == 0)
        sums = 0;
    GroupMemoryBarrierWithGroupSync();
    uint3 own = 0;
    [loop] for (uint nth = thread; nth < asked.y; nth += THREADS)
    {
        uint2 entry = list.Load2((firstThing + nth) * 8);
        uint once = mixed(entry.x + mixed(entry.y));
        own += uint3(1, once, mixed(once ^ 0x9e3779b9));
    }
    InterlockedAdd(sums.x, own.x);
    InterlockedAdd(sums.y, own.y);
    InterlockedAdd(sums.z, own.z);
    GroupMemoryBarrierWithGroupSync();
    Key key;
    key.model = uint4(indicesAt.x, asked.z, asked.w, asked.x);
    key.forWhat = sums;
    return key;
}

uint slotOf(Key key)
{
    uint4 m = key.model;
    return mixed(m.x + mixed(m.y + mixed(m.z + mixed(m.w + key.forWhat.y)))) % SLOTS;
}

uint keyAt(uint draw)
{
    return SLOTS * 4 + draw * KEY_BYTES;
}

// Reads how many things the card's own culling left of a draw of the depth
// pass, notes what it draws and asks for a group for every part of every one.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void prepareMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    DepthDraw draw = depthTable[group.x];
    Key key = keyOf(draw.indices, draw.command, thread);
    if (thread != 0)
        return;
    uint2 indicesAndThings = commands.Load2(draw.command + 8);
    uint parts = (indicesAndThings.x / 3 + PART - 1) / PART;
    uint groups = parts * indicesAndThings.y;
    uint maskFrom = 0;
    if (groups != 0)
        counts.InterlockedAdd(MASKS_TAKEN, groups * MASK_WORDS, maskFrom);
    // the most groups a dispatch may have, and no more than there are masks for
    bool whole = groups > 65535 || maskFrom + groups * MASK_WORDS > mostMasks || counts.Load(REST) != REST_NOT;
    counts.Store4(countsOf(group.x), uint4(0, 0, 0, whole && groups != 0));

    keys.Store4(keyAt(group.x), key.model);
    keys.Store4(keyAt(group.x) + 16, uint4(key.forWhat, maskFrom));
    if (groups == 0)
        return;
    uint slot = slotOf(key);
    [loop] for (uint tried = 0; tried < SLOTS; ++tried)
    {
        uint held;
        keys.InterlockedCompareExchange(((slot + tried) % SLOTS) * 4, 0, group.x + 1, held);
        if (held == 0)
            break;
    }
    if (whole)
        return;
    uint nth;
    counts.InterlockedAdd(WORK_FOUND, 1, nth);
    uint ignored;
    counts.InterlockedAdd(GROUPS_ASKED, groups, ignored);
    work.Store4(nth * WORK_BYTES, uint4(group.x, draw.vertices, draw.indices.x));
    work.Store4(nth * WORK_BYTES + 16, uint4(draw.indices.y, draw.list, groups));
    work.Store2(nth * WORK_BYTES + 32, uint2(1, 1));
}

uint cornerAt(uint index)
{
    uint word = indices.Load((index * 2) & ~3);
    return (index & 1) ? word >> 16 : word & 0xffff;
}

// Whether any of the triangle may show, its corners as the vertex shader gives
// them out but for a sway of up to `room` metres.
bool mayShow(float4 a, float4 b, float4 c, float4x4 projection, float room, float2 size, uint2 whole)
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
groupshared uint hasRoom;
groupshared uint halves[PART * 3 / 2];
groupshared uint noted[MASK_WORDS];

// Looks at one part of one thing. The guess goes by the frame before and
// notes what it keeps in the masks. The second look goes over what is not
// noted there.
void lookAt(uint3 group, uint thread, bool guess)
{
    DepthDraw draw = depthTable[which];
    uint2 constants = commands.Load2(draw.command);
    uint4 asked = commands.Load4(draw.command + 8);
    uint firstThing = commands.Load(draw.command + 24);
    uint triangles = asked.x / 3;
    uint parts = (triangles + PART - 1) / PART;
    uint nth = group.x / parts;
    uint part = group.x % parts;
    uint maskAt = (keys.Load(keyAt(which) + 28) + group.x * MASK_WORDS) * 4;

    if (thread == 0)
        found = 0;
    if (thread < MASK_WORDS)
        noted[thread] = guess ? 0 : masks.Load(maskAt + thread * 4);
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
    // the guess may be wrong, so it gives a leaf no room and draws less
    bool sways = !guess && distance(at, eye) < windEndsAt;
    float room = sways ? max(SWAY_AT_LEAST, SWAY_BY_WIND * windStrength * (1 + 2 * windGusts)) : 0;
    float4x4 view = guess ? viewBefore : viewNow;
    float4x4 projection = guess ? projectionBefore : projectionNow;
    uint2 size = pictureSize();
    uint2 whole = roundUp(size);

    uint first = thread * EACH;
    uint notedHere = noted[first / 32] >> (first % 32);
    uint3 keep[EACH];
    uint kept = 0;
    uint keptHere = 0;
    uint seen = 0;
    [loop] for (uint i = 0; i < EACH; ++i)
    {
        uint nthTriangle = part * PART + first + i;
        if (nthTriangle >= triangles)
            break;
        ++seen;
        if (!guess && (notedHere >> i & 1))
            continue;
        uint index = asked.z + nthTriangle * 3;
        uint3 corner = uint3(cornerAt(index), cornerAt(index + 1), cornerAt(index + 2));
        float4 clip[3];
        [unroll] for (uint j = 0; j < 3; ++j)
        {
            float3 own = asfloat(vertices.Load3((corner[j] + asked.w) * draw.stride));
            float3 stands = float3(dot(rowX, own), dot(rowY, own), dot(rowZ, own)) + at;
            clip[j] = mul(mul(float4(stands, 1), view), projection);
        }
        if (turns || mayShow(clip[0], clip[1], clip[2], projection, room, size, whole))
        {
            keep[kept++] = corner;
            keptHere |= 1u << i;
        }
    }

    uint before = 0;
    if (kept)
        InterlockedAdd(found, kept, before);
    [loop] for (uint k = 0; k < kept * 3; ++k)
    {
        uint half_ = before * 3 + k;
        InterlockedOr(halves[half_ >> 1], keep[k / 3][k % 3] << ((half_ & 1) * 16));
    }
    if (guess && keptHere)
        InterlockedOr(noted[first / 32], keptHere << (first % 32));
    GroupMemoryBarrierWithGroupSync();

    uint words = (found * 3 + 1) / 2;
    uint ignored;
    if (thread == 0)
    {
        hasRoom = 1;
        if (found)
        {
            uint slot;
            counts.InterlockedAdd(countsOf(which) + (guess ? GUESS : LOOK), 1, slot);
            uint taken;
            counts.InterlockedAdd(WORDS_TAKEN, words, taken);
            firstWord = taken;
            bool fits = taken + words <= mostWords;
            bool placed = slot < (guess ? draw.mostGuess : draw.mostLook);
            hasRoom = fits && placed;
            if (placed)
            {
                // with no corners it draws nothing, where one of an older frame may stand
                uint own = ((guess ? draw.firstGuess : draw.firstLook) + slot) * COMMAND_BYTES;
                drawn.Store4(own, uint4(constants, fits ? found * 3 : 0, 1));
                drawn.Store4(own + 16, uint4(taken * 2, asked.w, firstThing + nth, 0));
            }
            if (!guess && !hasRoom)
                counts.InterlockedOr(countsOf(which) + LOST, 1, ignored);
        }
        counts.InterlockedAdd(guess ? GROUPS_GUESSED : GROUPS_LOOKED, 1, ignored);
    }
    GroupMemoryBarrierWithGroupSync();

    if (hasRoom)
        [loop] for (uint w = thread * 6; w < min(thread * 6 + 6, words); ++w)
            corners.Store((firstWord + w) * 4, halves[w]);
    // what the guess has no place for is left to the second look
    if (guess && thread < MASK_WORDS)
        masks.Store(maskAt + thread * 4, hasRoom ? noted[thread] : 0);

    uint allSeen = WaveActiveSum(seen);
    uint allKept = WaveActiveSum(kept);
    if (WaveIsFirstLane())
    {
        if (guess)
            counts.InterlockedAdd(TRIANGLES_SEEN, allSeen, ignored);
        counts.InterlockedAdd(guess ? TRIANGLES_GUESSED : TRIANGLES_ADDED, allKept, ignored);
    }
}

[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void guessMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    soFar = false;
    lookAt(group, thread, true);
}

[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void lookMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    lookAt(group, thread, false);
}

// A draw whose second look had no room is drawn whole for this frame, and all
// of them are where the driver did not do all of the looking.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void settleMain(uint3 id : SV_DispatchThreadID)
{
    if (id.x >= depthDraws)
        return;
    DepthDraw draw = depthTable[id.x];
    uint4 own = counts.Load4(countsOf(id.x));
    // what it asked for is kept, so a later frame sets that much aside
    counts.Store2(askedOf(id.x), uint2(own.x, own.z));
    uint groups = counts.Load(GROUPS_ASKED);
    bool undone = counts.Load(GROUPS_GUESSED) != groups || counts.Load(GROUPS_LOOKED) != groups;
    bool lost = own.y != 0 || own.z > draw.mostLook;
    bool drawsAny = commands.Load(draw.command + 12) != 0;
    bool whole = drawsAny && (own.w != 0 || undone || lost);
    counts.Store4(countsOf(id.x), uint4(min(own.x, draw.mostGuess), 0, whole ? 0 : own.z, whole));
    uint ignored;
    if (whole)
        counts.InterlockedAdd(SENT_BACK, 1, ignored);
}

// Finds the draw of the depth pass that draws the same for the same things,
// and hands its commands on to this one of the main pass. Without one, or
// where that was drawn whole, so is this.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void carryMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    MainDraw draw = mainTable[group.x];
    uint2 constants = commands.Load2(draw.command);
    bool drawsAny = commands.Load(draw.command + 12) != 0;
    Key key = keyOf(draw.indices, draw.command, thread);

    uint partner = 0;
    if (drawsAny)
    {
        uint slot = slotOf(key);
        [loop] for (uint tried = 0; tried < SLOTS; ++tried)
        {
            uint held = keys.Load(((slot + tried) % SLOTS) * 4);
            if (held == 0)
                break;
            uint4 model = keys.Load4(keyAt(held - 1));
            uint3 forWhat = keys.Load3(keyAt(held - 1) + 16);
            if (all(model == key.model) && all(forWhat == key.forWhat))
            {
                partner = held;
                break;
            }
        }
    }
    uint4 own = partner ? counts.Load4(countsOf(partner - 1)) : uint4(0, 0, 0, 1);
    bool whole = drawsAny && (own.w != 0 || own.x + own.z > draw.most);
    uint count = whole || !drawsAny ? 0 : own.x + own.z;
    if (thread == 0)
    {
        counts.Store2(countsOfMain(group.x), uint2(count, whole));
        uint ignored;
        if (drawsAny && !partner)
            counts.InterlockedAdd(WITHOUT_PARTNER, 1, ignored);
    }
    if (count == 0)
        return;
    DepthDraw from = depthTable[partner - 1];
    [loop] for (uint nth = thread; nth < count; nth += THREADS)
    {
        uint at = nth < own.x ? from.firstGuess + nth : from.firstLook + nth - own.x;
        uint4 low = drawn.Load4(at * COMMAND_BYTES);
        uint4 high = drawn.Load4(at * COMMAND_BYTES + 16);
        uint to = (draw.first + nth) * COMMAND_BYTES;
        drawn.Store4(to, uint4(constants, low.zw));
        drawn.Store4(to + 16, high);
    }
}

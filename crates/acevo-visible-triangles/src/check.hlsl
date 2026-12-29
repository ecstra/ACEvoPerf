// Leaves out the triangles of the depth pass and of the main pass that cannot
// show, for the things that stand in many places and for the ones that stand
// once.
//
// Nothing knows what this frame hides before its depth is drawn. So the check
// looks twice. First it guesses that what showed in the frame before shows
// again, and the game's own depth lists draw that. Then it holds every
// triangle against the depth so far. A second set of lists draws those which
// that depth does not hide and the guess left out, and what shows is kept for
// the guess of the next frame. So a wrong guess costs time and never a pixel.
// The main pass draws what the two looks drew, since it only draws where the
// depth is equal.
//
// Everything is counted on the card, so the game's code around it only ever
// draws what it finds in the lists written here. A guess that finds no room is
// left to the second look. Where that has none the model is drawn whole, as
// the game asked. So all of them are on a driver that leaves the check itself
// out.
//
// A frame for a headset or for several screens has a check for each view. Only
// where the game draws both eyes at once does one check look for both, the
// left one in the left half of the picture. A command then draws each thing
// twice, and what either eye sees is drawn for both.
//
// Two of the game's programs bend a plant in the wind. For those the check
// works out where they put each corner in this frame, the same way they do, so
// a leaf is held against the depth where it is drawn.
//
// What stands once, a house above all, the game draws by numbers of its own and
// not by a command the card fills. So the processor knows how large it is and
// hands its pieces out itself, a dispatch for each draw, which costs the card a
// tenth of what a dispatch does that it has to read first. The two looks at such
// draws are compiled on their own, with ALONE set.
//
// The mod ships it compiled, one file for each entry point. After a change
// here those files have to be compiled and signed again. The test that holds
// them against this source then prints the lines that belong in check.digests.

#define ROOT \
    "RootConstants(num32BitConstants=11, b0)," \
    "CBV(b1), CBV(b2)," \
    "SRV(t0), SRV(t1), SRV(t2), SRV(t3), SRV(t4), SRV(t5), SRV(t6)," \
    "UAV(u0), UAV(u1), UAV(u2), UAV(u3), UAV(u4), UAV(u5), UAV(u6), UAV(u7)," \
    "DescriptorTable(SRV(t0, space=1))," \
    "CBV(b3)," \
    "DescriptorTable(CBV(b0, space=2, numDescriptors=unbounded, flags=DESCRIPTORS_VOLATILE))," \
    "SRV(t7)"

// The triangles one group looks at, and each of its threads.
static const uint PART = 256;
static const uint THREADS = 64;
static const uint EACH = PART / THREADS;
static const uint MASK_WORDS = PART / 32;

// The triangles that share a box, counted from the start of the model's list.
// A piece starts anywhere in there, so it may lie in one block more.
static const uint BLOCK = 32;
static const uint BOX_BYTES = 24;

// The bytes of one of the game's commands and of the work of one draw.
static const uint COMMAND_BYTES = 32;
static const uint WORK_BYTES = 48;

// Where the totals stand in the counts.
static const uint WORDS_TAKEN = 0;
static const uint WORK_FOUND = 4;
static const uint TRIANGLES_SEEN = 8;
static const uint TRIANGLES_GUESSED = 12;
static const uint TRIANGLES_ADDED = 16;
static const uint MASKS_TAKEN = 20;
static const uint GROUPS_ASKED = 24;
static const uint GROUPS_GUESSED = 28;
static const uint GROUPS_LOOKED = 32;
static const uint SENT_BACK = 36;
static const uint WITHOUT_PARTNER = 40;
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

// How the game draws the view, a bit each. The second look is compiled twice,
// once with PLAIN set for a view with neither, since the questions alone cost
// it 0.06 of its 1.01 ms.
static const uint SEVERAL_SAMPLES = 1;
static const uint BOTH_EYES = 2;
#ifdef PLAIN
#define WAYS 0
#else
#define WAYS ways
#endif

// Set in the stride of a draw whose pixels take their samples by the number of
// a triangle in its command, as the game has its leaves do. Under another
// number a leaf covers other samples, so one that changed from frame to frame
// would have the leaf flicker.
static const uint BY_NUMBER = 1u << 31;

// Set there where a draw's list has numbers of 32 bits, which only a thing that
// stands once may have. The bytes of a corner stand below.
static const uint WIDE = 1u << 30;
static const uint STRIDE = 0xffff;

// What the numbers of one piece may lie apart, since the check's own list has 16
// bits for each.
static const uint FARTHEST_APART = 0xffff;

#ifdef ALONE
static const bool IS_ALONE = true;
#else
static const bool IS_ALONE = false;
#endif

// Where the colour of a corner stands behind the start of the corner.
static const uint COLOUR = 20;

// The table that finds a draw of the depth pass by what it draws stands
// first in the keys, a power of two of places, then the key of each draw.
static const uint SLOTS = 8192;
static const uint KEY_BYTES = 32;

// What each piece showed stands in a table of its own, a power of two of
// places. Each has a word with the piece's name in the upper 24 bits and the
// number of the frame that wrote it in the others, then a bit for each
// triangle. A piece has two places to choose from.
static const uint PLACES = 65536;
static const uint PLACE_BYTES = 4 + MASK_WORDS * 4;
static const uint NOWHERE = ~0u;

// What no program bends that the check knows may stand elsewhere than its model
// says by this much, for each metre a second of the game's wind and with its
// gusts, and never by less than the room below.
static const float SWAY_BY_WIND = 0.75;
static const float SWAY_AT_LEAST = 0.3;

// The card snaps a corner to a 256th of a pixel.
static const float SNAP_PIXELS = 0.02;

// How far beside a triangle the middle of a pixel may lie that still counts as
// covered, in pixels, and how far a sample or a texel's edge lies from the
// middle at most, in texels.
static const float BESIDE = 0.0625;
static const float HALF_ACROSS = 0.7072;

// How much nearer than the depth a triangle counts as lying on it.
static const float ON_IT = 1.002;

// What comes nearer to the camera than this many metres is drawn unasked.
static const float NEAREST = 0.05;

// How many texels wide and high a triangle is where it is held against them
// one by one. In the lab's corn four won the most, and in its forest too.
static const uint FINE = 4;

// What the game asks for with a draw of a thing that stands once, as Direct3D
// takes it.
struct Asked
{
    uint corners;
    uint times;
    uint first;
    uint base;
    uint firstTime;
};

struct DepthDraw
{
    uint2 vertices;
    uint2 indices;
    // The things it is for, or the own values of the one that stands once.
    uint2 list;
    // Where its command lies, or nowhere for a thing that stands once.
    uint command;
    uint stride;
    uint firstGuess;
    uint mostGuess;
    uint firstLook;
    uint mostLook;
    // The entry of the game's heap that says what the wind does to it, or
    // nowhere.
    uint wind;
    // For a thing that stands once, and which of all their pieces is its first.
    Asked asked;
    uint firstPiece;
    // How far behind the start of its list the boxes around its triangles
    // start, nought where it has none.
    uint boxes;
};

struct MainDraw
{
    uint2 indices;
    // As in the depth pass, for a thing that stands once.
    uint2 values;
    uint command;
    uint first;
    uint most;
    Asked asked;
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
    // Counts the frames, as far as eight bits go.
    uint frameNumber;
    uint ways;
    // The lower half of the address the own values are read from, how many
    // pieces have a place for their notes, and how many are looked at, of all
    // things that stand once.
    uint valuesFrom;
    uint piecesAlone;
    uint groupsAlone;
};

// The game's own values for the frame, as far as they are read here.
cbuffer Frame : register(b1)
{
    uint4 unusedFrame0[15];
    float3 windDirection;
    float windStrength;
    float windTime;
    // How strong its gusts are, how often they come, and how far it turns.
    float windGusts;
    float windGustsOften;
    float windTurns;
    float unusedWindBefore;
    // Where it ends, and one over how far before that it starts to fade.
    float windEndsAt;
    float windFades;
};

// The game's own values for the pass, as far as they are read here. All
// matrices take a place relative to this frame's camera, and the last two are
// the right eye's where both are drawn at once.
cbuffer Pass : register(b2)
{
    uint4 unusedPass0;
    float4x4 unusedViewProjection;
    float4x4 view;
    float4x4 unusedViewBefore;
    float4x4 projection;
    float4x4 unusedPlain;
    float4x4 unusedProjectionBefore;
    uint4 unusedPass1[8];
    float3 cameraInWorld;
    float unusedPass2;
    float3 eye;
    float unusedPass3;
    uint4 unusedPass4[71];
    float4x4 viewRight;
    float4x4 projectionRight;
};

// The game's own values for the model of a draw, as far as they are read
// here, the box it stands in.
cbuffer Model : register(b3)
{
    uint4 unusedModel[10];
    float4 boxFrom;
    float4 boxTo;
};

// What the wind does to a material. How far a corner sways, when, and how much
// it flutters are each a number and the colour of the corner it goes by, red,
// green, blue or alpha, or no colour for 4.
struct Bending
{
    float strength;
    float often;
    int swaysBy;
    float sways;
    int startsBy;
    float starts;
    int fluttersBy;
    float flutters;
    // How alike all of a plant's corners sway.
    float stiffness;
    // How much less the lower ones do, and between which parts of its height.
    float byHeight;
    float heightFrom;
    float heightTo;
};

ConstantBuffer<Bending> bendings[] : register(b0, space2);

StructuredBuffer<DepthDraw> depthTable : register(t0);
ByteAddressBuffer commands : register(t1);
ByteAddressBuffer vertices : register(t2);
ByteAddressBuffer indices : register(t3);
ByteAddressBuffer list : register(t4);
ByteAddressBuffer rows : register(t5);
StructuredBuffer<MainDraw> mainTable : register(t6);
// The own values of all things that stand once, wherever they lie behind the
// first of them.
ByteAddressBuffer ownValues : register(t7);
ByteAddressBuffer things : register(t0, space1);

RWByteAddressBuffer corners : register(u0);
RWByteAddressBuffer drawn : register(u1);
RWByteAddressBuffer counts : register(u2);
RWByteAddressBuffer work : register(u3);
globallycoherent RWByteAddressBuffer levels : register(u4);
RWByteAddressBuffer masks : register(u5);
RWByteAddressBuffer keys : register(u6);
RWByteAddressBuffer shown : register(u7);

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

// How often a command draws each of its things.
uint eyesDrawn()
{
    return WAYS & BOTH_EYES ? 2 : 1;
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

// The depth so far, the picture itself copied row by row.
float depthOf(uint2 whole, uint level, uint2 texel)
{
    if (level != 0)
        return asfloat(levels.Load(levelAt(whole, level, texel)));
    uint pitch = (pictureSize().x * 4 + 255) & ~255;
    return asfloat(rows.Load(texel.y * pitch + texel.x * 4));
}

// Empties the totals and the table that finds a draw.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void startMain(uint3 id : SV_DispatchThreadID)
{
    uint at = id.x * 4;
    if (at < TOTALS_BYTES)
        // what the processor hands out itself is counted here
        counts.Store(at, at == MASKS_TAKEN ? piecesAlone * MASK_WORDS : at == GROUPS_ASKED ? groupsAlone : 0);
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

// How many corners a draw asks for and how often, which one is its first and
// what is added to each. The card worked it out for a command.
uint4 askedFor(uint command, Asked own)
{
    if (command == NOWHERE)
        return uint4(own.corners, own.times, own.first, own.base);
    return commands.Load4(command + 8);
}

// Where the own values of a thing that stands once start with its place, the
// first three rows of a matrix. Each pass has a copy of them.
uint placeAt(uint2 values)
{
    return values.x - valuesFrom;
}

// The key of a draw, worked out by a whole group. A thing that stands once is
// known by its place, to the last bit.
Key keyOf(uint2 indicesAt, uint command, uint4 asked, uint2 values, uint thread)
{
    bool alone = command == NOWHERE;
    uint firstThing = alone ? 0 : commands.Load(command + 24);
    if (thread == 0)
        sums = 0;
    GroupMemoryBarrierWithGroupSync();
    uint3 own = 0;
    uint count = alone ? 0 : asked.y / eyesDrawn();
    [loop] for (uint nth = thread; nth < count; nth += THREADS)
    {
        uint2 entry = list.Load2((firstThing + nth) * 8);
        uint once = mixed(entry.x + mixed(entry.y));
        own += uint3(1, once, mixed(once ^ 0x9e3779b9));
    }
    if (alone && thread == 0)
    {
        own = uint3(1, 0, 0x9e3779b9);
        [loop] for (uint row = 0; row < 3; ++row)
        {
            uint4 numbers = ownValues.Load4(placeAt(values) + row * 16);
            [unroll] for (uint i = 0; i < 4; ++i)
            {
                own.y = mixed(own.y + numbers[i]);
                own.z = (own.z ^ numbers[i]) * 0x01000193 + (own.z >> 15);
            }
        }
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
    bool alone = draw.command == NOWHERE;
    uint4 asked = askedFor(draw.command, draw.asked);
    Key key = keyOf(draw.indices, draw.command, asked, draw.list, thread);
    if (thread != 0)
        return;
    uint2 indicesAndThings = asked.xy;
    indicesAndThings.y /= eyesDrawn();
    uint parts = (indicesAndThings.x / 3 + PART - 1) / PART;
    uint groups = parts * indicesAndThings.y;
    // a thing that stands once has its place for the notes already
    uint maskFrom = draw.firstPiece * MASK_WORDS;
    if (groups != 0 && !alone)
        counts.InterlockedAdd(MASKS_TAKEN, groups * MASK_WORDS, maskFrom);
    // the most groups a dispatch may have, and no more than there are masks for
    bool whole = groups > 65535 || maskFrom + groups * MASK_WORDS > mostMasks;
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
    uint ignored;
    counts.InterlockedAdd(TRIANGLES_SEEN, indicesAndThings.x / 3 * indicesAndThings.y, ignored);
    // the processor hands that out
    if (alone)
        return;
    uint nth;
    counts.InterlockedAdd(WORK_FOUND, 1, nth);
    counts.InterlockedAdd(GROUPS_ASKED, groups, ignored);
    work.Store4(nth * WORK_BYTES, uint4(group.x, draw.vertices, draw.indices.x));
    // the game's command starts with where the model's values lie
    uint2 model = commands.Load2(draw.command);
    work.Store4(nth * WORK_BYTES + 16, uint4(draw.indices.y, draw.list, model.x));
    work.Store4(nth * WORK_BYTES + 32, uint4(model.y, groups, 1, 1));
}

uint cornerAt(uint index)
{
    uint word = indices.Load((index * 2) & ~3);
    return (index & 1) ? word >> 16 : word & 0xffff;
}

// A piece of 256 triangles of one thing, which is what a group looks at.
struct Piece
{
    // What the game's command has for all pieces of a draw.
    uint2 constants;
    uint base;
    // Where its first index stands, and how many triangles it has.
    uint firstIndex;
    uint triangles;
    // Whether its numbers have 32 bits.
    bool wide;
    // The thing's number in the list and what stands there. One that stands
    // once has a name of its own in the place of the first.
    uint thing;
    uint2 entry;
    // Where the guess notes what it draws of it.
    uint maskAt;
    // What it is known by, and the two places it may be kept at.
    uint name;
    uint2 places;
};

// The place of a thing that stands once, from the camera as the game has it.
float3 standsAt(DepthDraw draw)
{
    uint own = placeAt(draw.list);
    return asfloat(uint3(ownValues.Load(own + 12), ownValues.Load(own + 28), ownValues.Load(own + 44)));
}

// What such a thing is known by from one frame to the next, the cube of 2 m it
// stands in. Its place from the camera changes with every frame, and in the
// world by a rounding. So no cube ends at a whole or half metre, where houses
// like to stand. Two alike in one cube only guess worse.
uint nameOf(DepthDraw draw)
{
    int3 cube = (int3)floor((standsAt(draw) + cameraInWorld) * 0.5 + 0.37);
    return mixed(cube.x + mixed(cube.y + mixed(cube.z)));
}

Piece pieceOf(DepthDraw draw, uint group)
{
    uint4 asked = askedFor(IS_ALONE ? NOWHERE : draw.command, draw.asked);
    uint triangles = asked.x / 3;
    uint parts = (triangles + PART - 1) / PART;
    uint part = group % parts;
    Piece piece;
    piece.base = asked.w;
    piece.firstIndex = asked.z + part * PART * 3;
    piece.triangles = min(triangles - part * PART, PART);
    if (IS_ALONE)
    {
        // its command is a plain draw and carries nothing else
        piece.constants = 0;
        piece.wide = draw.stride & WIDE;
        piece.thing = draw.asked.firstTime;
        piece.entry = uint2(nameOf(draw) << 8, 0);
    }
    else
    {
        piece.constants = commands.Load2(draw.command);
        piece.wide = false;
        piece.thing = commands.Load(draw.command + 24) + group / parts;
        piece.entry = list.Load2(piece.thing * 8);
    }
    piece.maskAt = (keys.Load(keyAt(which) + 28) + group * MASK_WORDS) * 4;
    uint once = mixed((piece.entry.x >> 8) + mixed(draw.indices.x + mixed(piece.firstIndex)));
    // never nought, which is an empty place
    piece.name = (mixed(once ^ 0x9e3779b9) & ~0xff) | 0x100;
    piece.places = uint2(once % PLACES, (once >> 16) % PLACES) * PLACE_BYTES;
    return piece;
}

uint3 cornersOf(Piece piece, uint triangle_)
{
    uint index = piece.firstIndex + triangle_ * 3;
    if (piece.wide)
        return indices.Load3(index * 4);
    return uint3(cornerAt(index), cornerAt(index + 1), cornerAt(index + 2));
}

// Whether each triangle of a draw has to keep the number it has in its piece.
bool keepsNumbers(DepthDraw draw)
{
    return (WAYS & SEVERAL_SAMPLES) && (draw.stride & BY_NUMBER);
}

// Where it stands what the piece showed, or nowhere.
uint knownAt(Piece piece)
{
    [unroll] for (uint i = 0; i < 2; ++i)
        if ((shown.Load(piece.places[i]) & ~0xff) == piece.name)
            return piece.places[i];
    return NOWHERE;
}

// Where it may be kept, its own place or else one nobody wrote to in this
// frame or in the last.
uint placeFor(Piece piece)
{
    uint known = knownAt(piece);
    if (known != NOWHERE)
        return known;
    [unroll] for (uint i = 0; i < 2; ++i)
    {
        uint held = shown.Load(piece.places[i]);
        if (held == 0 || ((frameNumber - held) & 0xff) > 1)
            return piece.places[i];
    }
    return NOWHERE;
}

// One eye, or the one camera there is, with the part of the picture that is
// its own, which starts so many pixels from the left.
struct Eye
{
    float4x4 projects;
    uint left;
    float2 size;
};

// What a triangle shows, that it may, that it surely does, and that it may or
// that at least the box around it is not hidden.
static const uint MAY = 1;
static const uint SURELY = 2;
static const uint NEARLY = 4;

// Where a point of an eye's picture lies in the whole one, in pixels.
float2 inPixels(float2 own, Eye eye_)
{
    return float2(own.x * 0.5 + 0.5, 0.5 - own.y * 0.5) * eye_.size + float2(eye_.left, 0);
}

// Whether a triangle covers any texel that does not hide it, on the finest
// level where it lies in no more than a few. Its corners are in pixels, it may
// lie `beside` that by so many, and it is this near at the nearest. Most of a
// corn field's leaves are slivers that no pixel's middle lies in.
bool reaches(float2 a, float2 b, float2 c, float beside, int2 first, int2 last, float depth, uint2 whole)
{
    uint span = (uint)max(last.x - first.x, last.y - first.y);
    uint level = span < FINE ? 0 : firstbithigh(span / FINE) + 1;
    float texel = 1u << level;
    if (level != 0 || (WAYS & SEVERAL_SAMPLES))
        beside += HALF_ACROSS * texel;
    float2 u = b - a;
    float2 v = c - b;
    float2 w = a - c;
    float turn = u.x * v.y - u.y * v.x < 0 ? -1 : 1;
    float3 give = -beside * float3(length(u), length(v), length(w));
    int2 from = first >> level;
    int2 to = last >> level;
    for (int y = from.y; y <= to.y; ++y)
        for (int x = from.x; x <= to.x; ++x)
        {
            float2 at = (float2(x, y) + 0.5) * texel;
            // how far inside of each edge that lies, times the edge's length
            float3 inside = float3(u.x * (at.y - a.y) - u.y * (at.x - a.x), v.x * (at.y - b.y) - v.y * (at.x - b.x), w.x * (at.y - c.y) - w.y * (at.x - c.x)) * turn;
            if (all(inside >= give) && depth >= depthOf(whole, level, uint2(x, y)))
                return true;
        }
    return false;
}

// How far something may lie beside where its corners say, in pixels, where it
// is this near at the nearest and may sway by up to `room` metres.
float2 roomInPixels(float room, float nearest, Eye own)
{
    float2 focal = float2(own.projects[0].x, own.projects[1].y) * own.size * 0.5;
    return room * focal / nearest;
}

// The first and the last pixel of an eye's picture that something may cover
// which lies between these two of its points, with the higher y above, and
// reaches `grow` pixels farther. Answers whether there is any.
bool pixelsOf(float2 low, float2 high, float2 grow, Eye own, out int2 first, out int2 last)
{
    float2 size = own.size;
    float2 from = float2(low.x * 0.5 + 0.5, 0.5 - high.y * 0.5) * size - grow;
    float2 to = float2(high.x * 0.5 + 0.5, 0.5 - low.y * 0.5) * size + grow;
    // the ones whose middle lies in between, or any of it where there are
    // several samples, which lie all over the pixel
    first = (int2)ceil(max(from, 0) - 0.5);
    last = (int2)floor(min(to, size) - 0.5);
    if (WAYS & SEVERAL_SAMPLES)
    {
        first = (int2)floor(max(from, 0));
        last = (int2)ceil(min(to, size)) - 1;
    }
    bool isAny = !(any(to < 0) || any(from > size)) && !any(first > last);
    first.x += own.left;
    last.x += own.left;
    return isAny;
}

// The farthest depth in all of these pixels and maybe some around them, or
// less than any where they are more than the levels tell of.
float farthestIn(int2 first, int2 last, uint2 whole)
{
    uint span = (uint)max(last.x - first.x, last.y - first.y);
    uint level = span == 0 ? 0 : firstbithigh(span) + 1;
    if (level > mostLevels(whole))
        return -1;
    uint2 f = (uint2)first >> level;
    uint2 l = (uint2)last >> level;
    return min(min(depthOf(whole, level, f), depthOf(whole, level, l)),
        min(depthOf(whole, level, uint2(f.x, l.y)), depthOf(whole, level, uint2(l.x, f.y))));
}

// The depth of a distance, as the projection makes it, and a little nearer.
float depthFrom(float nearest, Eye own)
{
    return (own.projects[2].z / own.projects[2].w + own.projects[3].z / nearest) * ON_IT;
}

// Whether any of the triangle may show to an eye, or nearly, its corners as
// the vertex shader gives them out but for a sway of up to `room` metres.
uint showsWith(float4 a, float4 b, float4 c, float room, Eye own, uint2 whole)
{
    if (max(a.w, max(b.w, c.w)) + room < 0)
        return 0;
    float nearest = min(a.w, min(b.w, c.w)) - room;
    if (nearest <= NEAREST)
        return MAY | NEARLY;
    float2 p = a.xy / a.w;
    float2 q = b.xy / b.w;
    float2 r = c.xy / c.w;
    float2 grow = roomInPixels(room, nearest, own);
    int2 first, last;
    if (!pixelsOf(min(p, min(q, r)), max(p, max(q, r)), grow + SNAP_PIXELS, own, first, last))
        return 0;
    float farthest = farthestIn(first, last, whole);
    if (farthest < 0)
        return MAY | NEARLY;
    float depth = depthFrom(nearest, own);
    // most are hidden and end here, before the dearer question
    if (depth < farthest)
        return 0;
    float beside = BESIDE + (room == 0 ? 0 : length(grow));
    bool shows = reaches(inPixels(p, own), inPixels(q, own), inPixels(r, own), beside, first, last, depth, whole);
    return shows ? MAY | NEARLY : NEARLY;
}

uint shownTo(float3 stands[3], float4x4 sees, Eye own, float room, uint2 whole)
{
    float4 clip[3];
    [unroll] for (uint i = 0; i < 3; ++i)
        clip[i] = mul(mul(float4(stands[i], 1), sees), own.projects);
    uint shows = showsWith(clip[0], clip[1], clip[2], room, own, whole);
    if (!(shows & MAY))
        return shows;
    // what only a sway may bring out is not sure
    bool surely = room == 0 || (showsWith(clip[0], clip[1], clip[2], 0, own, whole) & MAY);
    return surely ? shows | SURELY : shows;
}

// How many triangles its command has, the ones left out among them where each
// keeps its number, and how many of those are drawn.
groupshared uint found;
groupshared uint drawnOfIt;
groupshared uint firstWord;
groupshared uint hasRoom;
// The lowest and the highest number of a corner that is kept, where a number may
// have 32 bits.
groupshared uint lowest;
groupshared uint highest;
// The corners that are kept, two to a word, or one where a number may have 32
// bits.
#ifdef ALONE
groupshared uint numbered[PART * 3];
static const uint CORNERS_A_THREAD = PART * 3 / THREADS;
#else
groupshared uint numbered[PART * 3 / 2];
static const uint CORNERS_A_THREAD = PART * 3 / 2 / THREADS;
#endif
// A bit for each triangle of the piece, the ones the guess draws or drew, and
// the ones that surely show.
groupshared uint noted[MASK_WORDS];
groupshared uint showing[MASK_WORDS];
// And one for each block it lies in, the ones whose box may show.
groupshared uint openBlocks;

// Empties what a group shares, but for the notes.
void startGroup(uint thread)
{
    if (thread == 0)
    {
        found = 0;
        drawnOfIt = 0;
        lowest = NOWHERE;
        highest = 0;
        openBlocks = 0;
    }
    if (thread < MASK_WORDS)
        showing[thread] = 0;
    [unroll] for (uint clear = 0; clear < CORNERS_A_THREAD; ++clear)
        numbered[thread * CORNERS_A_THREAD + clear] = IS_ALONE ? NOWHERE : 0;
}

// Keeps the number of a corner at its place among those of the piece.
void putCorner(uint place, uint corner)
{
#ifdef ALONE
    numbered[place] = corner;
#else
    InterlockedOr(numbered[place >> 1], corner << ((place & 1) * 16));
#endif
}

// Two of them as a word of the check's list, which counts from the lowest. Where
// nothing was kept all three corners of a triangle are nought.
uint twoCorners(uint word, uint low)
{
#ifdef ALONE
    uint first = numbered[word * 2];
    uint second = numbered[word * 2 + 1];
    return (first == NOWHERE ? 0 : first - low) | (second == NOWHERE ? 0 : second - low) << 16;
#else
    return numbered[word];
#endif
}

// Writes the triangles all threads of a group keep into the list of corners,
// with a command that draws them. Where they are to stay, each goes to the
// place of its number in the piece, and what is left out between them is a
// triangle with one corner three times, which the card drops at once.
void handOut(DepthDraw draw, Piece piece, uint thread, uint3 keep[EACH], uint numbers[EACH], uint kept, bool stay, bool guess)
{
    uint before = 0;
    if (kept && stay)
    {
        uint ignoredToo;
        InterlockedMax(found, numbers[kept - 1] + 1);
        InterlockedAdd(drawnOfIt, kept, ignoredToo);
    }
    else if (kept)
        InterlockedAdd(found, kept, before);
    uint least = NOWHERE;
    uint most = 0;
    [loop] for (uint k = 0; k < kept * 3; ++k)
    {
        uint own = (stay ? numbers[k / 3] : before + k / 3) * 3 + k % 3;
        uint corner = keep[k / 3][k % 3];
        putCorner(own, corner);
        least = min(least, corner);
        most = max(most, corner);
    }
    if (piece.wide && kept)
    {
        InterlockedMin(lowest, least);
        InterlockedMax(highest, most);
    }
    GroupMemoryBarrierWithGroupSync();

    uint words = (found * 3 + 1) / 2;
    // the check's list has 16 bits a number, so it starts at the lowest of them
    uint low = piece.wide && found ? lowest : 0;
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
            bool near = !piece.wide || highest - lowest <= FARTHEST_APART;
            hasRoom = fits && placed && near;
            if (placed)
            {
                // with no corners it draws nothing, where one of an older frame may stand
                uint own = ((guess ? draw.firstGuess : draw.firstLook) + slot) * COMMAND_BYTES;
                drawn.Store4(own, uint4(piece.constants, hasRoom ? found * 3 : 0, eyesDrawn()));
                drawn.Store4(own + 16, uint4(taken * 2, piece.base + low, piece.thing, 0));
            }
            if (!guess && !hasRoom)
                counts.InterlockedOr(countsOf(which) + LOST, 1, ignored);
            counts.InterlockedAdd(guess ? TRIANGLES_GUESSED : TRIANGLES_ADDED, stay ? drawnOfIt : found, ignored);
        }
        counts.InterlockedAdd(guess ? GROUPS_GUESSED : GROUPS_LOOKED, 1, ignored);
    }
    GroupMemoryBarrierWithGroupSync();

    if (hasRoom)
        [loop] for (uint w = thread * 6; w < min(thread * 6 + 6, words); ++w)
            corners.Store((firstWord + w) * 4, twoCorners(w, low));
}

// Draws of one piece what showed of it in the frame before, and notes that. It
// looks at nothing, so a piece nothing is known of is left to the second look.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void guessMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    DepthDraw draw = depthTable[which];
    Piece piece = pieceOf(draw, group.x);
    startGroup(thread);
    if (thread < MASK_WORDS)
    {
        uint known = knownAt(piece);
        noted[thread] = known == NOWHERE ? 0 : shown.Load(known + 4 + thread * 4);
    }
    GroupMemoryBarrierWithGroupSync();

    uint3 keep[EACH];
    uint numbers[EACH];
    uint kept = 0;
    // the notes may be another model's, which has more triangles
    [loop] for (uint i = thread; i < piece.triangles; i += THREADS)
        if (noted[i / 32] >> (i % 32) & 1)
        {
            numbers[kept] = i;
            keep[kept++] = cornersOf(piece, i);
        }
    handOut(draw, piece, thread, keep, numbers, kept, keepsNumbers(draw), true);
    // what it has no room for is left to the second look
    if (thread < MASK_WORDS)
        masks.Store(piece.maskAt + thread * 4, hasRoom ? noted[thread] : 0);
}

// Keeps what surely shows of a piece for the guess of the next frame.
void keepShown(Piece piece)
{
    uint4 low = uint4(showing[0], showing[1], showing[2], showing[3]);
    uint4 high = uint4(showing[4], showing[5], showing[6], showing[7]);
    if (any(low | high))
    {
        uint own = placeFor(piece);
        if (own == NOWHERE)
            return;
        shown.Store(own, piece.name | (frameNumber & 0xff));
        shown.Store4(own + 4, low);
        shown.Store4(own + 20, high);
        return;
    }
    uint known = knownAt(piece);
    if (known != NOWHERE)
        shown.Store(known, 0);
}

static const float FULL_TURN = 6.28318548;

// The wind where a thing stands, the same for all of its corners.
struct Breeze
{
    float3 along;
    float3 beside;
    // Where its sway is in time, and how far it goes.
    float beat;
    float strength;
    // How much of the wind is left this far away.
    float share;
};

groupshared Breeze breeze;

// An angle less all of its whole turns.
float withinATurn(float angle)
{
    return angle - floor(angle * 0.159154937) * FULL_TURN;
}

// The wind at a thing that stands here in the world, as the game's programs
// for plants work it out.
Breeze breezeAt(float2 place, float away, Bending own)
{
    float swing = withinATurn(dot(place, float2(0.379, 0.523)));
    float turn = windTurns * (0.6 * sin(0.11 * swing + 0.149 * windTime) + 0.4 * sin(0.317 * windTime + 1.9));
    float s, c;
    sincos(turn, s, c);
    float wave = windTime * windGustsOften - withinATurn(0.045 * dot(place, windDirection.xz));
    float gust = saturate(0.5 + 0.5 * (0.5 * sin(wave) + 0.3 * sin(wave * 2.317 + 1.3) + 0.2 * sin(wave * 0.531 + 4.1)));
    gust = gust * gust * gust;
    Breeze b;
    b.along = float3(windDirection.x * c + windDirection.z * s, windDirection.y * c, windDirection.z * c - windDirection.x * s);
    b.beside = float3(b.along.z, -windDirection.y * s, -b.along.x);
    b.beat = swing + windTime * own.often + windGusts * 2 * gust;
    b.strength = own.strength * windStrength * (1 + windGusts * (2.6 * gust - 0.6));
    b.share = saturate((windEndsAt - away) * windFades);
    return b;
}

// What each corner's colour says of one thing, times how much of it there is.
// The card hands the game's program a colour from 0 to 1, and that divides it
// by 255 once more.
float3 byColour(uint3 colours, int by, float much)
{
    // red, green, blue and alpha from the lowest byte on, red for any other
    uint from = by >= 1 && by <= 3 ? by * 8 : 0;
    return by == 4 ? much : (colours >> from & 0xff) / (255.0 * 255.0) * much;
}

// Moves the corners of a triangle of a thing that stands at `at` to where the
// game's programs for plants put them in the wind.
void bend(inout float3 stands[3], float3 at, float3 highs, uint3 colours, Bending own)
{
    float3 height = saturate((highs - boxFrom.y) / max(boxTo.y - boxFrom.y, 0.001));
    if (own.heightTo > own.heightFrom)
        height = saturate((height - own.heightFrom) / (own.heightTo - own.heightFrom));
    float3 share = (1 + own.byHeight * (height - 1)) * breeze.share;
    float3 sways = byColour(colours, own.swaysBy, own.sways) * share;
    float3 flutters = byColour(colours, own.fluttersBy, own.flutters) * share;
    float3 x = float3(stands[0].x, stands[1].x, stands[2].x) - at.x;
    float3 y = float3(stands[0].y, stands[1].y, stands[2].y) - at.y;
    float3 z = float3(stands[0].z, stands[1].z, stands[2].z) - at.z;
    float3 beat = breeze.beat + byColour(colours, own.startsBy, own.starts) * FULL_TURN;
    beat += (1 - own.stiffness) * (0.31 * x + 0.13 * y + 0.27 * z);
    float3 main = sways * (0.55 * sin(beat) + 0.45 * sin(beat * 0.731 + 1.3) + 0.35);
    float3 across = sways * 0.6 * sin(beat * 1.279 + 2.1);
    float3 quick = flutters * 0.25 * (0.6 * sin(beat * 4.271) + 0.4 * sin(beat * 6.913 + 1.7));
    [unroll] for (uint i = 0; i < 3; ++i)
    {
        float3 moved = breeze.along * main[i] + breeze.beside * (across[i] + quick[i] * 0.5);
        moved.y += quick[i] * 0.8;
        moved *= breeze.strength;
        // what leans over stands a little lower
        moved.y -= 0.5 * dot(moved.xz, moved.xz);
        stands[i] += moved;
    }
}

// How far `bend` may take a corner of a plant at most. A wave is 1 at the
// highest, so a sway goes 1.35 of its strength along the wind and 0.6 beside
// it, and a flutter 0.125 beside it and 0.2 up.
float mostBent(Bending own)
{
    float sways = abs(own.sways) / (own.swaysBy == 4 ? 1 : 255);
    float flutters = abs(own.flutters) / (own.fluttersBy == 4 ? 1 : 255);
    float share = max(1, abs(1 - own.byHeight));
    float strength = abs(own.strength * windStrength) * (1 + 2 * windGusts);
    float far = strength * share * ((1.95 * sways + 0.125 * flutters) * max(1, length(windDirection)) + 0.2 * flutters);
    // and as much lower as `bend` takes what leans over
    return far + 0.5 * far * far;
}

// Whether a box that stands so may show to an eye, with this much room around
// it. It covers all that is in it and is as near as the nearest of that, so it
// never hides what would show by itself.
bool boxMayShow(float3 low, float3 high, float3 rowX, float3 rowY, float3 rowZ, float3 at, float room, float4x4 sees, Eye own, uint2 whole)
{
    float nearest = 1e30;
    float farthest = -1e30;
    float2 from = 1e30;
    float2 to = -1e30;
    [unroll] for (uint i = 0; i < 8; ++i)
    {
        float3 corner = float3(i & 1 ? high.x : low.x, i & 2 ? high.y : low.y, i & 4 ? high.z : low.z);
        float3 stands = float3(dot(rowX, corner), dot(rowY, corner), dot(rowZ, corner)) + at;
        float4 clip = mul(mul(float4(stands, 1), sees), own.projects);
        nearest = min(nearest, clip.w);
        farthest = max(farthest, clip.w);
        from = min(from, clip.xy / clip.w);
        to = max(to, clip.xy / clip.w);
    }
    nearest -= room;
    if (farthest + room < 0)
        return false;
    if (nearest <= NEAREST)
        return true;
    int2 first, last;
    if (!pixelsOf(from, to, roomInPixels(room, nearest, own) + SNAP_PIXELS, own, first, last))
        return false;
    return !(depthFrom(nearest, own) < farthestIn(first, last, whole));
}

// The number of the lowest bit that is set but for so many before it.
uint setBit(uint bits, uint before)
{
    [loop] for (uint i = 0; i < before; ++i)
        bits &= bits - 1;
    return firstbitlow(bits);
}

// Holds all triangles of one piece against the depth so far, and draws the
// ones that may show and the guess left out. The boxes they lie in go first,
// where the model has some, and what lies in a hidden one is not even read.
[RootSignature(ROOT)]
[numthreads(THREADS, 1, 1)]
void lookMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    DepthDraw draw = depthTable[which];
    Piece piece = pieceOf(draw, group.x);
    startGroup(thread);
    if (thread < MASK_WORDS)
        noted[thread] = masks.Load(piece.maskAt + thread * 4);
    uint thing = (piece.entry.x >> 8) * 32;
    uint4 place = IS_ALONE ? 0 : things.Load4(thing);
    float3 at = IS_ALONE ? standsAt(draw) : asfloat(place.xyz) - cameraInWorld;
    float away = distance(at, eye);
    // a thing that turns to the camera by itself is drawn whole
    bool turns = !IS_ALONE && (piece.entry.y & 7) != 0;
    bool bends = !IS_ALONE && draw.wind != NOWHERE && !turns;
    if (thread == 0 && bends)
        breeze = breezeAt(asfloat(place.xz), away, bendings[draw.wind]);
    GroupMemoryBarrierWithGroupSync();

    float3 rowX;
    float3 rowY;
    float3 rowZ;
    if (IS_ALONE)
    {
        uint own = placeAt(draw.list);
        rowX = asfloat(ownValues.Load3(own));
        rowY = asfloat(ownValues.Load3(own + 16));
        rowZ = asfloat(ownValues.Load3(own + 32));
    }
    else
    {
        uint4 shape = things.Load4(thing + 16);
        float4 q = float4(f16tof32(shape.x >> 16), f16tof32(shape.x & 0xffff), f16tof32(shape.y >> 16), f16tof32(shape.y & 0xffff));
        float3 scale = float3(f16tof32(shape.z >> 16), f16tof32(shape.z & 0xffff), f16tof32(shape.w >> 16));
        rowX = float3(1 - 2 * (q.y * q.y + q.z * q.z), 2 * (q.x * q.y - q.w * q.z), 2 * (q.w * q.y + q.x * q.z)) * scale;
        rowY = float3(2 * (q.w * q.z + q.x * q.y), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z - q.w * q.x)) * scale;
        rowZ = float3(2 * (q.x * q.z - q.w * q.y), 2 * (q.w * q.x + q.y * q.z), 1 - 2 * (q.x * q.x + q.y * q.y)) * scale;
    }

    // what stands once has the program that puts a corner where its place says
    bool sways = !IS_ALONE && !bends && away < windEndsAt;
    float room = sways ? max(SWAY_AT_LEAST, SWAY_BY_WIND * windStrength * (1 + 2 * windGusts)) : 0;
    uint2 size = pictureSize();
    uint2 whole = roundUp(size);
    size.x /= eyesDrawn();
    Eye left = { projection, 0, size };
    Eye right = { projectionRight, size.x, size };

    // the boxes are of the corners as the list itself numbers them
    bool boxed = draw.boxes != 0 && !turns && piece.base == 0 && piece.firstIndex % 3 == 0;
    uint firstTriangle = boxed ? piece.firstIndex / 3 : 0;
    uint before = firstTriangle % BLOCK;
    if (thread * BLOCK < before + piece.triangles)
    {
        bool opens = !boxed;
        if (boxed)
        {
            uint box = draw.boxes + (firstTriangle / BLOCK + thread) * BOX_BYTES;
            float3 low = asfloat(indices.Load3(box));
            float3 high = asfloat(indices.Load3(box + 12));
            float around = bends ? mostBent(bendings[draw.wind]) : room;
            opens = boxMayShow(low, high, rowX, rowY, rowZ, at, around, view, left, whole);
            if ((WAYS & BOTH_EYES) && !opens)
                opens = boxMayShow(low, high, rowX, rowY, rowZ, at, around, viewRight, right, whole);
        }
        if (opens)
            InterlockedOr(openBlocks, 1u << thread);
    }
    GroupMemoryBarrierWithGroupSync();

    uint open = countbits(openBlocks) * BLOCK;
    uint stride = draw.stride & STRIDE;
    // what the second look adds stands in any order, so where that shows the
    // next frame's guess takes all that comes near to it
    uint guessed = keepsNumbers(draw) ? NEARLY : SURELY;
    uint3 keep[EACH];
    uint numbers[EACH];
    uint kept = 0;
    // Threads side by side take triangles side by side, which lie together in
    // memory. With four in a row for each the look took a quarter longer.
    [loop] for (uint nth = thread; nth < open; nth += THREADS)
    {
        uint i = setBit(openBlocks, nth / BLOCK) * BLOCK + nth % BLOCK - before;
        // what the first and the last block have of others, which wraps below
        // nought. The rest is no more than four for each thread.
        if (i >= piece.triangles)
            continue;
        uint3 corner = cornersOf(piece, i);
        float3 stands[3];
        float3 highs;
        uint3 colours;
        [unroll] for (uint j = 0; j < 3; ++j)
        {
            uint from = (corner[j] + piece.base) * stride;
            float3 own = asfloat(vertices.Load3(from));
            stands[j] = float3(dot(rowX, own), dot(rowY, own), dot(rowZ, own)) + at;
            highs[j] = own.y;
            colours[j] = bends ? vertices.Load(from + COLOUR) : 0;
        }
        if (bends)
            bend(stands, at, highs, colours, bendings[draw.wind]);
        uint shows = turns ? MAY | SURELY | NEARLY : shownTo(stands, view, left, room, whole);
        if ((WAYS & BOTH_EYES) && !(shows & SURELY))
            shows |= shownTo(stands, viewRight, right, room, whole);
        // the rest is not kept, so the next frame draws it behind what shows
        if (shows & guessed)
            InterlockedOr(showing[i / 32], 1u << (i % 32));
        if (!(shows & MAY) || (noted[i / 32] >> (i % 32) & 1))
            continue;
        numbers[kept] = i;
        keep[kept++] = corner;
    }
    handOut(draw, piece, thread, keep, numbers, kept, false, false);
    if (thread == 0)
        keepShown(piece);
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
    bool drawsAny = askedFor(draw.command, draw.asked).y != 0;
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
    uint2 constants = draw.command == NOWHERE ? 0 : commands.Load2(draw.command);
    uint4 asked = askedFor(draw.command, draw.asked);
    bool drawsAny = asked.y != 0;
    Key key = keyOf(draw.indices, draw.command, asked, draw.values, thread);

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

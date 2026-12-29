// Picks which instances of the game's objects are drawn in the main view.
//
// The game runs one group per batch of 64 instances of one object at one
// detail level. Everything the shader is given and everything it writes is
// laid out as the game's own culling shader has it, so the game's code around
// it stays as it is. The view, the distances and the fading follow the game's
// rules. What differs is the test for things hidden behind others.
//
// The mod ships it compiled, as culling.dxil. After a change here that file
// has to be compiled and signed again. The test that holds the two against
// each other then prints the two lines that belong in culling.digests.

// The farthest cover hides an object only when it is nearer by this much, so
// a car that moves away is not hidden by its own place of a frame ago.
static const float NEARER_BY_METRES = 3.0;
static const float NEARER_BY_SHARE = 0.01;

// The depth is read this many levels finer than the one where the object is a
// texel wide, so a gap beside the object hides less of what covers it.
static const int FINER_LEVELS = 2;

// A cover may stand nearer than the farthest one, down to this share of its
// distance, and then the camera's move shifts it more.
static const float NEAREST_COVER_SHARE = 0.5;

// Two frames may lie a pixel apart with the camera at rest, since the game
// shifts each one a little for its smoothing.
static const float REST_PIXELS = 2.0;

// The driver's head shakes in the car, which moves the dashboard and the
// pillars by up to this much in the picture from one frame to the next.
static const float SHAKE_PIXELS = 8.0;

static const int COARSEST_LEVEL = 9;
static const uint BATCH = 64;
static const uint INSTANCE_BYTES = 32;
static const uint LEVELS_OF_DETAIL = 8;

// One object with all its instances, 172 bytes.
struct Object
{
    float3 boundsMin;
    float fadeOutOver;
    float3 boundsMax;
    float drawnTo;
    uint detailLevels;
    uint instanceHeader;
    uint firstOutput;
    float unusedFarthest;
    uint mayBeHidden;
    float unusedTolerance;
    float unusedNearest;
    uint facing;
    uint4 levelFrom;
    uint4 levelFadesOver;
    uint4 levelDensity;
    uint4 unusedCommands0;
    uint4 unusedCommands1;
    uint2 unusedCommandCounts;
    float appearedAt;
    float appearsOver;
    uint unusedStereo;
    uint carFade;
    uint tinted;
};

struct Counters
{
    uint value[12];
};

// A box around a car, which things too close to it fade out for.
struct CarBox
{
    float3 centre;
    float radius;
    float3 axisX;
    float halfX;
    float3 axisY;
    float halfY;
    float3 axisZ;
    float halfZ;
};

cbuffer View : register(b0)
{
    // Both matrices take a place relative to the camera, as a row vector.
    row_major float4x4 now;
    float3 eye;
    float distanceScale;
    uint2 unusedOutputAddress;
    uint firstBatch;
    uint counterSlot;
    uint drawPastNearPlane;
    float unusedExtent;
    uint2 depthSize;
    // Last frame's view, for the depth below, or the right eye in stereo.
    row_major float4x4 before;
    float3 cameraNegated;
    uint unusedReceivers;
    float seconds;
    uint stereo;
    float unusedReceiverMargin;
    uint unusedReceiverSlot;
    uint carCount;
    float unusedScreenMargin;
};

StructuredBuffer<Object> objects : register(t0);
ByteAddressBuffer instances : register(t1);
StructuredBuffer<uint> batches : register(t2);
StructuredBuffer<uint> levelOffsets : register(t3);
Texture2D<float> depthPyramid : register(t4);
StructuredBuffer<CarBox> cars : register(t6);

RWByteAddressBuffer drawn : register(u0);
RWStructuredBuffer<uint> drawnPerLevel : register(u1);
RWStructuredBuffer<Counters> counters : register(u2);

// The object's box as it stands in the world, relative to the camera.
struct Box
{
    float3 corner[8];
};

// An area of last frame's picture, from 0 to 1.
struct Area
{
    float2 low;
    float2 high;
};

float halfAt(uint4 packed, uint level)
{
    uint pair = packed[(level >> 1) & 3];
    return f16tof32((level & 1) ? pair >> 16 : pair & 0xffff);
}

uint shortAt(uint4 packed, uint level)
{
    uint pair = packed[(level >> 1) & 3];
    return (level & 1) ? pair >> 16 : pair & 0xffff;
}

float3 column(row_major float4x4 view, uint index)
{
    return float3(view[0][index], view[1][index], view[2][index]);
}

// How far ahead of last frame's camera the farthest thing in the area stood,
// in metres. The sky has a depth of zero, which is the far end of the view.
float farthestCover(Area area)
{
    float2 size = depthSize;
    float2 texels = (area.high - area.low) * size;
    int level = clamp((int)ceil(log2(max(max(texels.x, texels.y), 1e-6))) - FINER_LEVELS, 0, COARSEST_LEVEL);
    uint2 last = max(depthSize >> level, 1) - 1;
    uint2 from = min(uint2(area.low * size) >> level, last);
    uint2 to = min(uint2(area.high * size) >> level, last);
    float depth = 1;
    [loop] for (uint y = from.y; y <= to.y; ++y)
        [loop] for (uint x = from.x; x <= to.x; ++x)
            depth = min(depth, depthPyramid.Load(int3(x, y, level)));
    // The view makes the depth of a distance as atFar + byInverse / distance.
    float atFar = dot(column(before, 2), column(before, 3));
    float byInverse = before[3].z - atFar * before[3].w;
    return byInverse / (depth - atFar);
}

Area areaOf(float2 low, float2 high)
{
    Area area;
    area.low = saturate(float2(low.x * 0.5 + 0.5, 0.5 - high.y * 0.5));
    area.high = saturate(float2(high.x * 0.5 + 0.5, 0.5 - low.y * 0.5));
    return area;
}

// Where the camera's line of sight through this spot of its picture, from -1
// to 1, has come this far ahead.
float3 alongSight(float2 spot, float distance)
{
    float3 x = column(now, 0);
    float3 y = column(now, 1);
    float3 ahead = column(now, 3);
    float3 toRight = cross(y, ahead);
    float3 sight = toRight * spot.x + cross(ahead, x) * spot.y + cross(x, y);
    return sight * (distance / dot(x, toRight));
}

float2 cornerOf(float2 low, float2 high, int index)
{
    return float2((index & 1) ? high.x : low.x, (index & 2) ? high.y : low.y);
}

bool outsideLastPicture(float4 was)
{
    float2 edge = 1 + 2 * REST_PIXELS / depthSize;
    return was.w <= 0 || any(abs(was.xy) > edge * was.w);
}

bool wellBehind(float cover, float boxAt)
{
    return boxAt > cover * (1 + NEARER_BY_SHARE) + NEARER_BY_METRES;
}

bool inCar(CarBox car, float3 place)
{
    float3 from = place - cameraNegated - car.centre;
    float3 along = abs(float3(dot(from, car.axisX), dot(from, car.axisY), dot(from, car.axisZ)));
    return all(along <= float3(car.halfX, car.halfY, car.halfZ));
}

// Whether all that is seen in this part of the picture up to this distance is
// the car the camera sits in. A box that holds the camera and the four far
// corners holds everything between them.
bool isOwnCar(float2 low, float2 high, float distance)
{
    [loop] for (uint i = 0; i < carCount; ++i)
    {
        CarBox car = cars[i];
        bool own = inCar(car, 0);
        [unroll] for (int corner = 0; corner < 4; ++corner)
            own = own && inCar(car, alongSight(cornerOf(low, high, corner), distance));
        if (own)
            return true;
    }
    return false;
}

// Whether the dashboard or another part of the own car covers this part of the
// picture. The car came along with the camera, so it covers what it covered a
// frame ago however fast it goes. Where the picture turned, the car may have
// turned with it or only the head in the car, and the cover has to hold for
// both.
bool hiddenByOwnCar(float2 low, float2 high, float boxIsAt)
{
    // with the camera outside of every car the depth need not be read
    bool sits = false;
    [loop] for (uint c = 0; c < carCount; ++c)
        sits = sits || inCar(cars[c], 0);
    if (!sits)
        return false;
    float2 lowWas = low;
    float2 highWas = high;
    [unroll] for (int i = 0; i < 4; ++i)
    {
        float4 was = mul(float4(alongSight(cornerOf(low, high, i), 1), 0), before);
        if (outsideLastPicture(was))
            return false;
        lowWas = min(lowWas, was.xy / was.w);
        highWas = max(highWas, was.xy / was.w);
    }
    float2 shake = 2 * SHAKE_PIXELS / depthSize;
    float cover = farthestCover(areaOf(lowWas - shake, highWas + shake));
    return wellBehind(cover, boxIsAt) && isOwnCar(low, high, cover);
}

// Whether last frame's depth shows the box to be out of sight from where the
// camera is now. Wherever that depth cannot tell, the answer is no.
bool hidden(Box box)
{
    float2 low = 1e9;
    float2 high = -1e9;
    float2 lowNow = 1e9;
    float2 highNow = -1e9;
    float boxWasAt = 1e9;
    float boxIsAt = 1e9;
    int i;
    [unroll] for (i = 0; i < 8; ++i)
    {
        float4 was = mul(float4(box.corner[i], 1), before);
        float4 is = mul(float4(box.corner[i], 1), now);
        if (was.w <= 0 || is.w <= 0)
            return false;
        low = min(low, was.xy / was.w);
        high = max(high, was.xy / was.w);
        lowNow = min(lowNow, is.xy / is.w);
        highNow = max(highNow, is.xy / is.w);
        boxWasAt = min(boxWasAt, was.w);
        boxIsAt = min(boxIsAt, is.w);
    }
    lowNow = clamp(lowNow, -1, 1);
    highNow = clamp(highNow, -1, 1);
    if (hiddenByOwnCar(lowNow, highNow, boxIsAt))
        return true;
    if (any(high < -1) || any(low > 1))
        return false;
    // A cover that goes along with the camera, the car it follows above all,
    // covers this frame what it covered in the last one's picture, so it has
    // to cover the box where that is now.
    low = min(low, lowNow);
    high = max(high, highNow);
    float cover = farthestCover(areaOf(low, high));
    // The camera's own place in last frame's view tells how far it came, and
    // what it has passed since covers nothing any more.
    if (cover >= boxWasAt || cover <= before[3].w)
        return false;
    // From where the camera is now the cover stands elsewhere before the box
    // than it did. So the lines of sight to the part of the box in this
    // picture are followed to the cover, and the depth is asked there too.
    // One that comes from outside last frame's picture finds no answer.
    float coverAt = min(NEAREST_COVER_SHARE * cover, boxIsAt);
    [unroll] for (i = 0; i < 4; ++i)
    {
        float4 was = mul(float4(alongSight(cornerOf(lowNow, highNow, i), coverAt), 1), before);
        if (outsideLastPicture(was))
            return false;
        low = min(low, was.xy / was.w);
        high = max(high, was.xy / was.w);
    }
    return wellBehind(farthestCover(areaOf(low, high)), boxWasAt);
}

// Whether the whole box lies outside one side of a view.
bool outside(Box box, row_major float4x4 view)
{
    bool4 beside = true;
    bool tooFar = true;
    bool tooNear = !drawPastNearPlane;
    [unroll] for (int i = 0; i < 8; ++i)
    {
        float4 place = mul(float4(box.corner[i], 1), view);
        beside = and(beside, bool4(place.x < -place.w, place.x > place.w, place.y < -place.w, place.y > place.w));
        tooFar = tooFar && place.z < 0;
        tooNear = tooNear && place.z > place.w;
    }
    return any(beside) || tooFar || tooNear;
}

// How much of the object is left beside the cars, 0 to 1.
float besideCars(uint packed, float3 centre)
{
    float gone = f16tof32(packed & 0xffff);
    float over = f16tof32(packed >> 16);
    float left = 1;
    if (gone <= 0)
        return left;
    [loop] for (uint i = 0; i < carCount; ++i)
    {
        CarBox car = cars[i];
        float3 from = centre - car.centre - cameraNegated;
        if (length(from) - car.radius >= gone + over)
            continue;
        float3 along = abs(float3(dot(from, car.axisX), dot(from, car.axisY), dot(from, car.axisZ)));
        float away = length(max(along - float3(car.halfX, car.halfY, car.halfZ), 0));
        left = min(left, over > 0 ? saturate((away - gone) / over) : (away >= gone ? 1 : 0));
    }
    return left;
}

[numthreads(BATCH, 1, 1)]
void main(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint batch = batches[firstBatch + group.x];
    uint objectIndex = batch >> 15;
    uint level = (batch >> 12) & 7;
    Object object = objects[objectIndex];
    uint2 firstAndCount = instances.Load2(object.instanceHeader * INSTANCE_BYTES + 8);
    uint index = (batch & 4095) * BATCH + thread;
    uint source = firstAndCount.x + index;

    bool keep = index < firstAndCount.y;
    uint entry = 0;
    if (keep)
    {
        uint4 place = instances.Load4(source * INSTANCE_BYTES);
        uint4 shape = instances.Load4(source * INSTANCE_BYTES + 16);
        float4 q = float4(f16tof32(shape.x >> 16), f16tof32(shape.x & 0xffff), f16tof32(shape.y >> 16), f16tof32(shape.y & 0xffff));
        float3 scale = float3(f16tof32(shape.z >> 16), f16tof32(shape.z & 0xffff), f16tof32(shape.w >> 16));
        keep = any(scale != 0) && (shape.w & 0xffff) <= shortAt(object.levelDensity, level);

        float3 at = asfloat(place.xyz) + cameraNegated;
        float3 rowX = float3(1 - 2 * (q.y * q.y + q.z * q.z), 2 * (q.x * q.y - q.w * q.z), 2 * (q.w * q.y + q.x * q.z)) * scale;
        float3 rowY = float3(2 * (q.w * q.z + q.x * q.y), 1 - 2 * (q.x * q.x + q.z * q.z), 2 * (q.y * q.z - q.w * q.x)) * scale;
        float3 rowZ = float3(2 * (q.x * q.z - q.w * q.y), 2 * (q.w * q.x + q.y * q.z), 1 - 2 * (q.x * q.x + q.y * q.y)) * scale;
        float3 middle = (object.boundsMin + object.boundsMax) * 0.5;
        float3 centre = float3(dot(rowX, middle), dot(rowY, middle), dot(rowZ, middle)) + at;

        // The detail level this distance asks for, with room to fade.
        float distance = length(centre - eye);
        float from = halfAt(object.levelFrom, level) * distanceScale;
        float fades = halfAt(object.levelFadesOver, level);
        bool coarserFollows = level + 1 < object.detailLevels;
        float coarserFrom = coarserFollows ? halfAt(object.levelFrom, level + 1) * distanceScale : 0;
        float coarserFades = coarserFollows ? halfAt(object.levelFadesOver, level + 1) : 0;
        float end = object.drawnTo * distanceScale;
        bool ends = object.drawnTo != 0;
        if (ends && distance - object.fadeOutOver >= end)
            keep = false;
        if (distance + fades < from)
            keep = false;
        if (coarserFollows && distance - coarserFades >= coarserFrom)
            keep = false;

        float beside = 1;
        if (keep)
        {
            beside = besideCars(object.carFade, centre);
            keep = beside > 0;
        }
        if (keep)
        {
            Box box;
            [unroll] for (int i = 0; i < 8; ++i)
            {
                float3 corner = float3((i & 1) ? object.boundsMax.x : object.boundsMin.x, (i & 2) ? object.boundsMax.y : object.boundsMin.y, (i & 4) ? object.boundsMax.z : object.boundsMin.z);
                box.corner[i] = float3(dot(rowX, corner), dot(rowY, corner), dot(rowZ, corner)) + at;
            }
            if (stereo)
                keep = !outside(box, now) || !outside(box, before);
            else
                keep = !outside(box, now) && !(object.mayBeHidden && hidden(box));
        }
        if (keep)
        {
            float shown = 1;
            if (ends && distance >= end)
                shown = 1 - (distance - end) / object.fadeOutOver;
            if (coarserFollows && distance + coarserFades >= coarserFrom)
                shown = 1 - (distance - coarserFrom) / coarserFades;
            if (distance < from)
                shown = (distance + fades - from) / fades;
            if (object.appearedAt > 0 && object.appearsOver > 0)
                shown *= saturate((seconds - object.appearedAt) / object.appearsOver);
            shown *= beside;
            if (object.tinted)
                shown *= (place.w >> 24) / 255.0;
            entry = (source << 8) | (((uint)(saturate(shown) * 63) << 2) & 252);
        }
    }

    // One addition per wave, whatever number of threads the card gives it.
    uint kept = WaveActiveCountBits(keep);
    uint before_ = 0;
    if (WaveIsFirstLane() && kept)
        InterlockedAdd(drawnPerLevel[objectIndex * LEVELS_OF_DETAIL + level], kept, before_);
    before_ = WaveReadLaneFirst(before_);
    if (keep)
    {
        uint slot = object.firstOutput + levelOffsets[objectIndex * LEVELS_OF_DETAIL + level] + before_ + WavePrefixCountBits(keep);
        drawn.Store2(slot * 8, uint2(entry, (object.facing >> (level * 4)) & 7));
    }
    if (WaveIsFirstLane() && kept)
    {
        uint ignored;
        InterlockedAdd(counters[counterSlot].value[3], kept, ignored);
        InterlockedAdd(counters[counterSlot].value[4 + level], kept, ignored);
    }
}

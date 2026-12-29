// Smooths what the first step worked out, over the neighbours of each place and
// over time, the second of the three steps that shade the corners.
//
// The game's own step compares how far a place was a frame ago with how far it
// is now, as if the camera had stood still. So the faster one drives the less
// it keeps, and its dots crawl over the road. This one works out how far the
// place has to have been, and keeps the shade of what was that far. Where
// nothing was, the place may stand still before a camera that moves, as the
// player's own car does, so its own spot on the screen is looked at too.
//
// The game runs this step for a picture of one view alone. In a headset and on
// several screens the last step smooths.
//
// The mod ships it compiled, as keep.dxil. After a change here that file has
// to be compiled and signed again.

cbuffer data : register(b0)
{
    column_major float4x4 viewProj;
    column_major float4x4 prevViewProj;
    column_major float4x4 inverseViewProj;
    float4 aoBufferSize;
    float4 depthBufferSize;
    float4 zbufferParam;
    float historyWeight;
    float clampNudge;
    float depthRejection;
    int historyValid;
};
Texture2D<float> aoTexture : register(t0);
Texture2D<float2> historyTexture : register(t1);
Texture2D<float> depthTexture : register(t2);
RWTexture2D<float2> output : register(u0);

// What the first step adds to a value, see there.
static const float NOT_SMOOTHED = 2.0;
static const float SKY = 1e-6;
// A neighbour lies on the same surface where its distance is within this share
// of the one a flat surface has there.
static const float SAME_SURFACE = 0.012;
// A kept value is of the same thing where its distance is within this share of
// the wanted one, and within this many metres at the least.
static const float SAME_THING = 0.015;
static const float SAME_THING_METRES = 0.02;
// How far a kept value may lie from what the neighbours have now, in shares of
// how much they differ and at the least.
static const float ROOM = 0.9;
static const float LEAST_ROOM = 0.02;
// Below this much of the four kept values around a place the other spot is
// looked at.
static const float ENOUGH = 0.4;

// The texels of a group and those around it a value is smoothed over, each with
// its value and its depth, which is below nought outside the picture.
static const int GROUP = 8;
static const int AROUND = 2;
static const int SIDE = GROUP + 2 * AROUND;
groupshared float2 texels[SIDE][SIDE];

float2 read(int2 texel)
{
    if (any(texel < 0) || any(texel >= int2(aoBufferSize.xy)))
        return float2(0, -1);
    float value = aoTexture.Load(int3(texel, 0));
    return float2(value < 0 ? -value - NOT_SMOOTHED : value,
        depthTexture.Load(int3(texel * 2, 0)));
}

// The step of the depth to the neighbour on the same surface, which is the same
// from texel to texel on a flat one.
float slope(float ahead, float own, float behind)
{
    bool forward = behind < 0 || (ahead >= 0 && abs(ahead - own) < abs(own - behind));
    return forward ? ahead - own : own - behind;
}

// The kept shade around a spot, of those of its four texels that were as far as
// wanted, and how much of the four that is.
float2 kept(float2 uv, float wanted, float per_texel)
{
    if (any(saturate(uv) != uv))
        return 0;
    float2 spot = uv * aoBufferSize.xy - 0.5;
    int2 first = int2(floor(spot));
    float2 part = spot - first;
    float room = max(wanted * SAME_THING, SAME_THING_METRES) + per_texel;
    float sum = 0;
    float all_weights = 0;
    for (int i = 0; i < 4; i++)
    {
        int2 off = int2(i & 1, i >> 1);
        int2 texel = first + off;
        if (any(texel < 0) || any(texel >= int2(aoBufferSize.xy)))
            continue;
        float2 history = historyTexture.Load(int3(texel, 0));
        float2 near = lerp(1 - part, part, float2(off));
        float weight = near.x * near.y * saturate(2 - abs(history.y - wanted) / room);
        sum += abs(history.x) * weight;
        all_weights += weight;
    }
    return float2(sum / max(all_weights, 1e-4), all_weights);
}

[numthreads(GROUP, GROUP, 1)]
void main(uint3 id : SV_DispatchThreadID, uint3 group : SV_GroupID,
    uint3 in_group : SV_GroupThreadID, uint thread : SV_GroupIndex)
{
    for (int i = thread; i < SIDE * SIDE; i += GROUP * GROUP)
    {
        int2 spot = int2(i % SIDE, i / SIDE);
        texels[spot.y][spot.x] = read(int2(group.xy) * GROUP + spot - AROUND);
    }
    GroupMemoryBarrierWithGroupSync();

    int2 here = int2(id.xy);
    if (any(here >= int2(aoBufferSize.xy)))
        return;
    int2 at = int2(in_group.xy) + AROUND;
    float depth = texels[at.y][at.x].y;
    float own = 1 / (zbufferParam.z * depth + zbufferParam.w);
    if (depth <= SKY)
    {
        output[here] = float2(-1, own);
        return;
    }

    // the depth goes evenly over a flat surface, where the distance does not
    float2 per_texel = float2(
        slope(texels[at.y][at.x + 1].y, depth, texels[at.y][at.x - 1].y),
        slope(texels[at.y + 1][at.x].y, depth, texels[at.y - 1][at.x].y));
    // times this, a step of the depth is a share of the distance
    float to_share = zbufferParam.z * own;
    float sum = 0;
    float squares = 0;
    float all_weights = 0;
    // the outer texels count half, so each of the 16 directions the first step
    // looks in counts the same
    for (int y = -AROUND; y <= AROUND; y++)
    {
        for (int x = -AROUND; x <= AROUND; x++)
        {
            float2 texel = texels[at.y + y][at.x + x];
            float apart = abs(texel.y - depth - dot(per_texel, float2(x, y))) * to_share;
            float weight = saturate(1.5 - apart / SAME_SURFACE) * (texel.y >= 0 ? 1 : 0)
                * (abs(x) == AROUND ? 0.5 : 1) * (abs(y) == AROUND ? 0.5 : 1);
            sum += texel.x * weight;
            squares += texel.x * texel.x * weight;
            all_weights += weight;
        }
    }
    // the place itself always counts, so this is never a division by nought
    float now = sum / all_weights;
    float result = now;
    if (historyValid)
    {
        float2 uv = (here * 2 + 0.5) * depthBufferSize.zw;
        float4 on_screen = float4(uv.x * 2 - 1, 1 - uv.y * 2, depth, 1);
        float4 world = mul(inverseViewProj, on_screen);
        float4 before = mul(prevViewProj, world / world.w);
        float2 moved = (before.xy / before.w - on_screen.xy) * float2(0.5, -0.5);
        float2 middle = (here + 0.5) * aoBufferSize.zw;
        float metres_per_texel = (abs(per_texel.x) + abs(per_texel.y)) * to_share * own;

        float2 old = kept(middle + moved, before.w, metres_per_texel);
        if (old.y < ENOUGH)
        {
            float2 still = kept(middle, own, metres_per_texel);
            if (still.y > old.y)
                old = still;
        }
        float spread = sqrt(max(squares / all_weights - now * now, 0));
        float room = ROOM * spread + LEAST_ROOM;
        result = lerp(now, clamp(old.x, now - room, now + room),
            historyWeight * saturate(1.5 * old.y));
    }
    // below nought, so the last step knows it is not the game's
    output[here] = float2(-max(result, 0), own);
}

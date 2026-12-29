// Works out how much of the light from all around each place gets, at half the
// picture's size, the first of the three steps that shade the corners.
//
// The game's own step looks at four points around a place, counts what stands
// within a metre and raises the result to a power of 16. That leaves black
// dots around everything. This one follows a few lines over the picture to
// both sides of a place, finds how high the surroundings rise there and works
// out what light is left between the two horizons. A flat surface gets all of
// it, however it lies.
//
// What it is given and where it writes is laid out as the game's own step has
// it, so the game's code around it stays as it is.
//
// The mod ships it compiled, as shade.dxil. After a change here that file has
// to be compiled and signed again.

cbuffer data : register(b0)
{
    column_major float4x4 projection;
    column_major float4x4 inverseProjection;
    float2 rcpRes;
    float aoRadius;
    float aoBias;
    float aoStrength;
    float maxDistance;
    float nearRadius;
    float farRadius;
    float nearBias;
    float farBias;
    float nearStrength;
    float farStrength;
    int numSamples;
    float edgeFadingFactor;
    float biasTowardsNormal;
    float fadeDistance;
    // the part of the picture this view has, which is all of it but in a
    // headset and on several screens
    float4 uvScaleAndOffset;
    float2 dispatchOffset;
    float2 sampleXClamp;
    float nearDistance;
    float temporalJitter;
    float2 pad;
};
Texture2D<float> depthTexture : register(t0);
RWTexture2D<float> outputTexture : register(u0);

// How far around a place the surroundings count, in metres near the camera.
// Beyond `nearDistance` it grows with the root of the game's own factor.
static const float REACH = 0.5;
static const int STEPS = 3;
// No line is longer than this share of the picture's width or height.
static const float LONGEST_LINE = 0.15;
// What rises over the surface by less than this much of its distance is the
// surface itself, met a part of a pixel beside the line.
static const float FLAT = 0.04;
static const float RISEN = 0.14;
// The shade fades out where a line gets as short as this many pixels.
static const float SHORT_LINE = 1.5;
static const float FULL_LINE = 4.5;

// The next steps know a value of this one by its sign, and one that is not
// smoothed yet by what is added to it. The game's own are never below 0.
static const float NOT_SMOOTHED = 2.0;
static const float NO_SHADE = -(1.0 + NOT_SMOOTHED);
static const float SKY = 1e-6;
static const float PI = 3.14159265;

float quick_acos(float x)
{
    float y = abs(x);
    float angle = (-0.156583 * y + PI / 2) * sqrt(1 - y);
    return x >= 0 ? angle : PI - angle;
}

bool in_view(float2 uv)
{
    float2 first = uvScaleAndOffset.zw;
    return all(uv >= first) && all(uv < first + uvScaleAndOffset.xy);
}

// Where a pixel of the depth lies before the camera of its own view, in metres.
float3 place(int2 pixel)
{
    float2 uv = ((pixel + 0.5) * rcpRes - uvScaleAndOffset.zw) / uvScaleAndOffset.xy;
    float4 at = float4(uv.x * 2 - 1, 1 - uv.y * 2, depthTexture.Load(int3(pixel, 0)), 1);
    at = mul(inverseProjection, at);
    return at.xyz / at.w;
}

// The way from a place to the one of the pixel beside it, or a very long one
// where that pixel belongs to another view.
float3 beside(int2 pixel, float3 from)
{
    return in_view((pixel + 0.5) * rcpRes) ? place(pixel) - from : float3(0, 0, 1e9);
}

// The side that lies nearer in depth belongs to the same surface.
float3 nearer(float3 ahead, float3 behind)
{
    return abs(ahead.z) < abs(behind.z) ? ahead : -behind;
}

// A number from 0 to 1 that is another one for each of 4 by 4 neighbours, so a
// filter as wide sees 16 directions of the lines.
float turn(uint2 pixel)
{
    uint2 q = pixel & 3;
    uint number = (((q.x ^ q.y) << 2) | q.x) & 15;
    return (reversebits(number) >> 28) / 16.0 + 1.0 / 32.0;
}

// How high what lies at `to` rises over the surface, as the cosine of its angle
// to the way to the camera. What is as far as the reach leaves the horizon
// where the flat surface has it.
float rise(float3 to, float3 view, float3 normal, float flat_one, float reach)
{
    float length_of = max(length(to), 1e-4);
    float weight = saturate(2 - 2 * length_of / reach)
        * saturate((dot(to, normal) / length_of - FLAT) / (RISEN - FLAT));
    return lerp(flat_one, dot(to, view) / length_of, weight);
}

// The light between the two horizons on one line, ahead and behind, each the
// cosine of its angle to the way to the camera. The surface's own direction is
// at the angle `lean` to it.
float light_between(float2 horizon, float lean)
{
    float2 ends = float2(-quick_acos(clamp(horizon.y, -1, 1)), quick_acos(clamp(horizon.x, -1, 1)));
    ends = lean + clamp(ends - lean, -PI / 2, PI / 2);
    float2 arcs = cos(lean) + 2 * ends * sin(lean) - cos(2 * ends - lean);
    return (arcs.x + arcs.y) / 4;
}

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int2 here = int2(id.xy + dispatchOffset);
    int2 pixel = here * 2;
    float2 uv = (pixel + 0.5) * rcpRes;
    // the groups of a view reach over its end, and the view beyond writes
    // there after it
    if (any(uv < uvScaleAndOffset.zw))
        return;
    if (!in_view(uv) || depthTexture.Load(int3(pixel, 0)) <= SKY)
    {
        outputTexture[here] = NO_SHADE;
        return;
    }

    float3 at = place(pixel);
    float3 view = normalize(-at);
    float distance = abs(at.z);
    float along = saturate((distance - nearDistance) / max(maxDistance - nearDistance, 1e-3));
    float reach = REACH * aoRadius * sqrt(lerp(nearRadius, farRadius, along));
    float2 line_length = reach * 0.5 * float2(projection[0][0], projection[1][1]) / distance;
    line_length = min(line_length, LONGEST_LINE) * uvScaleAndOffset.xy;
    float shown = saturate((line_length.x / rcpRes.x - SHORT_LINE) / (FULL_LINE - SHORT_LINE))
        * saturate((fadeDistance - distance) / (0.2 * fadeDistance));
    if (shown <= 0)
    {
        outputTexture[here] = NO_SHADE;
        return;
    }

    float3 right = nearer(beside(pixel + int2(1, 0), at), beside(pixel - int2(1, 0), at));
    float3 down = nearer(beside(pixel + int2(0, 1), at), beside(pixel - int2(0, 1), at));
    float3 normal = normalize(cross(down, right));
    if (dot(normal, view) < 0)
        normal = -normal;

    float2 noise = float2(turn(uint2(here)),
        frac(52.9829189 * frac(dot(float2(here), float2(0.06711056, 0.00583715)))));
    noise = frac(noise + temporalJitter * float2(1, 1.32471796));

    // as many lines as the setting of the game asks for
    int lines = clamp((numSamples + 1) / 2, 1, 8);
    float light = 0;
    float unshaded = 0;
    for (int i = 0; i < lines; i++)
    {
        float angle = (i + noise.x) * PI / lines;
        float2 way = float2(cos(angle), sin(angle));
        float3 across = float3(way, 0) - dot(float3(way, 0), view) * view;
        float3 axis = normalize(cross(across, view));
        float3 lies = normal - axis * dot(normal, axis);
        float share = length(lies);
        float straight = saturate(dot(lies, view) / max(share, 1e-4));
        float side = dot(across, lies) < 0 ? -1 : 1;
        // where the flat surface itself ends to both sides, without the quick
        // arc cosine, whose error would shade every surface
        float flat_end = side * sqrt(saturate(1 - straight * straight));
        float2 horizon = float2(-flat_end, flat_end);

        for (int k = 0; k < STEPS; k++)
        {
            float part = (k + noise.y) / STEPS;
            float2 off = float2(way.x, -way.y) * (part * part * line_length + 1.4 * rcpRes);
            float2 ahead = uv + off;
            float2 behind = uv - off;
            if (in_view(ahead))
                horizon.x = max(horizon.x,
                    rise(place(int2(ahead / rcpRes)) - at, view, normal, -flat_end, reach));
            if (in_view(behind))
                horizon.y = max(horizon.y,
                    rise(place(int2(behind / rcpRes)) - at, view, normal, flat_end, reach));
        }
        float lean = side * quick_acos(straight);
        light += share * light_between(horizon, lean);
        unshaded += share * light_between(float2(-flat_end, flat_end), lean);
    }

    // The lines lie evenly on the screen and not around the place, so together
    // they see a little more or less than all the light. Held against what the
    // same lines see of a flat surface, that one gets all of it.
    float left = saturate(light / max(unshaded, 1e-4));
    outputTexture[here] = -(lerp(1, left, shown) + NOT_SMOOTHED);
}

// Makes the shade as large as the picture, the last of the three steps that
// shade the corners.
//
// The game's own step compares depths as they are, where a metre far away is
// next to nothing, so the shade of a pole or a tree spreads over the house
// behind it. This one gives each pixel the shade of its own surface alone,
// going by the distance.
//
// With several views the game leaves out the step before, so this one smooths
// what it finds not smoothed yet.
//
// The mod ships it compiled, as enlarge.dxil. After a change here that file has
// to be compiled and signed again.

cbuffer data : register(b0)
{
    float4 depthBufferSize;
    float4 sssBufferSize;
    float4 zbufferParam;
    float bilateralThreshold;
    float blurStrength;
    float blurRadius;
    float pad;
};
// The step before keeps the distance beside the shade, the first one does not.
Texture2D<float2> aoTexture : register(t0);
Texture2D<float> depthTexture : register(t1);
RWTexture2D<float> output : register(u0);

// What the first step adds to a value, see there.
static const float NOT_SMOOTHED = 2.0;
static const float SKY = 1e-6;
// How dark the shade gets, a power over the share of light that is left.
static const float POWER = 1.4;
// A texel lies on the pixel's surface where its distance is within this share
// of the one a flat surface has there, and within some metres at the least.
static const float SAME_SURFACE = 0.02;
static const float SAME_SURFACE_METRES = 0.01;

float depth_at(int2 pixel)
{
    pixel = clamp(pixel, 0, int2(depthBufferSize.xy) - 1);
    return depthTexture.Load(int3(pixel, 0));
}

float slope(float ahead, float own, float behind)
{
    return abs(ahead - own) < abs(own - behind) ? ahead - own : own - behind;
}

// What the texels looked at add up to, and the one nearest to the pixel's
// surface, for a pixel none of them shares it with.
struct Shade
{
    float sum;
    float weights;
    float nearest;
    float of_nearest;
};

void add(inout Shade shade, float value, float apart, float weight)
{
    weight *= saturate(1.5 - apart);
    shade.sum += value * weight;
    shade.weights += weight;
    shade.of_nearest = apart < shade.nearest ? value : shade.of_nearest;
    shade.nearest = min(apart, shade.nearest);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    int2 pixel = int2(id.xy);
    if (any(pixel >= int2(depthBufferSize.xy)))
        return;
    float depth = depth_at(pixel);
    if (depth <= SKY)
    {
        output[pixel] = 1;
        return;
    }
    // the depth goes evenly over a flat surface, and so does what the distance
    // is one over
    float2 per_pixel = float2(
        slope(depth_at(pixel + int2(1, 0)), depth, depth_at(pixel - int2(1, 0))),
        slope(depth_at(pixel + int2(0, 1)), depth, depth_at(pixel - int2(0, 1))));
    float one_over = zbufferParam.z * depth + zbufferParam.w;
    float room = SAME_SURFACE + SAME_SURFACE_METRES * one_over;

    int2 first = pixel >> 1;
    int2 last = int2(sssBufferSize.xy) - 1;
    Shade shade = { 0, 0, 1e9, 1 };
    if (aoTexture.Load(int3(min(first, last), 0)).x > -NOT_SMOOTHED)
    {
        float2 part = (pixel & 1) * 0.5;
        [unroll]
        for (int i = 0; i < 4; i++)
        {
            int2 off = int2(i & 1, i >> 1);
            int2 texel = min(first + off, last);
            float2 found = aoTexture.Load(int3(texel, 0));
            float flat_one = one_over + zbufferParam.z * dot(per_pixel, texel * 2 - pixel);
            float2 near = lerp(1 - part, part, float2(off)) + 0.02;
            add(shade, abs(found.x), abs(found.y * flat_one - 1) / room, near.x * near.y);
        }
    }
    else
    {
        // the four by four that each look in another direction
        for (int i = 0; i < 16; i++)
        {
            int2 texel = clamp(first + int2(i & 3, i >> 2) - 1, 0, last);
            float flat_one = depth + dot(per_pixel, texel * 2 - pixel);
            float apart = abs(depth_at(texel * 2) - flat_one) * zbufferParam.z / one_over;
            float value = -aoTexture.Load(int3(texel, 0)).x - NOT_SMOOTHED;
            add(shade, value, apart / room, 1);
        }
    }
    float light = shade.weights > 1e-3 ? shade.sum / shade.weights : shade.of_nearest;
    output[pixel] = pow(saturate(light), POWER);
}

// Writes the depth so far of one view into the rows that check.hlsl reads,
// where Direct3D cannot copy it. It copies a depth as a whole and one with a
// single sample a pixel, while the views of a headset or of several screens
// lie side by side in one, and smoothed edges have two to eight samples.
//
// Of several samples the farthest counts. What lies behind that at all pixels
// it touches is hidden at each sample of them.
//
// The mod ships it compiled, one file for each entry point, as check.hlsl.

#define ROOT \
    "RootConstants(num32BitConstants=4, b0)," \
    "UAV(u0)," \
    "DescriptorTable(SRV(t0))"

cbuffer Own : register(b0)
{
    // Where the view's part of the depth starts, and its size.
    uint2 start;
    uint2 size;
};

RWByteAddressBuffer rows : register(u0);
// The same texture, which has one sample a pixel or several.
Texture2D<float> depth : register(t0);
Texture2DMS<float> depths : register(t0);

void put(uint2 pixel, float value)
{
    uint pitch = (size.x * 4 + 255) & ~255;
    rows.Store(pixel.y * pitch + pixel.x * 4, asuint(value));
}

[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void partMain(uint3 id : SV_DispatchThreadID)
{
    if (all(id.xy < size))
        put(id.xy, depth.Load(uint3(start + id.xy, 0)));
}

[RootSignature(ROOT)]
[numthreads(8, 8, 1)]
void samplesMain(uint3 id : SV_DispatchThreadID)
{
    if (any(id.xy >= size))
        return;
    uint2 whole;
    uint samples;
    depths.GetDimensions(whole.x, whole.y, samples);
    float farthest = 1;
    [loop] for (uint i = 0; i < samples; ++i)
        farthest = min(farthest, depths.Load(start + id.xy, i));
    put(id.xy, farthest);
}

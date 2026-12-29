// Fills a depth with several samples a pixel, each with a number of its own,
// which nothing but a draw can do. The tests alone use it, compiled, one file
// for each entry point.

#define ROOT "RootConstants(num32BitConstants=2, b0), SRV(t0)"

cbuffer Own : register(b0)
{
    uint wide;
    uint samples;
};

// Row by row, the samples of a pixel one after the other.
ByteAddressBuffer texels : register(t0);

[RootSignature(ROOT)]
float4 cornersMain(uint corner : SV_VertexID) : SV_Position
{
    // one triangle over the whole picture
    return float4(float2(corner & 1, corner >> 1) * 4 - 1, 0.5, 1);
}

[RootSignature(ROOT)]
float depthMain(float4 at : SV_Position, uint nth : SV_SampleIndex) : SV_Depth
{
    uint2 pixel = (uint2)at.xy;
    return asfloat(texels.Load(((pixel.y * wide + pixel.x) * samples + nth) * 4));
}

// Puts a kept picture of the sun's shadows into the game's own. Each texel
// takes the depth of the kept one, and the depth test leaves whichever is
// nearer to the sun, which is the greater one.
//
// The mod ships it compiled, one file for each entry point. How that is made
// after a change here stands in .agents/docs/ops/building-the-culling-shader.md.

#define ROOT "DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL)"

// The one picture, out of an array of them.
Texture2DArray<float> kept : register(t0);

// One triangle that covers all of the picture.
[RootSignature(ROOT)]
float4 cornersMain(uint corner : SV_VertexID) : SV_Position
{
    return float4(corner == 1 ? 3.0 : -1.0, corner == 2 ? -3.0 : 1.0, 0.0, 1.0);
}

[RootSignature(ROOT)]
float depthMain(float4 at : SV_Position) : SV_Depth
{
    return kept.Load(int4(at.xy, 0, 0));
}

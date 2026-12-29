// Leaves every pixel all of its light, in place of the last of the three steps
// that shade the corners, so a picture shows what the shading adds. It is
// carried compiled, as unshaded.dxil.

RWTexture2D<float> output : register(u0);

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    output[id.xy] = 1;
}

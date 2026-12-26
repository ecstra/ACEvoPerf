// Places a plate that faces the sun, for the tests of the shaders beside it.

cbuffer Plate : register(b0)
{
    // left, top, right and bottom as the picture's corners are -1 to 1
    float4 covers;
    float depth;
};

[RootSignature("RootConstants(num32BitConstants=5, b0)")]
float4 plateMain(uint corner : SV_VertexID) : SV_Position
{
    bool right = corner == 1 || corner == 2 || corner == 4;
    bool bottom = corner == 2 || corner == 4 || corner == 5;
    return float4(right ? covers.z : covers.x, bottom ? covers.w : covers.y, depth, 1.0);
}

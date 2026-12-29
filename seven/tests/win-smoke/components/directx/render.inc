// Optional D3D11 off-screen exercise. Explicit WARP request, no swap chain.
// Wine can map that request onto its current renderer, so also force Mesa
// software rendering in the caller when a CPU-only backend is required.
struct Mapping { Ptr data; U pitch, depth; };
using CreateDevice = HR (__stdcall*)(Ptr, U, Ptr, U, const U*, U, U, Ptr*, U*, Ptr*);
using CreateTexture = HR (__stdcall*)(Ptr, const U*, Ptr, Ptr*);
using CreateView = HR (__stdcall*)(Ptr, Ptr, Ptr, Ptr*);
using Clear = void (__stdcall*)(Ptr, Ptr, const float*);
using Copy = void (__stdcall*)(Ptr, Ptr, Ptr);
using Map = HR (__stdcall*)(Ptr, Ptr, U, U, U, Mapping*);
using Unmap = void (__stdcall*)(Ptr, Ptr, U);

void verify(Ptr context, Ptr view, Ptr color, Ptr staging, const float* rgba, U expected) {
    method<Clear>(context, 50)(context, view, rgba);
    method<Copy>(context, 47)(context, staging, color);
    Mapping mapped = {};
    if (method<Map>(context, 14)(context, staging, 0, 1, 0, &mapped) != 0 ||
            !mapped.data || mapped.pitch < 64)
        fail("ID3D11DeviceContext::Map");
    for (U y = 0; y < 16; ++y) {
        auto row = reinterpret_cast<U*>(static_cast<char*>(mapped.data) + y * mapped.pitch);
        for (U x = 0; x < 16; ++x)
            if (row[x] != expected) fail("RGBA8 readback");
    }
    method<Unmap>(context, 15)(context, staging, 0);
}
void suite() {
    auto create = proc<CreateDevice>(load("d3d11.dll"), "D3D11CreateDevice");
    Ptr device = nullptr, context = nullptr;
    U level = 0;
    if (create(nullptr, 5, nullptr, 0, nullptr, 0, 7, &device, &level, &context) != 0 ||
            !device || !context || !level)
        fail("D3D11CreateDevice WARP");
    // D3D11_TEXTURE2D_DESC, DXGI_FORMAT_R8G8B8A8_UNORM. GPU target and CPU copy.
    static const U rt[] = {16, 16, 1, 1, 28, 1, 0, 0, 0x20, 0, 0};
    static const U read[] = {16, 16, 1, 1, 28, 1, 0, 3, 0, 0x20000, 0};
    auto texture = method<CreateTexture>(device, 5);
    Ptr color = nullptr, staging = nullptr, view = nullptr;
    if (texture(device, rt, nullptr, &color) != 0 || !color ||
            texture(device, read, nullptr, &staging) != 0 || !staging)
        fail("CreateTexture2D");
    if (method<CreateView>(device, 9)(device, color, nullptr, &view) != 0 || !view)
        fail("CreateRenderTargetView");
    static const float magenta[] = {1, 0, 1, 1};
    static const float green[] = {0, 1, 0, 1};
    verify(context, view, color, staging, magenta, 0xffff00ffu);
    verify(context, view, color, staging, green, 0xff00ff00u);
    release(view);
    release(staging);
    release(color);
    release(context);
    release(device);
    print(TAG " D3D11 16x16 RGBA8 readback x2_OK\r\n");
}

// Freestanding Windows console tests. Resolve system DLLs only. The default
// suite neither creates a GPU/audio device nor reads input or plays sound.
using U = unsigned;
using Size = decltype(sizeof(0));
using Ptr = void*;
using HR = int;
static_assert(sizeof(U) == 4 && sizeof(Size) == sizeof(Ptr), "Windows ABI");
extern "C" {
int _fltused = 0;
__declspec(dllimport) Ptr __stdcall GetStdHandle(U);
__declspec(dllimport) int __stdcall WriteFile(Ptr, const void*, U, U*, Ptr);
__declspec(dllimport) __declspec(noreturn) void __stdcall ExitProcess(U);
__declspec(dllimport) Ptr __stdcall LoadLibraryExA(const char*, Ptr, U);
__declspec(dllimport) Ptr __stdcall GetProcAddress(Ptr, const char*);
}
#ifdef _WIN64
#define ARCH "X64"
#else
#define ARCH "X86"
#endif
#ifdef RENDER
#define TAG "SEVEN_DX_RENDER_" ARCH
#else
#define TAG "SEVEN_DX_" ARCH
#endif

void print(const char* s) {
    U n = 0, written = 0;
    while (s[n]) ++n;
    if (!WriteFile(GetStdHandle(static_cast<U>(-11)), s, n, &written, nullptr)
            || written != n)
        ExitProcess(90);
}
[[noreturn]] void fail(const char* stage) {
    print(TAG "_FAIL ");
    print(stage);
    print("\r\n");
    ExitProcess(1);
}
Ptr load(const char* name) {
    Ptr dll = LoadLibraryExA(name, nullptr, 0x800); // LOAD_LIBRARY_SEARCH_SYSTEM32
    if (!dll) fail(name);
    return dll;
}
template<class F = Ptr> F proc(Ptr dll, const char* name) {
    Ptr symbol = GetProcAddress(dll, name);
    if (!symbol) fail(name);
    return reinterpret_cast<F>(symbol);
}
template<class F> F method(Ptr object, U slot) {
    return reinterpret_cast<F>((*static_cast<Ptr**>(object))[slot]);
}
void release(Ptr object) {
    if (object) method<U (__stdcall*)(Ptr)>(object, 2)(object);
}

#ifndef RENDER
void checkBlob(Ptr blob, Size expected) {
    if (!blob) fail("null blob");
    auto bytes = method<const char* (__stdcall*)(Ptr)>(blob, 3)(blob);
    Size length = method<Size (__stdcall*)(Ptr)>(blob, 4)(blob);
    if (!bytes || (expected && length != expected)) fail("blob allocation");
    if (!expected && (length < 32 || bytes[0] != 'D' || bytes[1] != 'X'
                    || bytes[2] != 'B' || bytes[3] != 'C'))
        fail("DXBC header");
    release(blob);
}
void allocate(const char* dll, const char* symbol) {
    auto create = proc<HR (__stdcall*)(Size, Ptr*)>(load(dll), symbol);
    Ptr blob = nullptr;
    if (create(73, &blob) != 0) fail(symbol);
    checkBlob(blob, 73);
}
void shader() {
    using Compile = HR (__stdcall*)(const void*, Size, const char*, Ptr, Ptr,
                                  const char*, const char*, U, U, Ptr*, Ptr*);
    auto compile = proc<Compile>(load("d3dcompiler_47.dll"), "D3DCompile");
    constexpr static char source[] =
        "float4 main() : SV_Target { return float4(0.25,0.5,0.75,1.0); }";
    Ptr code = nullptr, errors = nullptr;
    HR hr = compile(source, sizeof(source) - 1, nullptr, nullptr, nullptr,
                    "main", "ps_4_0", 0, 0, &code, &errors);
    release(errors);
    if (hr != 0) fail("D3DCompile ps_4_0");
    checkBlob(code, 0);
}
void signature() {
    struct Root { U params; Ptr p; U samplers; Ptr s; U flags; };
    static const Root empty = {};
    using Serialize = HR (__stdcall*)(const Root*, U, Ptr*, Ptr*);
    Ptr d3d12 = load("d3d12.dll");
    proc(d3d12, "D3D12CreateDevice");
    auto serialize = proc<Serialize>(d3d12, "D3D12SerializeRootSignature");
    Ptr blob = nullptr, errors = nullptr;
    HR hr = serialize(&empty, 1, &blob, &errors);
    release(errors);
    if (hr != 0) fail("D3D12SerializeRootSignature");
    checkBlob(blob, 0);
}
void legacy() {
    Ptr dd = load("ddraw.dll");
    proc(dd, "DirectDrawCreateEx");
    auto create = proc<HR (__stdcall*)(U, Ptr*, Ptr)>(dd, "DirectDrawCreateClipper");
    Ptr clipper = nullptr;
    if (create(0, &clipper, nullptr) != 0 || !clipper) fail("DirectDrawCreateClipper");
    release(clipper);
    proc(load("d3d8.dll"), "Direct3DCreate8");
    Ptr d9 = load("d3d9.dll");
    proc(d9, "Direct3DCreate9");
    proc(d9, "Direct3DCreate9Ex");
    Ptr math = load("d3dx9_43.dll");
    using Translation = float* (__stdcall*)(float*, float, float, float);
    using Transform = float* (__stdcall*)(float*, const float*, const float*);
    auto translate = proc<Translation>(math, "D3DXMatrixTranslation");
    auto transform = proc<Transform>(math, "D3DXVec3TransformCoord");
    float matrix[16], output[3];
    static const float input[] = { 1, 2, 3 };
    if (translate(matrix, 4, 5, 6) != matrix ||
            transform(output, input, matrix) != output ||
            output[0] != 5 || output[1] != 7 || output[2] != 9)
        fail("D3DX9 translation");
}
void input(const char* dll, const char* symbol, U clsid) {
    struct Guid { U a; unsigned short b, c; unsigned char tail[8]; };
    const Guid id = {clsid, 0xb259, 0x11cf, {0xbf,0xc7,0x44,0x45,0x53,0x54,0,0}};
    static const Guid factory = {1, 0, 0, {0xc0,0,0,0,0,0,0,0x46}};
    Ptr module = load(dll);
    proc(module, symbol);
    using GetFactory = HR (__stdcall*)(const Guid*, const Guid*, Ptr*);
    auto get = proc<GetFactory>(module, "DllGetClassObject");
    Ptr object = nullptr;
    if (get(&id, &factory, &object) != 0 || !object) fail(dll);
    release(object);
}
void audio(const char* dll) {
    Ptr module = load(dll);
    proc(module, "XAudio2Create");
    auto init = proc<HR (__cdecl*)(U, float, U*)>(module, "X3DAudioInitialize");
    U handle[5] = {};
    if (init(3, 343.5f, handle) != 0 ||
            !(handle[0] | handle[1] | handle[2] | handle[3] | handle[4]))
        fail("X3DAudioInitialize");
}
void suite() {
    legacy();
    print(TAG " DirectDraw D3D8 D3D9 D3DX9_OK\r\n");
    proc(load("d3d10.dll"), "D3D10CreateDevice");
    proc(load("d3d10_1.dll"), "D3D10CreateDevice1");
    allocate("d3d10.dll", "D3D10CreateBlob");
    allocate("d3d10_1.dll", "D3D10CreateBlob");
    proc(load("d3dcompiler_43.dll"), "D3DCompile");
    allocate("d3dcompiler_43.dll", "D3DCreateBlob");
    shader();
    print(TAG " D3D10 D3D10.1 D3DCompiler43+47 HLSL_OK\r\n");
    Ptr dxgi = load("dxgi.dll");
    proc(dxgi, "CreateDXGIFactory1");
    proc(dxgi, "CreateDXGIFactory2");
    Ptr d11 = load("d3d11.dll");
    proc(d11, "D3D11CreateDevice");
    proc(d11, "D3D11CreateDeviceAndSwapChain");
    signature();
    print(TAG " DXGI D3D11 D3D12 serialization_OK\r\n");
    Ptr d2 = load("d2d1.dll");
    proc(d2, "D2D1CreateFactory");
    auto invert = proc<int (__stdcall*)(float*)>(d2, "D2D1InvertMatrix");
    float m[] = {1,0,0,1,4,7};
    if (!invert(m) || m[4] != -4 || m[5] != -7) fail("D2D1InvertMatrix");
    proc(load("dwrite.dll"), "DWriteCreateFactory");
    proc(load("dxva2.dll"), "DXVA2CreateDirect3DDeviceManager9");
    print(TAG " D2D DWrite DXVA2_OK\r\n");
    input("dinput.dll", "DirectInputCreateW", 0x25e609e0);
    input("dinput8.dll", "DirectInput8Create", 0x25e609e4);
    const char* controllers[] = {"xinput1_3.dll", "xinput1_4.dll"};
    for (auto dll : controllers) {
        Ptr module = load(dll);
        proc(module, "XInputGetState");
        proc(module, "XInputGetCapabilities");
        proc(module, "XInputSetState");
    }
    print(TAG " DirectInput DirectInput8 XInput1.3+1.4_OK\r\n");
    proc(load("dsound.dll"), "DirectSoundCreate8");
    proc(load("xaudio2_7.dll"), "DllGetClassObject");
    proc(load("x3daudio1_7.dll"), "X3DAudioInitialize");
    audio("xaudio2_8.dll");
    audio("xaudio2_9.dll");
    print(TAG " DirectSound XAudio2.7+2.8+2.9 X3DAudio_OK\r\n");
}
#else
#include "render.inc"
#endif

extern "C" void entry() {
    suite();
    print(TAG "_OK\r\n");
    ExitProcess(0);
}

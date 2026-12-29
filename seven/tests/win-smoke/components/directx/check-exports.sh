#!/bin/bash
# Static counterpart of directx.cpp. A passing result checks availability only.
set -euo pipefail
export LC_ALL=C
WINEBASE=${WINEBASE:-/opt/wine-stable}
for arch in i386 x86_64; do
    base="$WINEBASE/lib/wine/$arch-windows"
    while read -r dll names; do
        exports=$(objdump -p "$base/$dll.dll" | awk '/\][[:space:]]+[0-9a-fA-F]+[[:space:]]+[[:alnum:]_]+$|\][[:space:]]+[[:alnum:]_]+$/ {print $NF}')
        for symbol in $names; do
            if ! grep -Fxq -- "$symbol" <<<"$exports"; then
                echo "$arch $dll.dll $symbol missing" >&2
                exit 1
            fi
        done
        printf '%s %s.dll %s\n' "$arch" "$dll" "$names"
    done <<'LIST'
ddraw DirectDrawCreateEx DirectDrawCreateClipper
d3d8 Direct3DCreate8
d3d9 Direct3DCreate9 Direct3DCreate9Ex
d3dx9_43 D3DXMatrixTranslation D3DXVec3TransformCoord
d3d10 D3D10CreateDevice D3D10CreateBlob
d3d10_1 D3D10CreateDevice1 D3D10CreateBlob
d3dcompiler_43 D3DCompile D3DCreateBlob
d3dcompiler_47 D3DCompile
dxgi CreateDXGIFactory1 CreateDXGIFactory2
d3d11 D3D11CreateDevice D3D11CreateDeviceAndSwapChain
d3d12 D3D12CreateDevice D3D12SerializeRootSignature
d2d1 D2D1CreateFactory D2D1InvertMatrix
dwrite DWriteCreateFactory
dxva2 DXVA2CreateDirect3DDeviceManager9
dinput DirectInputCreateW DllGetClassObject
dinput8 DirectInput8Create DllGetClassObject
xinput1_3 XInputGetState XInputGetCapabilities XInputSetState
xinput1_4 XInputGetState XInputGetCapabilities XInputSetState
dsound DirectSoundCreate8
xaudio2_7 DllGetClassObject
x3daudio1_7 X3DAudioInitialize
xaudio2_8 XAudio2Create X3DAudioInitialize
xaudio2_9 XAudio2Create X3DAudioInitialize
LIST
    printf 'SEVEN_DX_STATIC_%s_OK\n' "$arch"
done

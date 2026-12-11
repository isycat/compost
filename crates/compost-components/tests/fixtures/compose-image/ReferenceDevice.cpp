#include <d3d12.h>
#include <dxgi1_4.h>
#include <wrl/client.h>
#include <cstdint>

using Microsoft::WRL::ComPtr;

static ComPtr<IDXGIAdapter1> adapter;
static ComPtr<ID3D12Device> device;
static ComPtr<ID3D12CommandQueue> queue;

extern "C" __declspec(dllexport) HRESULT openDevice() {
    ComPtr<IDXGIFactory4> factory;
    HRESULT result = CreateDXGIFactory1(IID_PPV_ARGS(&factory));
    if (FAILED(result)) return result;

    for (UINT index = 0; ; ++index) {
        result = factory->EnumAdapters1(index, adapter.ReleaseAndGetAddressOf());
        if (FAILED(result)) return result;
        result = D3D12CreateDevice(adapter.Get(), D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device));
        if (SUCCEEDED(result)) break;
    }
    D3D12_COMMAND_QUEUE_DESC descriptor{};
    return device->CreateCommandQueue(&descriptor, IID_PPV_ARGS(&queue));
}

extern "C" __declspec(dllexport) void* gpuAdapter() { return adapter.Get(); }
extern "C" __declspec(dllexport) void* gpuDevice() { return device.Get(); }
extern "C" __declspec(dllexport) void* gpuQueue() { return queue.Get(); }

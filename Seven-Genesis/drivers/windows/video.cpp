/* SPDX-License-Identifier: MIT */
/* Diagnóstico PCI sem escrita para o controlador de vídeo VirtIO. */
#include "ntmini.h"

extern "C" const WCHAR service[] __attribute__((section(".rdata"))) =
    L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\SevenVideo";

class DisplayProbe final {
    static constexpr ULONG virtio_gpu = 0x10501af4;
    static constexpr ULONG display_class = 0x03;
    const ULONG slot;

    bool read(ULONG offset, ULONG &value) const noexcept
    {
        return __imp_HalGetBusDataByOffset(PCI_CONFIGURATION, 0, slot, &value,
                                           offset, sizeof(value)) == sizeof(value);
    }

public:
    explicit DisplayProbe(ULONG device) noexcept : slot(device) {}

    bool matches() const noexcept
    {
        ULONG id = 0;
        ULONG revision_and_class = 0;
        return read(0, id) && id == virtio_gpu && read(8, revision_and_class)
               && (revision_and_class >> 24) == display_class;
    }
};

extern "C" NTSTATUS DriverEntry(PDRIVER_OBJECT driver, PUNICODE_STRING path)
{
    UNICODE_STRING expected;
    if (!driver || !path || !path->Buffer || (path->Length & 1) ||
        path->Length == 0 || path->Length > path->MaximumLength)
        return STATUS_INVALID_PARAMETER;
    if (__imp_KeGetCurrentIrql() != 0)
        return STATUS_INVALID_DEVICE_STATE;
    __imp_RtlInitUnicodeString(&expected, service);
    if (!__imp_RtlEqualUnicodeString(path, &expected, 0))
        return STATUS_OBJECT_NAME_INVALID;

    for (ULONG slot = 0; slot < 32; ++slot)
        if (DisplayProbe(slot).matches())
            return STATUS_SUCCESS;
    return STATUS_NO_SUCH_DEVICE;
}

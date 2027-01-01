/* SPDX-License-Identifier: MIT */
/* Diagnóstico sem escrita para o dispositivo EDU do QEMU. ABI Microsoft x64. */
#include "ntmini.h"

#define EDU_ID 0x11e81234u

const WCHAR service[] __attribute__((section(".rdata"))) =
    L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\SevenEdu";

NTSTATUS DriverEntry(PDRIVER_OBJECT driver, PUNICODE_STRING path)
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

    /* PCI_SLOT_NUMBER usa os cinco bits inferiores para o dispositivo. */
    for (ULONG slot = 0; slot < 32; ++slot) {
        ULONG id = 0;
        ULONG n = __imp_HalGetBusDataByOffset(PCI_CONFIGURATION, 0, slot, &id,
                                               0, sizeof(id));
        if (n == sizeof(id) && id == EDU_ID)
            return STATUS_SUCCESS;
    }
    return STATUS_NO_SUCH_DEVICE;
}

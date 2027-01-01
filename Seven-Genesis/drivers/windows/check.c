/* SPDX-License-Identifier: MIT */
/* Apenas para o teste no host. Não faz parte dos .sys. */
#include "ntmini.h"

#define CHECK(x) do { if (!(x)) return __LINE__; } while (0)
#ifdef VIDEO
#define NAME L"SevenVideo"
#define ID 0x10501af4u
#else
#define NAME L"SevenEdu"
#define ID 0x11e81234u
#endif

extern NTSTATUS DriverEntry(PDRIVER_OBJECT, PUNICODE_STRING);
static UCHAR irql;
static ULONG where, target, category, reads, class_reads, short_read, invalid;
static UCHAR get_irql(void) { return irql; }

static void init(PUNICODE_STRING dst, const WCHAR *src)
{
    USHORT n = 0;
    while (src[n])
        ++n;
    dst->Length = n * 2;
    dst->MaximumLength = dst->Length + 2;
    dst->Buffer = (WCHAR *)src;
}

static UCHAR equal(const UNICODE_STRING *a, const UNICODE_STRING *b, UCHAR fold)
{
    if (fold || a->Length != b->Length)
        return 0;
    for (ULONG i = 0; i < a->Length / 2; ++i)
        if (a->Buffer[i] != b->Buffer[i])
            return 0;
    return 1;
}

static ULONG pci(ULONG type, ULONG bus, ULONG slot, void *dst, ULONG offset, ULONG n)
{
    if (type != 4 || bus != 0 || slot > 31 || !dst || n != 4 ||
        (offset != 0 && (offset != 8 || slot != where))) {
        invalid = 1;
        return 0;
    }
    if (offset == 0)
        ++reads;
    else
        ++class_reads;
    *(ULONG *)dst = slot == where ? (offset == 0 ? target : category) : 0xffffffffu;
    return short_read == offset ? 2 : 4;
}

UCHAR (*const __imp_KeGetCurrentIrql)(void) = get_irql;
void (*const __imp_RtlInitUnicodeString)(PUNICODE_STRING, const WCHAR *) = init;
UCHAR (*const __imp_RtlEqualUnicodeString)(const UNICODE_STRING *,
                                          const UNICODE_STRING *, UCHAR) = equal;
ULONG (*const __imp_HalGetBusDataByOffset)(ULONG, ULONG, ULONG, void *, ULONG, ULONG) = pci;

__attribute__((sysv_abi)) int main(void)
{
    WCHAR buffer[] = L"\\Registry\\Machine\\System\\CurrentControlSet\\Services\\" NAME;
    UNICODE_STRING path;
    init(&path, buffer);
    ULONG opaque = 0;
    PDRIVER_OBJECT driver = (PDRIVER_OBJECT)&opaque;
    CHECK(DriverEntry(0, &path) == STATUS_INVALID_PARAMETER);
    CHECK(DriverEntry(driver, 0) == STATUS_INVALID_PARAMETER);
    --path.Length;
    CHECK(DriverEntry(driver, &path) == STATUS_INVALID_PARAMETER);
    init(&path, buffer);
    path.MaximumLength = 0;
    CHECK(DriverEntry(driver, &path) == STATUS_INVALID_PARAMETER);
    init(&path, buffer);
    irql = 1;
    CHECK(DriverEntry(driver, &path) == STATUS_INVALID_DEVICE_STATE);
    irql = 0;
    buffer[1] = 'r';
    CHECK(DriverEntry(driver, &path) == STATUS_OBJECT_NAME_INVALID);
    buffer[1] = 'R';
    CHECK(!reads && !class_reads);
    target = ID;
    where = 31;
    short_read = 0;
    category = 0x03000102u;
    CHECK(DriverEntry(driver, &path) == STATUS_NO_SUCH_DEVICE);
    CHECK(reads == 32 && !class_reads);
    reads = 0;
    short_read = 99;
    target ^= 1;
    CHECK(DriverEntry(driver, &path) == STATUS_NO_SUCH_DEVICE);
    CHECK(reads == 32 && !class_reads);
    target = ID;
#ifdef VIDEO
    category = 0x02000102u;
    CHECK(DriverEntry(driver, &path) == STATUS_NO_SUCH_DEVICE);
    category = 0x03000102u;
    short_read = 8;
    CHECK(DriverEntry(driver, &path) == STATUS_NO_SUCH_DEVICE);
    short_read = 99;
    CHECK(class_reads == 2);
    class_reads = 0;
#endif
    for (where = 0; where < 32; ++where) {
        reads = 0;
        CHECK(DriverEntry(driver, &path) == STATUS_SUCCESS);
        CHECK(reads == where + 1);
    }
#ifdef VIDEO
    CHECK(class_reads == 32);
#else
    CHECK(!class_reads);
#endif
    CHECK(!invalid);
    return 0;
}

/* SPDX-License-Identifier: MIT */
/* Somente os tipos e símbolos usados pelos diagnósticos. */
#ifndef SEVEN_NTMINI_H
#define SEVEN_NTMINI_H

#ifdef __cplusplus
extern "C" {
#else
#define static_assert _Static_assert
#endif

typedef unsigned char UCHAR;
typedef unsigned short USHORT;
#ifdef __cplusplus
typedef wchar_t WCHAR;
#else
typedef unsigned short WCHAR;
#endif
typedef unsigned int ULONG;
typedef int NTSTATUS;
typedef struct _DRIVER_OBJECT *PDRIVER_OBJECT;
typedef struct _UNICODE_STRING {
    USHORT Length;
    USHORT MaximumLength;
    WCHAR *Buffer;
} UNICODE_STRING, *PUNICODE_STRING;

static_assert(sizeof(UNICODE_STRING) == 16, "UNICODE_STRING x64");
static_assert(sizeof(ULONG) == 4, "ULONG de 32 bits");
static_assert(sizeof(L'A') == 2, "UTF-16");

#define STATUS_SUCCESS ((NTSTATUS)0)
#define STATUS_INVALID_PARAMETER ((NTSTATUS)0xc000000du)
#define STATUS_NO_SUCH_DEVICE ((NTSTATUS)0xc000000eu)
#define STATUS_INVALID_DEVICE_STATE ((NTSTATUS)0xc0000184u)
#define STATUS_OBJECT_NAME_INVALID ((NTSTATUS)0xc0000033u)
#define PCI_CONFIGURATION 4u

/* GCC para ELF não tem dllimport. Nomeamos as entradas da IAT explicitamente. */
extern UCHAR (*const __imp_KeGetCurrentIrql)(void);
extern void (*const __imp_RtlInitUnicodeString)(PUNICODE_STRING, const WCHAR *);
extern UCHAR (*const __imp_RtlEqualUnicodeString)(const UNICODE_STRING *,
                                                 const UNICODE_STRING *, UCHAR);
extern ULONG (*const __imp_HalGetBusDataByOffset)(ULONG, ULONG, ULONG, void *,
                                                  ULONG, ULONG);

#ifdef __cplusplus
}
#endif
#endif

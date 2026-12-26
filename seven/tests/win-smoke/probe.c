#include <windows.h>

int main(void)
{
    static const char win32[] = "SEVEN_PE32";
    static const char win64[] = "SEVEN_PE64";
    const char *message = sizeof(void *) == 8 ? win64 : win32;
    DWORD size = (DWORD)lstrlenA(message);
    DWORD written = 0;

    if (!WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), message, size, &written, NULL))
        return 1;

    return written == size ? 0 : 2;
}

// Compile for Windows with -lopengl32 -lgdi32. Run inside the isolated guest.
#include <windows.h>
#include <GL/gl.h>
#include <stdio.h>
#include <string.h>

static LRESULT CALLBACK handle(HWND w, UINT msg, WPARAM param, LPARAM other) {
    if (msg == WM_CHAR) {
        printf("SEVEN_CHAR %lu\n", (unsigned long)param);
        fflush(stdout);
    }
    return DefWindowProcW(w, msg, param, other);
}

static void process(DWORD duration) {
    DWORD start = GetTickCount();
    MSG msg;
    while (GetTickCount() - start < duration) {
        while (PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Sleep(10);
    }
}

int main(void) {
    WNDCLASSW cls = {0};
    cls.lpfnWndProc = handle;
    cls.hInstance = GetModuleHandleW(NULL);
    cls.hIcon = LoadIcon(NULL, IDI_APPLICATION);
    cls.hCursor = LoadCursor(NULL, IDC_ARROW);
    cls.lpszClassName = L"SevenProbe";
    cls.style = CS_OWNDC;
    if (!RegisterClassW(&cls)) return 1;
    HWND w = CreateWindowW(cls.lpszClassName, L"Seven OS  /  OpenGL", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                           CW_USEDEFAULT, CW_USEDEFAULT, 620, 360, NULL, NULL, cls.hInstance, NULL);
    if (!w) return 2;
    SetForegroundWindow(w);
    process(1200);
    if (OpenClipboard(w)) {
        HANDLE data = GetClipboardData(CF_UNICODETEXT);
        WCHAR *text = data ? GlobalLock(data) : NULL;
        if (text && !wcscmp(text, L"Seven-Qt")) puts("SEVEN_CLIP_IN_OK");
        if (text) GlobalUnlock(data);
        const WCHAR reply[] = L"Seven-Wine";
        HANDLE mem = GlobalAlloc(GMEM_MOVEABLE, sizeof(reply));
        if (!mem) return 3;
        memcpy(GlobalLock(mem), reply, sizeof(reply));
        GlobalUnlock(mem);
        EmptyClipboard();
        if (SetClipboardData(CF_UNICODETEXT, mem)) puts("SEVEN_CLIP_SET");
        CloseClipboard();
    }
    HDC dc = GetDC(w);
    PIXELFORMATDESCRIPTOR fmt = {0};
    fmt.nSize = sizeof(fmt);
    fmt.nVersion = 1;
    fmt.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    fmt.iPixelType = PFD_TYPE_RGBA;
    fmt.cColorBits = 24;
    if (!SetPixelFormat(dc, ChoosePixelFormat(dc, &fmt), &fmt)) return 4;
    HGLRC gl = wglCreateContext(dc);
    if (!gl || !wglMakeCurrent(dc, gl)) return 5;
    printf("OpenGL %s on %s\n", glGetString(GL_VERSION), glGetString(GL_RENDERER));
    glClearColor(.05f, .12f, .26f, 1.0f);
    glClear(GL_COLOR_BUFFER_BIT);
    glBegin(GL_TRIANGLES);
    glColor3f(.15f,.90f,.83f); glVertex2f(-.50f,-.7f);
    glColor3f(.38f,.34f,.97f); glVertex2f(.50f,-.7f);
    glColor3f(.27f,.80f,1); glVertex2f(0,.7f);
    glEnd();
    unsigned char pixel[4];
    glReadPixels(2,2,1,1,GL_RGBA,GL_UNSIGNED_BYTE,pixel);
    if (glGetError() || pixel[2] < 60 || pixel[2] > 72 || !SwapBuffers(dc)) return 6;
    puts("SEVEN_WIN_GL_OK");
    fflush(stdout);
    process(18000);
    wglMakeCurrent(NULL, NULL);
    wglDeleteContext(gl);
    DestroyWindow(w);
    return 0;
}

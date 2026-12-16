// Run from a console on Windows 11. Use only empty, disposable test windows.
// Zig: zig cc -target x86_64-windows-gnu -O2 windows.c -limm32 -luser32 -o probe.exe
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <imm.h>
#include <stdio.h>

// Legacy IMM driver commands are absent from some public SDKs.
#ifndef IMC_GETOPENSTATUS
#define IMC_GETCONVERSIONMODE 1
#define IMC_SETCONVERSIONMODE 2
#define IMC_GETOPENSTATUS 5
#define IMC_SETOPENSTATUS 6
#endif

typedef struct {
    HWND top, focus;
    DWORD tid;
    HKL layout;
    DWORD_PTR open, conversion;
} Sample;

static BOOL send_ime(HWND focus, WPARAM command, LPARAM arg, DWORD_PTR *out) {
    HWND ime = ImmGetDefaultIMEWnd(focus);
    return ime && SendMessageTimeoutW(ime, WM_IME_CONTROL, command, arg,
                                      SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT, 50, out);
}

static BOOL read_state(Sample *s) {
    if (!IsWindow(s->focus) || GetWindowThreadProcessId(s->focus, NULL) != s->tid)
        return FALSE;
    s->layout = GetKeyboardLayout(s->tid);
    return s->layout && send_ime(s->focus, IMC_GETOPENSTATUS, 0, &s->open) &&
           send_ime(s->focus, IMC_GETCONVERSIONMODE, 0, &s->conversion);
}

static BOOL capture(Sample *s) {
    GUITHREADINFO g = {.cbSize = sizeof(g)};
    s->top = GetForegroundWindow();
    if (!s->top || !GetGUIThreadInfo(0, &g) || !g.hwndFocus)
        return FALSE;
    s->focus = g.hwndFocus;
    s->tid = GetWindowThreadProcessId(s->focus, NULL);
    return read_state(s);
}

static BOOL same_focus(const Sample *s) {
    GUITHREADINFO g = {.cbSize = sizeof(g)};
    return GetForegroundWindow() == s->top && GetGUIThreadInfo(0, &g) && g.hwndFocus == s->focus &&
           GetWindowThreadProcessId(s->focus, NULL) == s->tid;
}

static BOOL layout(Sample *s, HKL id) {
    if (!same_focus(s))
        return FALSE;
    if (GetKeyboardLayout(s->tid) != id) {
        if (!PostMessageW(s->focus, WM_INPUTLANGCHANGEREQUEST, 0, (LPARAM)id))
            return FALSE;
        Sleep(50); // One delayed observation of the async request.
    }
    return same_focus(s) && GetKeyboardLayout(s->tid) == id;
}

static BOOL set_mode(Sample *s, DWORD_PTR open, DWORD_PTR conversion) {
    DWORD_PTR result;
    if (!same_focus(s) || !send_ime(s->focus, IMC_SETOPENSTATUS, TRUE, &result) || !same_focus(s) ||
        !send_ime(s->focus, IMC_SETCONVERSIONMODE, (LPARAM)conversion, &result) ||
        (!open && (!same_focus(s) || !send_ime(s->focus, IMC_SETOPENSTATUS, FALSE, &result))))
        return FALSE;
    return same_focus(s) && read_state(s) && s->open == open &&
           (!open || (s->conversion & IME_CMODE_NATIVE) == (conversion & IME_CMODE_NATIVE));
}

int main(void) {
    HKL ids[128], zh = NULL, alt = NULL;
    int n = GetKeyboardLayoutList(128, ids);
    for (int i = 0; i < n; i++) {
        if (LOWORD((ULONG_PTR)ids[i]) == 0x0804)
            zh = ids[i];
        else if (LOWORD((ULONG_PTR)ids[i]) == 0x0409)
            alt = ids[i];
    }
    if (!zh || !RegisterHotKey(NULL, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F8) ||
        !RegisterHotKey(NULL, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F9)) {
        puts("Need Simplified Chinese and free Ctrl+Alt+F8/F9.");
        return 1;
    }
    puts(
        "Select Microsoft Pinyin. In each empty test window press Ctrl+Alt+F8 once. Ctrl+Alt+F9 quits.");
    Sample previous = {0};
    MSG m;
    while (GetMessageW(&m, NULL, 0, 0) > 0) {
        if (m.message != WM_HOTKEY)
            continue;
        if (previous.focus && previous.top != GetForegroundWindow()) {
            Sample old = previous;
            if (!read_state(&old))
                puts("departed=unreadable");
            else
                printf("departed_match=%d\n", old.layout == previous.layout &&
                                                  old.open == previous.open &&
                                                  old.conversion == previous.conversion);
        }
        if (m.wParam == 2)
            break;
        Sample start = {0};
        if (!capture(&start)) {
            puts("unreadable");
            continue;
        }
        if (LOWORD((ULONG_PTR)start.layout) != 0x0804) {
            puts("Start in Microsoft Pinyin.");
            continue;
        }
        zh = start.layout;
        Sample s = start;
        int attempted = 0, source_fail = 0, mode_fail = 0;
        for (int i = 0; i < 50 && same_focus(&s); i++) {
            attempted++;
            if (alt && (!layout(&s, alt) || !layout(&s, zh))) {
                source_fail++;
                continue;
            }
            DWORD_PTR flags = (start.conversion & ~IME_CMODE_NATIVE) | ((i % 2) ? IME_CMODE_NATIVE : 0);
            if (!set_mode(&s, TRUE, flags) && !set_mode(&s, i % 2, flags))
                mode_fail++;
        }
        BOOL restored = layout(&s, start.layout) && set_mode(&s, start.open, start.conversion);
        printf("attempts=%d source_tested=%d source_fail=%d mode_fail=%d restored=%d\n", attempted,
               alt != NULL, source_fail, mode_fail, restored);
        if (restored)
            previous = s;
        else {
            puts("Stopped. Check original input mode.");
            return 2;
        }
    }
}

// Windows 11 Spike 2 probe for TypePilot.
// Modes:
//   1) Read-only inspection (no focus steal, safe anywhere):
//        TypePilot-Windows-Probe.exe --inspect
//   2) Dedicated window + real typing first-character & false-switch test:
//        TypePilot-Windows-Probe.exe --self-test [rounds]
//   3) Multi-host interactive probe (Win32, Terminal, UWP, Notepad, Electron):
//        TypePilot-Windows-Probe.exe [--interactive]
//        (Press Ctrl+Alt+F8 in each empty disposable window; Ctrl+Alt+F9 checks departure & quits.)
//   4) Usage & safety summary (no window, hotkey, or COM side effects):
//        TypePilot-Windows-Probe.exe --help
//
// Build with Zig:
//   zig cc -target x86_64-windows-gnu -O2 -s -Wall -Wextra -Werror \
//       platforms/windows/spikes/windows.c \
//       -limm32 -luser32 -lole32 -loleaut32 -ladvapi32 -luuid \
//       -o target/TypePilot-Windows-Probe.exe

#define COBJMACROS
#define CINTERFACE
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <imm.h>
#include <msctf.h>
#include <objbase.h>
#include <oleauto.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef IMC_GETOPENSTATUS
#define IMC_GETCONVERSIONMODE 1
#define IMC_SETCONVERSIONMODE 2
#define IMC_GETOPENSTATUS 5
#define IMC_SETOPENSTATUS 6
#endif

#ifndef TF_IPP_FLAG_ACTIVE
#define TF_IPP_FLAG_ACTIVE 0x00000001
#define TF_IPP_FLAG_ENABLED 0x00000002
#endif

#ifndef SPI_GETTHREADLOCALINPUTSETTINGS
#define SPI_GETTHREADLOCALINPUTSETTINGS 0x104E
#endif

static const GUID kGuidTfcatTipKeyboard = {
    0x34745C63, 0xB2F0, 0x4784, {0x8B, 0x67, 0x5E, 0x12, 0xC8, 0x70, 0x1A, 0x31}};

typedef struct {
    DWORD profile_type;
    LANGID langid;
    CLSID clsid;
    GUID guid_profile;
    HKL hkl;
    DWORD flags;
    BOOL keyboard_tip;
    char desc[160];
} TsfEntry;

typedef struct {
    HWND top;
    HWND focus;
    DWORD top_pid;
    DWORD focus_pid;
    DWORD tid;
    BOOL uwp_unwrapped;
    char top_class[96];
    char focus_class[96];
    HKL layout;
    BOOL ime_present;
    BOOL ime_readable;
    DWORD_PTR open;
    DWORD_PTR conversion;
} Sample;

static void wide_to_utf8(const WCHAR *src, char *dst, int cap) {
    if (!cap)
        return;
    dst[0] = '\0';
    if (!src)
        return;
    int n = WideCharToMultiByte(CP_UTF8, 0, src, -1, dst, cap, NULL, NULL);
    if (n <= 0)
        dst[0] = '\0';
    dst[cap - 1] = '\0';
}

static void guid_to_str(const GUID *g, char out[40]) {
    snprintf(out, 40, "{%08lX-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}",
             (unsigned long)g->Data1, g->Data2, g->Data3, g->Data4[0], g->Data4[1], g->Data4[2],
             g->Data4[3], g->Data4[4], g->Data4[5], g->Data4[6], g->Data4[7]);
}

static void get_class_utf8(HWND hwnd, char *buf, int cap) {
    WCHAR wbuf[96] = {0};
    if (hwnd && GetClassNameW(hwnd, wbuf, 95) > 0)
        wide_to_utf8(wbuf, buf, cap);
    else if (cap > 0)
        buf[0] = '\0';
}

static BOOL send_ime(HWND focus, WPARAM command, LPARAM arg, DWORD_PTR *out) {
    HWND ime = ImmGetDefaultIMEWnd(focus);
    if (!ime)
        return FALSE;
    return SendMessageTimeoutW(ime, WM_IME_CONTROL, command, arg,
                               SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT, 50, out) != 0;
}

typedef struct {
    DWORD shell_pid;
    HWND best;
} UnwrapCtx;

static BOOL CALLBACK find_real_child_proc(HWND child, LPARAM lparam) {
    UnwrapCtx *ctx = (UnwrapCtx *)lparam;
    DWORD pid = 0;
    GetWindowThreadProcessId(child, &pid);
    if (pid && pid != ctx->shell_pid && IsWindowVisible(child)) {
        WCHAR cls[64] = {0};
        GetClassNameW(child, cls, 63);
        ctx->best = child;
        if (wcscmp(cls, L"Windows.UI.Core.CoreWindow") == 0)
            return FALSE;
    }
    return TRUE;
}

static BOOL read_state(Sample *s) {
    if (!IsWindow(s->focus) || GetWindowThreadProcessId(s->focus, NULL) != s->tid)
        return FALSE;
    s->layout = GetKeyboardLayout(s->tid);
    s->ime_present = ImmGetDefaultIMEWnd(s->focus) != NULL;
    s->ime_readable = FALSE;
    if (!s->layout || !s->ime_present)
        return FALSE;
    s->ime_readable = send_ime(s->focus, IMC_GETOPENSTATUS, 0, &s->open) &&
                      send_ime(s->focus, IMC_GETCONVERSIONMODE, 0, &s->conversion);
    return s->ime_readable;
}

static BOOL capture_foreground(Sample *s, BOOL require_ime) {
    memset(s, 0, sizeof(*s));
    s->top = GetForegroundWindow();
    if (!s->top)
        return FALSE;
    GetWindowThreadProcessId(s->top, &s->top_pid);
    get_class_utf8(s->top, s->top_class, (int)sizeof(s->top_class));

    GUITHREADINFO g;
    memset(&g, 0, sizeof(g));
    g.cbSize = sizeof(g);
    HWND candidate = NULL;
    if (GetGUIThreadInfo(0, &g) && g.hwndFocus &&
        (g.hwndFocus == s->top || g.hwndActive == s->top || IsChild(s->top, g.hwndFocus)))
        candidate = g.hwndFocus;

    // Unwrap UWP ApplicationFrameHost.exe shell to reach CoreWindow / real app process.
    if (strcmp(s->top_class, "ApplicationFrameWindow") == 0) {
        DWORD cand_pid = 0;
        if (candidate)
            GetWindowThreadProcessId(candidate, &cand_pid);
        if (!candidate || cand_pid == s->top_pid) {
            UnwrapCtx ctx = {.shell_pid = s->top_pid, .best = NULL};
            EnumChildWindows(s->top, find_real_child_proc, (LPARAM)&ctx);
            if (ctx.best) {
                candidate = ctx.best;
                s->uwp_unwrapped = TRUE;
            }
        } else if (cand_pid != s->top_pid) {
            s->uwp_unwrapped = TRUE;
        }
    }
    s->focus = candidate ? candidate : s->top;
    s->tid = GetWindowThreadProcessId(s->focus, &s->focus_pid);
    get_class_utf8(s->focus, s->focus_class, (int)sizeof(s->focus_class));
    s->layout = GetKeyboardLayout(s->tid);
    s->ime_present = ImmGetDefaultIMEWnd(s->focus) != NULL;
    if (!require_ime) {
        if (s->ime_present) {
            s->ime_readable = send_ime(s->focus, IMC_GETOPENSTATUS, 0, &s->open) &&
                              send_ime(s->focus, IMC_GETCONVERSIONMODE, 0, &s->conversion);
        }
        return s->tid != 0;
    }
    return read_state(s);
}

static BOOL same_focus(const Sample *s) {
    Sample now;
    if (!capture_foreground(&now, FALSE))
        return FALSE;
    return now.top == s->top && now.focus == s->focus && now.tid == s->tid;
}

static int enumerate_tsf_profiles(TsfEntry *entries, int max_entries) {
    ITfInputProcessorProfileMgr *mgr = NULL;
    ITfInputProcessorProfiles *profiles = NULL;
    HRESULT hr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, NULL, CLSCTX_INPROC_SERVER,
                                  &IID_ITfInputProcessorProfileMgr, (void **)&mgr);
    if (FAILED(hr) || !mgr)
        return 0;
    (void)ITfInputProcessorProfileMgr_QueryInterface(mgr, &IID_ITfInputProcessorProfiles,
                                                     (void **)&profiles);
    IEnumTfInputProcessorProfiles *enumerator = NULL;
    hr = ITfInputProcessorProfileMgr_EnumProfiles(mgr, 0, &enumerator);
    int count = 0;
    if (SUCCEEDED(hr) && enumerator) {
        TF_INPUTPROCESSORPROFILE p;
        ULONG fetched = 0;
        while (count < max_entries &&
               IEnumTfInputProcessorProfiles_Next(enumerator, 1, &p, &fetched) == S_OK &&
               fetched == 1) {
            if (!(p.dwFlags & TF_IPP_FLAG_ENABLED))
                continue;
            TsfEntry *e = &entries[count];
            memset(e, 0, sizeof(*e));
            e->profile_type = p.dwProfileType;
            e->langid = p.langid;
            e->clsid = p.clsid;
            e->guid_profile = p.guidProfile;
            e->hkl = p.hkl;
            e->flags = p.dwFlags;
            e->keyboard_tip =
                (p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT) ||
                (memcmp(&p.catid, &kGuidTfcatTipKeyboard, sizeof(GUID)) == 0 && p.langid != 0);
            if (p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR && profiles) {
                BSTR bstr = NULL;
                if (SUCCEEDED(ITfInputProcessorProfiles_GetLanguageProfileDescription(
                        profiles, &p.clsid, p.langid, &p.guidProfile, &bstr)) &&
                    bstr) {
                    wide_to_utf8(bstr, e->desc, (int)sizeof(e->desc));
                    SysFreeString(bstr);
                }
            } else {
                snprintf(e->desc, sizeof(e->desc), "HKL:0x%08llX",
                         (unsigned long long)(ULONG_PTR)p.hkl);
            }
            count++;
        }
        IEnumTfInputProcessorProfiles_Release(enumerator);
    }
    if (profiles)
        ITfInputProcessorProfiles_Release(profiles);
    ITfInputProcessorProfileMgr_Release(mgr);
    return count;
}

static int read_per_window_pref_bit(void) {
    HKEY key = NULL;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"Control Panel\\Desktop", 0, KEY_READ, &key) !=
        ERROR_SUCCESS)
        return -1;
    BYTE mask[16] = {0};
    DWORD type = 0, size = sizeof(mask);
    LONG rc = RegQueryValueExW(key, L"UserPreferencesMask", NULL, &type, mask, &size);
    RegCloseKey(key);
    if (rc != ERROR_SUCCESS || size < 5)
        return -1;
    // Byte 4 bit 0x80 backs the per-window input method preference on Windows 11.
    return (mask[4] & 0x80) ? 1 : 0;
}

static int read_spi_thread_local_ime(void) {
    BOOL enabled = FALSE;
    if (!SystemParametersInfoW(SPI_GETTHREADLOCALINPUTSETTINGS, 0, &enabled, 0))
        return -1;
    return enabled ? 1 : 0;
}

static BOOL switch_layout(Sample *s, HKL id) {
    if (!same_focus(s))
        return FALSE;
    if (GetKeyboardLayout(s->tid) != id) {
        if (!PostMessageW(s->focus, WM_INPUTLANGCHANGEREQUEST, 0, (LPARAM)id))
            return FALSE;
        Sleep(50);
    }
    return same_focus(s) && GetKeyboardLayout(s->tid) == id;
}

static BOOL set_mode(Sample *s, DWORD_PTR open, DWORD_PTR conversion) {
    DWORD_PTR result = 0;
    if (!same_focus(s) || !send_ime(s->focus, IMC_SETOPENSTATUS, TRUE, &result) || !same_focus(s) ||
        !send_ime(s->focus, IMC_SETCONVERSIONMODE, (LPARAM)conversion, &result) ||
        (!open && (!same_focus(s) || !send_ime(s->focus, IMC_SETOPENSTATUS, FALSE, &result))))
        return FALSE;
    return same_focus(s) && read_state(s) && s->open == open &&
           (!open || (s->conversion & IME_CMODE_NATIVE) == (conversion & IME_CMODE_NATIVE));
}

static int run_inspect(void) {
    HKL hkls[128];
    int hkl_count = GetKeyboardLayoutList(128, hkls);
    printf("mode=inspect hkl_count=%d per_window_pref_bit=%d spi_thread_local_ime=%d\n", hkl_count,
           read_per_window_pref_bit(), read_spi_thread_local_ime());
    for (int i = 0; i < hkl_count; i++) {
        printf("hkl[%d]=0x%08llX lang=0x%04X\n", i, (unsigned long long)(ULONG_PTR)hkls[i],
               (unsigned)LOWORD((ULONG_PTR)hkls[i]));
    }
    TsfEntry entries[64];
    int tsf_count = enumerate_tsf_profiles(entries, 64);
    int kbd_count = 0;
    for (int i = 0; i < tsf_count; i++) {
        if (entries[i].keyboard_tip)
            kbd_count++;
    }
    printf("tsf_enabled_count=%d tsf_keyboard_count=%d\n", tsf_count, kbd_count);
    for (int i = 0; i < tsf_count; i++) {
        char clsid_s[40], prof_s[40];
        guid_to_str(&entries[i].clsid, clsid_s);
        guid_to_str(&entries[i].guid_profile, prof_s);
        printf("tsf[%d] type=%lu lang=0x%04X kbd=%d active=%d clsid=%s profile=%s desc=\"%s\"\n",
               i, (unsigned long)entries[i].profile_type, (unsigned)entries[i].langid,
               entries[i].keyboard_tip ? 1 : 0, (entries[i].flags & TF_IPP_FLAG_ACTIVE) ? 1 : 0,
               clsid_s, prof_s, entries[i].desc);
    }
    Sample fg;
    if (capture_foreground(&fg, FALSE)) {
        printf("foreground top_class=\"%s\" focus_class=\"%s\" uwp_unwrapped=%d "
               "layout=0x%08llX ime_wnd=%d ime_readable=%d open=%llu conv=0x%llX\n",
               fg.top_class, fg.focus_class, fg.uwp_unwrapped,
               (unsigned long long)(ULONG_PTR)fg.layout, fg.ime_present, fg.ime_readable,
               (unsigned long long)fg.open, (unsigned long long)fg.conversion);
    } else {
        puts("foreground=unavailable");
    }
    puts("inspect_ok=1");
    return 0;
}

static void pump_messages(DWORD wait_ms) {
    DWORD start = GetTickCount();
    MSG msg;
    for (;;) {
        while (PeekMessageW(&msg, NULL, 0, 0, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if (GetTickCount() - start >= wait_ms)
            break;
        Sleep(5);
    }
}

typedef enum {
    TYPED_OK = 0,
    TYPED_MISMATCH = 1,
    TYPED_ABORT_FOCUS = 2,
} TypedResult;

static BOOL user_modifier_down(void) {
    return ((GetAsyncKeyState(VK_SHIFT) | GetAsyncKeyState(VK_CONTROL) | GetAsyncKeyState(VK_MENU) |
             GetAsyncKeyState(VK_LWIN) | GetAsyncKeyState(VK_RWIN)) &
            0x8000) != 0;
}

static BOOL self_test_owns_focus(HWND top, HWND edit) {
    return IsWindow(top) && IsWindow(edit) && !IsIconic(top) && GetForegroundWindow() == top &&
           GetFocus() == edit && !user_modifier_down();
}

static BOOL send_key_tap(WORD vk) {
    INPUT in[2];
    memset(in, 0, sizeof(in));
    in[0].type = INPUT_KEYBOARD;
    in[0].ki.wVk = vk;
    in[1].type = INPUT_KEYBOARD;
    in[1].ki.wVk = vk;
    in[1].ki.dwFlags = KEYEVENTF_KEYUP;
    return SendInput(2, in, sizeof(INPUT)) == 2;
}

static TypedResult verify_typed_first_char(HWND top, HWND edit, BOOL expect_native) {
    if (!self_test_owns_focus(top, edit))
        return TYPED_ABORT_FOCUS;
    SetWindowTextW(edit, L"");
    pump_messages(10);
    if (!self_test_owns_focus(top, edit))
        return TYPED_ABORT_FOCUS;
    const WORD seq[3] = {'N', 'I', VK_SPACE};
    for (int i = 0; i < 3; i++) {
        if (!self_test_owns_focus(top, edit))
            return TYPED_ABORT_FOCUS;
        if (!send_key_tap(seq[i]))
            return TYPED_MISMATCH;
        pump_messages(25);
        if (!self_test_owns_focus(top, edit))
            return TYPED_ABORT_FOCUS;
    }
    pump_messages(60);
    if (!self_test_owns_focus(top, edit))
        return TYPED_ABORT_FOCUS;
    WCHAR text[64] = {0};
    GetWindowTextW(edit, text, 63);
    SetWindowTextW(edit, L"");
    if (expect_native)
        return text[0] >= 0x4E00 && text[0] <= 0x9FFF ? TYPED_OK : TYPED_MISMATCH;
    return ((text[0] == L'n' || text[0] == L'N') && (text[1] == L'i' || text[1] == L'I'))
               ? TYPED_OK
               : TYPED_MISMATCH;
}

static int cmp_double(const void *a, const void *b) {
    double da = *(const double *)a, db = *(const double *)b;
    return (da > db) - (da < db);
}

static int run_self_test(int rounds) {
    if (rounds < 2 || rounds > 500)
        rounds = 50;
    WNDCLASSW wc;
    memset(&wc, 0, sizeof(wc));
    wc.lpfnWndProc = DefWindowProcW;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.lpszClassName = L"TypePilotSpike2Window";
    RegisterClassW(&wc);

    HWND top = CreateWindowExW(0, wc.lpszClassName, L"TypePilot Spike 2 Probe",
                               WS_OVERLAPPEDWINDOW | WS_VISIBLE, 120, 120, 420, 180, NULL, NULL,
                               wc.hInstance, NULL);
    HWND edit = CreateWindowExW(0, L"EDIT", L"", WS_CHILD | WS_VISIBLE | WS_BORDER | ES_LEFT, 16,
                                16, 360, 40, top, NULL, wc.hInstance, NULL);
    if (!top || !edit) {
        if (top)
            DestroyWindow(top);
        puts("self_test_window_failed=1");
        return 1;
    }
    ShowWindow(top, SW_SHOWNORMAL);
    SetForegroundWindow(top);
    SetFocus(edit);
    pump_messages(120);

    Sample start;
    if (!self_test_owns_focus(top, edit) || !capture_foreground(&start, TRUE) ||
        start.top != top || start.focus != edit || LOWORD((ULONG_PTR)start.layout) != 0x0804) {
        DestroyWindow(top);
        puts("self_test_abort=need_foreground_chinese_ime");
        return 1;
    }

    LARGE_INTEGER freq;
    QueryPerformanceFrequency(&freq);
    double *durations = (double *)calloc((size_t)rounds, sizeof(double));
    if (!durations) {
        DestroyWindow(top);
        puts("self_test_alloc_failed=1");
        return 1;
    }
    int attempted = 0, readback_fail = 0, typed_fail = 0, false_switches = 0;
    BOOL focus_lost = FALSE;
    Sample s = start;

    for (int i = 0; i < rounds; i++) {
        if (!self_test_owns_focus(top, edit)) {
            focus_lost = TRUE;
            puts("aborted_focus_lost=1");
            break;
        }
        BOOL want_native = (i % 2) == 1;
        DWORD_PTR flags =
            (start.conversion & ~(DWORD_PTR)IME_CMODE_NATIVE) | (want_native ? IME_CMODE_NATIVE : 0);
        LARGE_INTEGER t0, t1;
        QueryPerformanceCounter(&t0);
        BOOL rb_ok = set_mode(&s, TRUE, flags) || set_mode(&s, want_native, flags);
        QueryPerformanceCounter(&t1);

        if (!self_test_owns_focus(top, edit)) {
            focus_lost = TRUE;
            puts("aborted_focus_lost=1");
            break;
        }
        TypedResult tr = verify_typed_first_char(top, edit, want_native);
        if (tr == TYPED_ABORT_FOCUS) {
            focus_lost = TRUE;
            puts("aborted_focus_lost=1");
            break;
        }
        durations[attempted] = (double)(t1.QuadPart - t0.QuadPart) * 1000.0 / (double)freq.QuadPart;
        attempted++;
        if (!rb_ok)
            readback_fail++;
        if (tr != TYPED_OK) {
            typed_fail++;
            if (rb_ok)
                false_switches++;
        }
    }

    BOOL restored = self_test_owns_focus(top, edit) && set_mode(&s, start.open, start.conversion);
    double p50 = 0.0, p95 = 0.0;
    if (attempted > 0) {
        qsort(durations, (size_t)attempted, sizeof(double), cmp_double);
        p50 = durations[(attempted - 1) * 50 / 100];
        p95 = durations[(attempted - 1) * 95 / 100];
    }
    printf("mode=self-test attempts=%d readback_fail=%d typed_fail=%d false_switches=%d "
           "aborted_focus=%d call_p50_ms=%.3f call_p95_ms=%.3f restored=%d\n",
           attempted, readback_fail, typed_fail, false_switches, focus_lost ? 1 : 0, p50, p95,
           restored);
    free(durations);
    DestroyWindow(top);
    return (!focus_lost && attempted == rounds && readback_fail == 0 && typed_fail == 0 && restored)
               ? 0
               : 2;
}

static int run_interactive_hotkeys(void) {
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
        puts("Need Simplified Chinese (0x0804) and free Ctrl+Alt+F8/F9.");
        return 1;
    }
    printf("per_window_pref_bit=%d\n", read_per_window_pref_bit());
    puts("Select a Chinese IME. Press Ctrl+Alt+F8 in each empty test window. Ctrl+Alt+F9 checks departure & quits.");

    Sample previous;
    memset(&previous, 0, sizeof(previous));
    MSG m;
    while (GetMessageW(&m, NULL, 0, 0) > 0) {
        if (m.message != WM_HOTKEY)
            continue;
        if (previous.focus && previous.top != GetForegroundWindow()) {
            Sample old = previous;
            if (!read_state(&old))
                puts("departed_readable=0");
            else
                printf("departed_readable=1 departed_match=%d\n",
                       old.layout == previous.layout && old.open == previous.open &&
                           (old.conversion & IME_CMODE_NATIVE) ==
                               (previous.conversion & IME_CMODE_NATIVE));
        }
        if (m.wParam == 2)
            break;
        Sample start;
        if (!capture_foreground(&start, TRUE)) {
            puts("capture=unreadable");
            continue;
        }
        if (LOWORD((ULONG_PTR)start.layout) != 0x0804) {
            puts("Start in Simplified Chinese IME.");
            continue;
        }
        zh = start.layout;
        Sample s = start;
        int attempted = 0, source_fail = 0, mode_fail = 0;
        for (int i = 0; i < 50 && same_focus(&s); i++) {
            attempted++;
            if (alt && (!switch_layout(&s, alt) || !switch_layout(&s, zh))) {
                source_fail++;
                continue;
            }
            DWORD_PTR flags =
                (start.conversion & ~(DWORD_PTR)IME_CMODE_NATIVE) | ((i % 2) ? IME_CMODE_NATIVE : 0);
            if (!set_mode(&s, TRUE, flags) && !set_mode(&s, i % 2, flags))
                mode_fail++;
        }
        BOOL restored = switch_layout(&s, start.layout) && set_mode(&s, start.open, start.conversion);
        printf("host top_class=\"%s\" focus_class=\"%s\" uwp_unwrapped=%d attempts=%d "
               "source_tested=%d source_fail=%d mode_fail=%d restored=%d\n",
               start.top_class, start.focus_class, start.uwp_unwrapped, attempted, alt != NULL,
               source_fail, mode_fail, restored);
        if (restored)
            previous = s;
        else {
            puts("Stopped. Check original input mode.");
            return 2;
        }
    }
    return 0;
}

static void print_usage(FILE *out) {
    fputs("Usage:\n"
          "  TypePilot-Windows-Probe.exe --inspect\n"
          "      Read-only HKL/TSF/per-window/foreground IME check (no window or focus change).\n"
          "  TypePilot-Windows-Probe.exe --self-test [rounds]\n"
          "      Dedicated foreground window first-character typing check (2..500, default 50).\n"
          "      Aborts immediately if focus leaves the probe window or a modifier key is held.\n"
          "  TypePilot-Windows-Probe.exe [--interactive]\n"
          "      Hotkey probe: Ctrl+Alt+F8 runs 50 switches in current empty test window;\n"
          "      Ctrl+Alt+F9 checks departed window readability and exits.\n"
          "  TypePilot-Windows-Probe.exe --help\n"
          "      Print this help without creating windows, hotkeys, or input events.\n",
          out);
}

int main(int argc, char **argv) {
    if (argc == 2 && (strcmp(argv[1], "--help") == 0 || strcmp(argv[1], "-h") == 0)) {
        print_usage(stdout);
        return 0;
    }
    int mode = 0; // 1 = inspect, 2 = self-test, 3 = interactive
    int rounds = 50;
    if (argc == 1 || (argc == 2 && strcmp(argv[1], "--interactive") == 0)) {
        mode = 3;
    } else if (argc == 2 && strcmp(argv[1], "--inspect") == 0) {
        mode = 1;
    } else if ((argc == 2 || argc == 3) && strcmp(argv[1], "--self-test") == 0) {
        if (argc == 3) {
            char *end = NULL;
            long v = strtol(argv[2], &end, 10);
            if (!argv[2][0] || (end && *end != '\0') || v < 2 || v > 500) {
                fputs("Invalid rounds for --self-test (expected integer 2..500).\n", stderr);
                return 1;
            }
            rounds = (int)v;
        }
        mode = 2;
    } else {
        print_usage(stderr);
        return 1;
    }

    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    int rc = 0;
    if (mode == 1) {
        rc = run_inspect();
    } else if (mode == 2) {
        rc = run_self_test(rounds);
    } else {
        rc = run_interactive_hotkeys();
    }
    if (SUCCEEDED(hr))
        CoUninitialize();
    return rc;
}

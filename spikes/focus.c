// Exercise the library's built-in fake transport. No input source is selected.
#include "MacIMEKitC.h"
#include <assert.h>
#include <stdio.h>
extern void _MacIMEKitCTestConfigure(bool, OSStatus, SInt32, SInt32, const pid_t *, uint32_t);
extern uint32_t _MacIMEKitCTestActivationCount(void);
extern void _MacIMEKitCTestReset(void);

int main(void) {
    TISInputSourceRef current = TISCopyCurrentKeyboardInputSource();
    if (!current)
        return 2;
    MacIMESelectionOptions opts = MacIMEDefaultSelectionOptions();
    opts.attempts = 1;
    opts.expectedFocusPID = 41;
    pid_t wrong[] = {42, 42}, moved[] = {41, 42}, right[] = {41, 41};
    _MacIMEKitCTestConfigure(true, 0, 0, 0, wrong, 2);
    assert(MacIMESelectInputSourceWithOptions(current, &opts).status == kMacIMEErrorFocusChanged);
    assert(_MacIMEKitCTestActivationCount() == 0);
    _MacIMEKitCTestConfigure(true, 0, 0, 0, moved, 2);
    assert(MacIMESelectInputSourceWithOptions(current, &opts).status == kMacIMEErrorFocusChanged);
    assert(_MacIMEKitCTestActivationCount() == 1);
    _MacIMEKitCTestConfigure(true, 0, 0, 0, right, 2);
    assert(MacIMESelectInputSourceWithOptions(current, &opts).status == noErr);
    assert(_MacIMEKitCTestActivationCount() == 1);
    _MacIMEKitCTestReset();
    CFRelease(current);
    puts("focus PID guards: PASS");
}

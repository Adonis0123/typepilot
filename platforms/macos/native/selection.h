#import "MacIMEKitC.h"

static inline MacIMESelectionOptions selectionOptions(pid_t pid) {
    MacIMESelectionOptions options = MacIMEDefaultSelectionOptions();
    options.expectedFocusPID = pid;
    // A late reply can still mean a successful switch. Never send a second request.
    options.attempts = 1;
    options.sendTimeoutMilliseconds = 2;
    options.replyTimeoutMilliseconds = 35;
    return options;
}

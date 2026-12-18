#import <Cocoa/Cocoa.h>
#include <limits.h>
#include <stdio.h>
#include <unistd.h>

static NSString *const TPReleasesURL = @"https://github.com/Adonis0123/typepilot/releases";

typedef NS_ENUM(uint8_t, TPSettingsCommand) {
    TPSettingsRead = 1,
    TPSettingsStartupOff = 2,
    TPSettingsStartupOn = 3,
    TPSettingsAutoCheckOff = 4,
    TPSettingsAutoCheckOn = 5,
    TPSettingsAutoDownloadOff = 6,
    TPSettingsAutoDownloadOn = 7,
    TPSettingsCheckUpdates = 8,
};

typedef NS_ENUM(int32_t, TPPanelLocalCommand) {
    TPSettingsOpenLoginItems = 100,
    TPSettingsOpenAccessibility = 101,
    TPSettingsOpenReleases = 102,
};

static inline BOOL tpSettingsSocketPath(pid_t pid, char *out, size_t cap) {
    char dir[PATH_MAX];
    size_t len = confstr(_CS_DARWIN_USER_TEMP_DIR, dir, sizeof(dir));
    if (len == 0 || len >= sizeof(dir))
        return NO;
    int written = snprintf(out, cap, "%stp-settings-%d.sock", dir, (int)pid);
    return written > 0 && (size_t)written < cap;
}

static inline NSString *tpSettingsChangedNotification(NSString *coreBundleID) {
    return [NSString stringWithFormat:@"%@.settingsChanged", coreBundleID];
}

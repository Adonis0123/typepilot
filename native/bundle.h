#import <Cocoa/Cocoa.h>
#include <sys/mount.h>

static inline NSString *tpBundleID(NSString *role) {
    NSString *name = [@"app.typepilot." stringByAppendingString:role];
    for (NSString *suffix in @[ @".adhoc", @".preview" ])
        if ([NSBundle.mainBundle.bundleIdentifier hasSuffix:suffix])
            return [name stringByAppendingString:suffix];
    return name;
}

static inline BOOL tpNeedsInstallation(NSURL *url) {
    NSURL *resolved = url.URLByResolvingSymlinksInPath;
    struct statfs volume;
    return !resolved.isFileURL || [url.pathComponents containsObject:@"AppTranslocation"] ||
           [resolved.pathComponents containsObject:@"AppTranslocation"] ||
           statfs(resolved.fileSystemRepresentation, &volume) != 0 || (volume.f_flags & MNT_RDONLY);
}

static inline NSURL *tpPanelURL(NSURL *root) {
    return [root URLByAppendingPathComponent:@"Contents/Helpers/TypePilotPanel.app" isDirectory:YES];
}

static inline NSRunningApplication *tpRunningCopy(NSString *identifier, NSURL *url) {
    for (NSRunningApplication *app in
         [NSRunningApplication runningApplicationsWithBundleIdentifier:identifier]) {
        if (!app.terminated && [app.bundleURL.URLByResolvingSymlinksInPath.path
                                   isEqual:url.URLByResolvingSymlinksInPath.path])
            return app;
    }
    return nil;
}

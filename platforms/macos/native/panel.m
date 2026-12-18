#import "sources.h"
#import "watch.h"
#import "bundle.h"
#import "settings.h"
#import <ServiceManagement/ServiceManagement.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <errno.h>
#include <sys/socket.h>
#include <sys/un.h>

static NSURL *coreURL(void) {
    return NSBundle.mainBundle.bundleURL.URLByDeletingLastPathComponent.URLByDeletingLastPathComponent
        .URLByDeletingLastPathComponent;
}
static BOOL running(void) {
    return tpRunningCopy(tpBundleID(@"core"), coreURL()) != nil;
}

extern void tp_refresh_panel(void);
void tp_watch_panel(const char *dir) {
    static dispatch_block_t rules, state;
    if (rules || state)
        return;
    dispatch_block_t refresh = ^{
      tp_refresh_panel();
    };
    rules = watchDocument(@(dir), @"rules.json", refresh);
    state = watchDocument(@(dir), @"state.json", refresh);
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *name in @[
             NSWorkspaceDidLaunchApplicationNotification, NSWorkspaceDidTerminateApplicationNotification
         ]) {
        [nc addObserverForName:name
                        object:nil
                         queue:NSOperationQueue.mainQueue
                    usingBlock:^(NSNotification *note) {
                      NSRunningApplication *app = note.userInfo[NSWorkspaceApplicationKey];
                      if ([app.bundleIdentifier isEqual:tpBundleID(@"core")])
                          tp_refresh_panel();
                    }];
    }
    [NSNotificationCenter.defaultCenter addObserverForName:NSCalendarDayChangedNotification
                                                    object:nil
                                                     queue:NSOperationQueue.mainQueue
                                                usingBlock:^(NSNotification *note) {
                                                  (void)note;
                                                  tp_refresh_panel();
                                                }];
    [NSDistributedNotificationCenter.defaultCenter
        addObserverForName:tpSettingsChangedNotification(tpBundleID(@"core"))
                    object:nil
                     queue:NSOperationQueue.mainQueue
                usingBlock:^(NSNotification *note) {
                  (void)note;
                  tp_refresh_panel();
                }];
}

// A pinned Dock icon can launch the nested panel without starting the tray.
void tp_start_core(void (*finished)(void *), void *context) {
    NSBundle *panel = NSBundle.mainBundle;
    NSURL *root = coreURL();
    if (running() || ![panel.bundleIdentifier isEqual:tpBundleID(@"panel")] ||
        ![[NSBundle bundleWithURL:root].bundleIdentifier isEqual:tpBundleID(@"core")] ||
        ![panel.bundleURL.path isEqual:tpPanelURL(root).path]) {
        finished(context);
        return;
    }
    NSWorkspaceOpenConfiguration *config = NSWorkspaceOpenConfiguration.configuration;
    config.activates = NO;
    config.addsToRecentItems = NO;
    __block BOOL pending = YES;
    dispatch_block_t complete = ^{
      if (!pending)
          return;
      pending = NO;
      finished(context);
    };
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 3 * NSEC_PER_SEC), dispatch_get_main_queue(),
                   complete);
    [NSWorkspace.sharedWorkspace openApplicationAtURL:root
                                        configuration:config
                                    completionHandler:^(NSRunningApplication *app, NSError *error) {
                                      (void)app;
                                      (void)error;
                                      dispatch_async(dispatch_get_main_queue(), complete);
                                    }];
}

static NSString *pickApplication(void) {
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.allowedContentTypes = @[ UTTypeApplicationBundle ];
    panel.directoryURL = [NSURL fileURLWithPath:@"/Applications"];
    panel.prompt = @"选择应用";
    if ([panel runModal] != NSModalResponseOK)
        return nil;
    NSString *key = [NSBundle bundleWithURL:panel.URL].bundleIdentifier;
    return key.length && ![key hasPrefix:@"app.typepilot."] ? key : @"";
}

static NSString *icon(NSURL *url) {
    NSImage *image = [NSWorkspace.sharedWorkspace iconForFile:url.path];
    NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
                                                                       pixelsWide:64
                                                                       pixelsHigh:64
                                                                    bitsPerSample:8
                                                                  samplesPerPixel:4
                                                                         hasAlpha:YES
                                                                         isPlanar:NO
                                                                   colorSpaceName:NSDeviceRGBColorSpace
                                                                      bytesPerRow:0
                                                                     bitsPerPixel:0];
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
    [image drawInRect:NSMakeRect(0, 0, 64, 64)];
    [NSGraphicsContext restoreGraphicsState];
    NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    return png ? [@"data:image/png;base64,"
                     stringByAppendingString:[png base64EncodedStringWithOptions:0]]
               : nil;
}

static NSString *cachedIcon(NSURL *url) {
    static NSCache *cache;
    if (!cache) {
        cache = [NSCache new];
        cache.countLimit = 64;
    }
    if (!url)
        return nil;
    NSString *data = [cache objectForKey:url];
    if (!data) {
        data = icon(url);
        if (data)
            [cache setObject:data forKey:url];
    }
    return data;
}

static NSDictionary *applicationChoices(void) {
    NSMutableDictionary *choices = [NSMutableDictionary dictionary];
    NSMutableDictionary *icons = [NSMutableDictionary dictionary];
    for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
        NSString *key = app.bundleIdentifier;
        if (app.activationPolicy != NSApplicationActivationPolicyRegular || !key.length ||
            [key hasPrefix:@"app.typepilot."] || choices[key])
            continue;
        choices[key] = app.localizedName ?: key;
        if (icons.count < 48)
            icons[key] = cachedIcon(app.bundleURL);
    }
    return @{ @"apps" : choices, @"icons" : icons };
}

static NSDictionary *catalog(NSArray *ids) {
    NSMutableDictionary *icons = [NSMutableDictionary dictionary];
    NSMutableDictionary *names = [NSMutableDictionary dictionary],
                        *apps = [NSMutableDictionary dictionary];
    NSDictionary *available = sources();
    for (NSString *key in available)
        names[key] = sourceName(available[key]);
    for (NSString *key in [NSOrderedSet orderedSetWithArray:ids]) {
        NSURL *url = [NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:key];
        if (!url)
            continue;
        NSString *name = [NSFileManager.defaultManager displayNameAtPath:url.path];
        if ([name hasSuffix:@".app"])
            name = name.stringByDeletingPathExtension;
        apps[key] = name;
        if (icons.count < 48)
            icons[key] = cachedIcon(url);
    }
    NSCalendar *calendar = [NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian];
    NSDate *today = NSDate.date;
    NSMutableArray *week = [NSMutableArray arrayWithCapacity:7];
    NSArray *labels = @[ @"周日", @"周一", @"周二", @"周三", @"周四", @"周五", @"周六" ];
    for (NSInteger offset = -6; offset <= 0; offset++) {
        NSDate *date = [calendar dateByAddingUnit:NSCalendarUnitDay value:offset toDate:today options:0];
        NSDateComponents *d = [calendar components:NSCalendarUnitYear | NSCalendarUnitMonth |
                                                   NSCalendarUnitDay | NSCalendarUnitWeekday
                                         fromDate:date];
        NSString *key = [NSString stringWithFormat:@"%04ld-%02ld-%02ld", (long)d.year,
                                                   (long)d.month, (long)d.day];
        [week addObject:@[ key, offset ? labels[d.weekday - 1] : @"今天" ]];
    }
    return @{
        @"sources" : names,
        @"apps" : apps,
        @"icons" : icons,
        @"week" : week,
        @"running" : running() ? @YES : @NO
    };
}
char *tp_action(int command, const char *json) {
    @autoreleasepool {
        NSData *data = [@(json) dataUsingEncoding:NSUTF8StringEncoding];
        NSArray *args = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
        if (![args isKindOfClass:NSArray.class])
            return NULL;
        switch (command) {
        case 0:
        case 1: {
            NSDictionary *value = command == 0 ? catalog(args) : applicationChoices();
            NSData *out = [NSJSONSerialization dataWithJSONObject:value options:0 error:NULL];
            NSString *text = [[NSString alloc] initWithData:out encoding:NSUTF8StringEncoding];
            return text ? strdup(text.UTF8String) : NULL;
        }
        case 2: {
            NSString *key = pickApplication();
            return key ? strdup(key.UTF8String) : NULL;
        }
        case 3: {
            NSURL *url = [NSURL
                URLWithString:
                    @"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
            [NSWorkspace.sharedWorkspace openURL:url];
            return NULL;
        }
        }
        return NULL;
    }
}

static NSString *offlineSettingsJSON(NSURL *root) {
    NSBundle *coreBundle = [NSBundle bundleWithURL:root];
    NSDictionary *info = coreBundle.infoDictionary;
    NSDictionary *offline = @{
        @"coreRunning" : @NO,
        @"version" : info[@"CFBundleShortVersionString"] ?: @"",
        @"channel" : info[@"SUFeedURL"] ? @"community" : @"preview",
    };
    NSData *out = [NSJSONSerialization dataWithJSONObject:offline options:0 error:NULL];
    return out ? [[NSString alloc] initWithData:out encoding:NSUTF8StringEncoding] : nil;
}

static NSData *sendSettingsSocketCommand(pid_t corePID, uint8_t command, BOOL starting) {
    char rawPath[sizeof(((struct sockaddr_un *)0)->sun_path)];
    if (!tpSettingsSocketPath(corePID, rawPath, sizeof(rawPath)))
        return nil;
    struct sockaddr_un addr;
    memset(&addr, 0, sizeof(addr));
    addr.sun_family = AF_UNIX;
    strlcpy(addr.sun_path, rawPath, sizeof(addr.sun_path));

    int fd = -1;
    // Core may still be binding its settings socket right after launch.
    const useconds_t delays[2] = {40000, 80000};
    for (int attempt = 0; attempt < (starting ? 3 : 1); attempt++) {
        fd = socket(AF_UNIX, SOCK_STREAM, 0);
        if (fd < 0)
            return nil;
        int one = 1;
        (void)setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));
        struct timeval snd = {.tv_sec = 0, .tv_usec = 500000};
        struct timeval rcv = {.tv_sec = 2, .tv_usec = 0};
        (void)setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &snd, sizeof(snd));
        (void)setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &rcv, sizeof(rcv));
        if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) == 0)
            break;
        int err = errno;
        close(fd);
        fd = -1;
        if (attempt < 2 && starting && (err == ENOENT || err == ECONNREFUSED)) {
            usleep(delays[attempt]);
            continue;
        }
        return nil;
    }
    if (fd < 0)
        return nil;

    ssize_t sent = send(fd, &command, 1, 0);
    if (sent != 1) {
        close(fd);
        return nil;
    }
    NSMutableData *buf = [NSMutableData dataWithCapacity:512];
    uint8_t chunk[2048];
    const NSUInteger maxBytes = 64 * 1024;
    for (;;) {
        ssize_t n = recv(fd, chunk, sizeof(chunk), 0);
        if (n < 0) {
            if (errno == EINTR)
                continue;
            buf = nil;
            break;
        }
        if (n == 0)
            break;
        if (buf.length + (NSUInteger)n > maxBytes) {
            buf = nil;
            break;
        }
        [buf appendBytes:chunk length:(NSUInteger)n];
    }
    close(fd);
    return buf.length ? buf : nil;
}

/// Safe to call from a background worker thread. All IPC calls enforce timeouts.
char *tp_settings(int32_t command) {
    @autoreleasepool {
        uint8_t wireCommand = (uint8_t)TPSettingsRead;
        NSString *openFailure = nil;
        if (command == TPSettingsOpenLoginItems) {
            dispatch_async(dispatch_get_main_queue(), ^{
              [SMAppService openSystemSettingsLoginItems];
            });
        } else if (command == TPSettingsOpenAccessibility) {
            NSURL *url = [NSURL
                URLWithString:
                    @"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"];
            if (![NSWorkspace.sharedWorkspace openURL:url])
                openFailure = @"无法打开系统设置，请前往「系统设置 → 隐私与安全性 → 辅助功能」。";
        } else if (command == TPSettingsOpenReleases) {
            NSURL *url = [NSURL URLWithString:TPReleasesURL];
            if (![NSWorkspace.sharedWorkspace openURL:url])
                openFailure = @"无法打开 GitHub 发布页，请检查默认浏览器。";
        } else if (command >= TPSettingsRead && command <= TPSettingsCheckUpdates) {
            wireCommand = (uint8_t)command;
        } else {
            return NULL;
        }

        NSURL *root = coreURL();
        NSString *coreID = tpBundleID(@"core");
        NSRunningApplication *core = tpRunningCopy(coreID, root);
        if (!core) {
            NSString *json = offlineSettingsJSON(root);
            if (openFailure && json) {
                NSData *raw = [json dataUsingEncoding:NSUTF8StringEncoding];
                NSMutableDictionary *dict = [[NSJSONSerialization JSONObjectWithData:raw
                                                                             options:0
                                                                               error:NULL] mutableCopy];
                if (dict) {
                    dict[@"notice"] = openFailure;
                    NSData *updated = [NSJSONSerialization dataWithJSONObject:dict options:0 error:NULL];
                    if (updated)
                        json = [[NSString alloc] initWithData:updated encoding:NSUTF8StringEncoding];
                }
            }
            return json ? strdup(json.UTF8String) : NULL;
        }

        NSData *data =
            sendSettingsSocketCommand(core.processIdentifier, wireCommand, !core.finishedLaunching);
        if (!data)
            return NULL;
        if (openFailure) {
            NSMutableDictionary *dict = [[NSJSONSerialization JSONObjectWithData:data
                                                                         options:0
                                                                           error:NULL] mutableCopy];
            if (dict && !dict[@"notice"]) {
                dict[@"notice"] = openFailure;
                NSData *updated = [NSJSONSerialization dataWithJSONObject:dict options:0 error:NULL];
                if (updated)
                    data = updated;
            }
        }
        NSString *text = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
        return text ? strdup(text.UTF8String) : NULL;
    }
}
void tp_free(char *p) { free(p); }

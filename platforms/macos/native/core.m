#import "sources.h"
#import "region.h"
#import "fallback.h"
#import "selection.h"
#import "watch.h"
#import "bundle.h"
#import "settings.h"
#import <ServiceManagement/ServiceManagement.h>
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <stdatomic.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#ifdef TP_SPARKLE
#import "updater.h"
#endif

typedef struct Resident Pilot;
extern uint32_t tp_flags(Pilot *);
extern bool tp_reload(Pilot *);
extern bool tp_recover_state(Pilot *);
extern const char *tp_setting(Pilot *, const char *);
extern bool tp_edit(Pilot *, const char *, const char *);
extern void tp_cancel(Pilot *);
extern const char *tp_enter(Pilot *, const char *, uint32_t, const char *, uint64_t *);
extern void tp_observed(Pilot *, const char *);
extern void tp_unavailable(Pilot *, uint64_t);
extern void tp_complete(Pilot *, uint64_t, bool, const char *, const char *);
extern bool tp_dirty(Pilot *);
extern void *tp_snapshot(Pilot *);
extern bool tp_write(void *);
extern void tp_written(Pilot *, bool);
enum { Paused = 1, Regions = 2, InvalidRules = 4, InvalidState = 8 };

static NSString *currentSource(void) {
    TISInputSourceRef s = TISCopyCurrentKeyboardInputSource();
    if (!s)
        return nil;
    NSString *key = prop(s, kTISPropertyInputSourceID);
    CFRelease(s);
    return key;
}
static NSString *day(void) {
    NSDateComponents *d = [[NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian]
        components:NSCalendarUnitYear | NSCalendarUnitMonth | NSCalendarUnitDay
          fromDate:NSDate.date];
    return [NSString stringWithFormat:@"%04ld-%02ld-%02ld", (long)d.year, (long)d.month, (long)d.day];
}
static NSRunningApplication *front(void) { return NSWorkspace.sharedWorkspace.frontmostApplication; }
static void after(int ms, dispatch_block_t block) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, ms * NSEC_PER_MSEC), dispatch_get_main_queue(),
                   block);
}
@interface Controller : NSObject <NSApplicationDelegate, NSMenuDelegate> {
    TPRegionCache _controls;
}
@property Pilot *pilot;
@property BOOL first;
@property NSString *directory;
@property NSStatusItem *status;
@property NSDictionary *catalog;
@property(copy) dispatch_block_t stopWatching;
@property(copy) dispatch_block_t stopRecovery;
@property dispatch_queue_t disk;
@property BOOL waiting;
@property NSUInteger ticket;
@property NSString *awaitingSource;
@property pid_t awaitingPID;
@property uint64_t awaitingEpoch;
@property pid_t chrome;
@property NSUInteger chromeRevision;
@property BOOL connectingChrome;
@property AXObserverRef observer;
@property TPFallback *helper;
@property pid_t fallbackPID;
@property BOOL requestedAccess;
@property BOOL sleeping;
@property NSString *warning;
@property BOOL opening;
@property(atomic) BOOL quitting;
@property BOOL needsInstallation;
@property NSString *panelID;
@property NSURL *panelBundleURL;
@property NSString *panelExecutablePath;
@property dispatch_queue_t settingsQueue;
@property dispatch_source_t settingsSource;
@property NSString *settingsSocketPath;
#ifdef TP_SPARKLE
@property TPUpdater *updates;
#endif
- (void)focusWithElement:(id)element;
- (void)sourceChanged;
- (void)schedule;
- (NSData *)handleSettingsCommand:(uint8_t)command;
@end

@interface TPSettingsClaim : NSObject {
@public
    _Atomic int state; // 0 = pending, 1 = claimed by main queue, 2 = timed out
}
@end
@implementation TPSettingsClaim
@end

static NSString *startupStatus(BOOL needsInstallation) {
    if (needsInstallation)
        return @"needs_installation";
    switch (SMAppService.mainAppService.status) {
    case SMAppServiceStatusEnabled:
        return @"on";
    // macOS reports SMAppServiceStatusNotFound for a main app bundle that has never
    // been registered yet; registerAndReturnError: transitions it to Enabled.
    case SMAppServiceStatusNotRegistered:
    case SMAppServiceStatusNotFound:
        return @"off";
    case SMAppServiceStatusRequiresApproval:
        return @"requires_approval";
    }
    return @"unavailable";
}

static NSString *setStartupEnabled(BOOL enabled, BOOL needsInstallation, Controller *controller) {
    if (needsInstallation)
        return @"移到「应用程序」后再开启开机自启。";
    SMAppService *service = SMAppService.mainAppService;
    if (controller.quitting)
        return nil;
    NSError *error = nil;
    BOOL ok = enabled ? [service registerAndReturnError:&error]
                      : [service unregisterAndReturnError:&error];
    if (ok)
        return nil;
    if (enabled && error.code == kSMErrorAlreadyRegistered)
        return nil;
    if (!enabled && error.code == kSMErrorJobNotFound)
        return nil;
    if (service.status == SMAppServiceStatusRequiresApproval)
        return nil;
    if (error.code == kSMErrorLaunchDeniedByUser)
        return @"系统已阻止开机自启，请在「系统设置 → 登录项」中允许 TypePilot。";
    if (error.code == kSMErrorInvalidSignature)
        return @"当前构建签名不支持自动注册登录项，请使用签名版或在系统设置中手动添加。";
    return enabled ? @"无法开启开机自启，请检查系统登录项设置后重试。"
                   : @"无法关闭开机自启，请检查系统登录项设置后重试。";
}

static BOOL verifyCompanionPeer(int fd, NSString *panelID, NSURL *panelBundleURL,
                                NSString *expectedExePath) {
    if (!panelID.length || !panelBundleURL || !expectedExePath.length)
        return NO;
    uid_t euid = (uid_t)-1;
    gid_t egid = (gid_t)-1;
    if (getpeereid(fd, &euid, &egid) != 0 || euid != geteuid())
        return NO;
    pid_t peerPID = 0;
    socklen_t pidLen = sizeof(peerPID);
    if (getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &peerPID, &pidLen) != 0 || peerPID <= 0)
        return NO;
    char rawPath[PROC_PIDPATHINFO_MAXSIZE];
    if (proc_pidpath(peerPID, rawPath, sizeof(rawPath)) <= 0)
        return NO;
    NSString *actualPath = [NSURL fileURLWithPath:@(rawPath)].URLByResolvingSymlinksInPath.path;
    if (![actualPath isEqual:expectedExePath])
        return NO;
    NSRunningApplication *peer =
        [NSRunningApplication runningApplicationWithProcessIdentifier:peerPID];
    if (!peer || peer.terminated || ![peer.bundleIdentifier isEqual:panelID])
        return NO;
    NSString *peerBundlePath = peer.bundleURL.URLByResolvingSymlinksInPath.path;
    NSString *expectedBundlePath = panelBundleURL.URLByResolvingSymlinksInPath.path;
    return [peerBundlePath isEqual:expectedBundlePath];
}

static void writeAll(int fd, const uint8_t *bytes, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        ssize_t n = send(fd, bytes + sent, len - sent, 0);
        if (n < 0) {
            if (errno == EINTR)
                continue;
            break;
        }
        if (n == 0)
            break;
        sent += (size_t)n;
    }
}

static void postSettingsChanged(NSString *coreBundleID) {
    if (!coreBundleID.length)
        return;
    [NSDistributedNotificationCenter.defaultCenter
        postNotificationName:tpSettingsChangedNotification(coreBundleID)
                      object:nil
                    userInfo:nil
          deliverImmediately:YES];
}

static void inputChanged(CFNotificationCenterRef center, void *ctx, CFStringRef name, const void *object,
                         CFDictionaryRef info) {
    (void)center;
    (void)object;
    (void)info;
    BOOL catalog = CFEqual(name, kTISNotifyEnabledKeyboardInputSourcesChanged);
    dispatch_async(dispatch_get_main_queue(), ^{
      Controller *c = (__bridge Controller *)ctx;
      if (catalog)
          c.catalog = sources();
      [c sourceChanged];
    });
}
static void focusChanged(AXObserverRef observer, AXUIElementRef node, CFStringRef note, void *ctx) {
    (void)note;
    Controller *c = (__bridge Controller *)ctx;
    if (observer != c.observer || front().processIdentifier != c.chrome)
        return;
    NSUInteger ticket = ++c.ticket;
    NSString *before = currentSource();
    id element = (__bridge id)node;
    afterChromeFocus(^{
      if (ticket == c.ticket && observer == c.observer && front().processIdentifier == c.chrome &&
          [before isEqual:currentSource()])
          [c focusWithElement:element];
    });
}
@implementation Controller
- (void)save {
    if (!_waiting)
        return;
    _waiting = NO;
    void *copy = tp_snapshot(_pilot);
    dispatch_async(_disk, ^{
      bool ok = tp_write(copy);
      dispatch_async(dispatch_get_main_queue(), ^{
        tp_written(self.pilot, ok);
      });
    });
}
- (void)dirty {
    if (!tp_dirty(_pilot) || _waiting)
        return;
    _waiting = YES;
    after(500, ^{
      [self save];
    });
}
- (BOOL)blocked {
    return self.quitting || _sleeping || IsSecureEventInputEnabled() || (tp_flags(_pilot) & Paused);
}
- (void)sourceChanged {
    if ([self blocked]) {
        _awaitingSource = nil;
        tp_cancel(_pilot);
        return;
    }
    [self confirmSource:NO];
    tp_observed(_pilot, currentSource().UTF8String);
    [self dirty];
}
- (void)stopChrome {
    ++_chromeRevision;
    _controls = (TPRegionCache){0};
    if (_observer) {
        CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(_observer),
                              kCFRunLoopDefaultMode);
        CFRelease(_observer);
        _observer = NULL;
    }
    _chrome = 0;
}
- (void)connectChrome:(pid_t)pid {
    _connectingChrome = YES;
    NSUInteger revision = _chromeRevision;
    NSString *before = currentSource();
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
      AXObserverRef observer = createFocusObserver(pid, focusChanged, (__bridge void *)self);
      dispatch_async(dispatch_get_main_queue(), ^{
        self.connectingChrome = NO;
        if (revision != self.chromeRevision) {
            if (observer)
                CFRelease(observer);
            // Only one registration can be in flight. Reconcile a newer Chrome activation.
            if (self.chrome && ![self blocked])
                [self schedule];
            return;
        }
        if (!observer || [self blocked] || front().processIdentifier != pid || !AXIsProcessTrusted()) {
            if (observer)
                CFRelease(observer);
            [self stopChrome];
            return;
        }
        self.observer = observer;
        CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(observer),
                           kCFRunLoopDefaultMode);
        if ([before isEqual:currentSource()])
            [self schedule];
      });
    });
}
- (TPRegion)area:(NSRunningApplication *)app element:(id)element {
    if (!(tp_flags(_pilot) & Regions) || ![app.bundleIdentifier isEqual:@"com.google.Chrome"] ||
        !AXIsProcessTrusted()) {
        [self stopChrome];
        return 0;
    }
    pid_t pid = app.processIdentifier;
    if (_chrome != pid) {
        [self stopChrome];
        _chrome = pid;
    }
    if (!_observer) {
        if (!_connectingChrome)
            [self connectChrome:pid];
        return TPUnknown;
    }
    AXUIElementRef root = AXUIElementCreateApplication(pid);
    NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + 0.002;
    if (!root)
        return TPUnknown;
    TPRegion result = focusedRegion(root, element, &_controls, deadline);
    CFRelease(root);
    return result;
}
- (void)finish:(uint64_t)epoch pid:(pid_t)pid ok:(BOOL)ok {
    if ([self blocked] || front().processIdentifier != pid) {
        tp_cancel(_pilot);
        return;
    }
    tp_complete(_pilot, epoch, ok, currentSource().UTF8String, day().UTF8String);
    [self dirty];
}
- (void)confirmSource:(BOOL)final {
    if (!_awaitingSource)
        return;
    if (!final && front().processIdentifier == _awaitingPID && ![_awaitingSource isEqual:currentSource()])
        return;
    _awaitingSource = nil;
    [self finish:_awaitingEpoch pid:_awaitingPID ok:YES];
}
- (void)fallback:(id)item app:(NSRunningApplication *)app epoch:(uint64_t)epoch {
    if (_helper || [self blocked] || front().processIdentifier != app.processIdentifier) {
        tp_cancel(_pilot);
        return;
    }
    NSString *bundle = app.bundleIdentifier;
    if (_fallbackPID == app.processIdentifier ||
        app.activationPolicy != NSApplicationActivationPolicyRegular ||
        [bundle isEqual:@"com.apple.Spotlight"] || [bundle isEqual:@"com.raycast.macos"] ||
        [bundle hasPrefix:@"com.runningwithcrayons.Alfred"]) {
        [self finish:epoch pid:app.processIdentifier ok:NO];
        return;
    }
    _fallbackPID = app.processIdentifier;
    _helper = [TPFallback new];
    [_helper startForPID:app.processIdentifier
                  source:(__bridge TISInputSourceRef)item
              completion:^(BOOL ok) {
                self.helper = nil;
                [self finish:epoch pid:app.processIdentifier ok:ok];
                if (front().processIdentifier != app.processIdentifier)
                    [self schedule];
              }];
}
- (void)focusWithElement:(id)element {
    [self confirmSource:YES];
    NSRunningApplication *app = front();
    pid_t pid = app.processIdentifier;
    if (_helper || pid == getpid() || !pid)
        return;
    if (_fallbackPID != pid)
        _fallbackPID = 0;
    if ([self blocked]) {
        [self stopChrome];
        tp_cancel(_pilot);
        return;
    }
    uint32_t area = [self area:app element:element];
    NSString *bundle = app.bundleIdentifier;
    if ([bundle isEqual:_panelID])
        bundle = @"";
    uint64_t epoch = 0;
    NSString *before = currentSource();
    const char *raw = tp_enter(_pilot, bundle.UTF8String, area, before.UTF8String, &epoch);
    NSString *key = raw ? @(raw) : nil;
    [self dirty];
    if (!key)
        return;
    id item = _catalog[key];
    if (!item) {
        tp_unavailable(_pilot, epoch);
        return;
    }
    if ([self blocked] || front().processIdentifier != pid || ![before isEqual:currentSource()]) {
        tp_cancel(_pilot);
        return;
    }
    TISInputSourceRef src = (__bridge TISInputSourceRef)item;
    // A background layout change can be undone when the incoming text view activates.
    MacIMESelectionOptions options = selectionOptions(pid);
    NSUInteger ticket = _ticket;
    MacIMESelectionResult r = MacIMESelectInputSourceWithOptions(src, &options);
    BOOL accepted = r.focusPIDBefore == pid && r.focusPIDAfter == pid &&
                    (r.status == noErr || r.status == kMacIMEErrorReportedSourceMismatch);
    if (ticket != _ticket) {
        if (front().processIdentifier == pid && ![self blocked])
            tp_complete(_pilot, epoch, accepted, currentSource().UTF8String, day().UTF8String);
        else
            tp_unavailable(_pilot, epoch);
        [self dirty];
        return;
    }
    if ([self blocked] || front().processIdentifier != pid || r.status == kMacIMEErrorFocusChanged) {
        tp_cancel(_pilot);
        return;
    }
    if (accepted) {
        // TSM may acknowledge before TIS updates this process. Only defer accounting, never resend.
        if (r.status == kMacIMEErrorReportedSourceMismatch && [before isEqual:currentSource()]) {
            _awaitingSource = key;
            _awaitingPID = pid;
            _awaitingEpoch = epoch;
            after(45, ^{
              if (self.awaitingEpoch == epoch)
                  [self confirmSource:YES];
            });
        } else {
            [self finish:epoch pid:pid ok:YES];
        }
        return;
    }
    if (![before isEqual:currentSource()]) {
        [self finish:epoch pid:pid ok:NO];
        return;
    }
    if (r.status == kMacIMEErrorPrivateAPIUnavailable || r.status == kMacIMEErrorNoTSMPort ||
        (r.status == kMacIMEErrorTransport && r.transportStatus == kCFMessagePortSendTimeout)) {
        if ([prop(src, kTISPropertyInputSourceType) isEqual:(__bridge NSString *)kTISTypeKeyboardLayout])
            [self finish:epoch pid:pid ok:TISSelectInputSource(src) == noErr];
        else
            [self fallback:item app:app epoch:epoch];
        return;
    }
    [self finish:epoch pid:pid ok:NO];
}
- (void)schedule {
    NSUInteger token = ++_ticket;
    dispatch_async(dispatch_get_main_queue(), ^{
      if (token == self.ticket)
          [self focusWithElement:nil];
    });
}
- (void)updateTray {
    BOOL paused = tp_flags(_pilot) & Paused;
    _status.button.image =
        [NSImage imageWithSystemSymbolName:paused ? @"pause.circle" : @"keyboard"
                  accessibilityDescription:paused ? @"TypePilot 已暂停" : @"TypePilot"];
    _status.button.toolTip = paused ? @"TypePilot 已暂停" : @"TypePilot · 输入源规则";
}
- (void)changed {
    ++_ticket;
    if (_helper) {
        tp_cancel(_pilot);
        [_helper cancel];
        _helper = nil;
    }
    [self updateTray];
    [self stopChrome];
    if ((tp_flags(_pilot) & Regions) && !_needsInstallation && !self.quitting && !_requestedAccess &&
        !AXIsProcessTrusted()) {
        _requestedAccess = YES;
        AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)
                                          @{(__bridge NSString *)kAXTrustedCheckOptionPrompt : @YES});
    }
    [self schedule];
}
- (void)recoverState {
    if (_stopRecovery && tp_recover_state(_pilot)) {
        _awaitingSource = nil;
        _stopRecovery();
        _stopRecovery = nil;
        [self schedule];
    }
}
- (void)edit:(NSMenuItem *)item {
    NSArray *pair = item.representedObject;
    if (!tp_edit(_pilot, [pair[0] UTF8String], [pair[1] UTF8String])) {
        _warning = @"无法保存，请检查规则文件后重试";
    } else {
        _warning = nil;
        [self changed];
    }
}
- (void)openPanel:(id)sender {
    if (_opening || self.quitting)
        return;
    [self save];
    NSURL *url = tpPanelURL(NSBundle.mainBundle.bundleURL);
    NSRunningApplication *running = tpRunningCopy(_panelID, url);
    if (running) {
        [running activateWithOptions:NSApplicationActivateIgnoringOtherApps];
        return;
    }
    if (![[NSBundle bundleWithURL:url].bundleIdentifier isEqual:_panelID]) {
        _warning = @"找不到面板，请重新构建应用";
        return;
    }
    _opening = YES;
    dispatch_async(_disk, ^{
      dispatch_async(dispatch_get_main_queue(), ^{
        if (self.quitting)
            return;
        [NSWorkspace.sharedWorkspace openApplicationAtURL:url
                                            configuration:[NSWorkspaceOpenConfiguration configuration]
                                        completionHandler:^(NSRunningApplication *app, NSError *error) {
                                          dispatch_async(dispatch_get_main_queue(), ^{
                                            self.opening = NO;
                                            if (self.quitting && [app.bundleIdentifier isEqual:self.panelID] &&
                                                [app.bundleURL.URLByResolvingSymlinksInPath.path
                                                    isEqual:url.URLByResolvingSymlinksInPath.path])
                                                [app terminate];
                                            self.warning = error ? @"面板打开失败，请重试" : nil;
                                          });
                                        }];
        after(3000, ^{
          self.opening = NO;
        });
      });
    });
}
- (NSMenuItem *)add:(NSMenu *)menu title:(NSString *)title action:(SEL)action pair:(NSArray *)pair {
    NSMenuItem *item = [menu addItemWithTitle:title action:action keyEquivalent:@""];
    item.target = self;
    item.representedObject = pair;
    return item;
}
- (void)menuNeedsUpdate:(NSMenu *)menu {
    [menu removeAllItems];
    uint32_t flags = tp_flags(_pilot);
    NSString *issue = flags & InvalidRules   ? @"规则文件无效，已暂停"
                      : flags & InvalidState ? @"统计无法保存"
                                             : _warning;
    if (issue)
        [self add:menu title:issue action:NULL pair:nil];
    if (flags & Regions)
        [self add:menu
             title:AXIsProcessTrusted() ? @"Chrome 分区 · 已授权" : @"Chrome 分区未授权，按应用切换"
            action:NULL
              pair:nil];
    [self add:menu
         title:_opening ? @"正在打开…" : @"打开 TypePilot…"
        action:@selector(openPanel:)
          pair:nil]
        .keyEquivalent = @",";
    [self add:menu
         title:flags & Paused ? @"继续自动切换" : @"暂停自动切换"
        action:@selector(edit:)
          pair:@[ @"", @"" ]];
    NSRunningApplication *app = front();
    NSString *bundle = app.bundleIdentifier;
    if (bundle.length && ![bundle isEqual:_panelID] && app.processIdentifier != getpid()) {
        [menu addItem:NSMenuItem.separatorItem];
        NSString *current = @(tp_setting(_pilot, bundle.UTF8String));
        [self add:menu title:app.localizedName ?: bundle action:NULL pair:nil];
        NSMutableArray *options = [NSMutableArray arrayWithObject:@""];
        [options addObjectsFromArray:[_catalog.allKeys sortedArrayUsingSelector:@selector(compare:)]];
        [options addObject:@"-"];
        for (NSString *key in options) {
            NSString *name = key.length
                                 ? ([key isEqual:@"-"] ? @"忽略此应用" : sourceName(_catalog[key]))
                                 : @"跟随全局";
            NSMenuItem *item = [self add:menu title:name action:@selector(edit:) pair:@[ bundle, key ]];
            item.state = [key isEqual:current] ? NSControlStateValueOn : NSControlStateValueOff;
        }
    }
    [menu addItem:NSMenuItem.separatorItem];
#ifdef TP_SPARKLE
    if (_updates) {
        [_updates addItemsToMenu:menu];
        [menu addItem:NSMenuItem.separatorItem];
    }
#endif
    [menu addItemWithTitle:@"退出 TypePilot" action:@selector(terminate:) keyEquivalent:@"q"].target =
        NSApp;
}
// Runs on _settingsQueue so SMAppService IPC can never block the input-switching main queue.
- (NSData *)handleSettingsCommand:(uint8_t)command {
    if (self.quitting)
        return nil;
    __block NSString *notice = nil;
    switch (command) {
    case TPSettingsRead:
        break;
    case TPSettingsStartupOff:
        notice = setStartupEnabled(NO, _needsInstallation, self);
        if (self.quitting)
            return nil;
        break;
    case TPSettingsStartupOn:
        notice = setStartupEnabled(YES, _needsInstallation, self);
        if (self.quitting)
            return nil;
        break;
    case TPSettingsAutoCheckOff:
    case TPSettingsAutoCheckOn:
    case TPSettingsAutoDownloadOff:
    case TPSettingsAutoDownloadOn:
    case TPSettingsCheckUpdates:
        break;
    default:
        return nil;
    }

    NSString *version = NSBundle.mainBundle.infoDictionary[@"CFBundleShortVersionString"] ?: @"";
    __block BOOL community = NO;
    __block NSDictionary *updates = @{
        @"state" : @"preview",
        @"autoCheck" : @NO,
        @"autoDownload" : @NO,
        @"allowsAutoDownload" : @NO,
        @"canCheck" : @NO,
        @"checkFailed" : @NO,
    };
#ifdef TP_SPARKLE
    if (self.quitting)
        return nil;
    TPSettingsClaim *claim = [TPSettingsClaim new];
    atomic_init(&claim->state, 0);
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    dispatch_async(dispatch_get_main_queue(), ^{
      int expected = 0;
      if (!atomic_compare_exchange_strong(&claim->state, &expected, 1))
          return;
      if (!self.quitting && self.updates) {
          community = YES;
          switch (command) {
          case TPSettingsAutoCheckOff:
          case TPSettingsAutoCheckOn:
              if (![self.updates setAutoCheck:command == TPSettingsAutoCheckOn])
                  notice = @"当前版本无法修改自动更新设置。";
              break;
          case TPSettingsAutoDownloadOff:
          case TPSettingsAutoDownloadOn:
              if (![self.updates setAutoDownload:command == TPSettingsAutoDownloadOn])
                  notice = @"需先开启「每天检查更新」。";
              break;
          case TPSettingsCheckUpdates:
              if (![self.updates triggerCheckForUpdates])
                  notice = @"当前无法检查更新，请稍后重试。";
              break;
          default:
              break;
          }
          updates = [self.updates statusDictionary];
      } else if (command != TPSettingsRead && command != TPSettingsStartupOff &&
                 command != TPSettingsStartupOn) {
          notice = @"本地预览版不包含自动更新。";
      }
      dispatch_semaphore_signal(done);
    });
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC)) != 0) {
        int expected = 0;
        // Mark timed out so a late main-queue block cannot mutate preferences or pop UI.
        if (atomic_compare_exchange_strong(&claim->state, &expected, 2))
            return nil;
        // Main queue already claimed execution; wait briefly for its completion before returning.
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 200 * NSEC_PER_MSEC)) !=
            0)
            return nil;
    }
    if (self.quitting)
        return nil;
#else
    if (command == TPSettingsAutoCheckOff || command == TPSettingsAutoCheckOn ||
        command == TPSettingsAutoDownloadOff || command == TPSettingsAutoDownloadOn ||
        command == TPSettingsCheckUpdates) {
        notice = @"本地预览版不包含自动更新。";
    }
#endif
    NSMutableDictionary *snapshot = [@{
        @"coreRunning" : @YES,
        @"version" : version,
        @"channel" : community ? @"community" : @"preview",
        @"startup" : startupStatus(_needsInstallation),
        @"accessibility" : AXIsProcessTrusted() ? @YES : @NO,
        @"updates" : updates,
    } mutableCopy];
    if (notice)
        snapshot[@"notice"] = notice;
    return [NSJSONSerialization dataWithJSONObject:snapshot options:0 error:NULL];
}

- (void)startSettingsServer {
    char rawPath[sizeof(((struct sockaddr_un *)0)->sun_path)];
    if (!tpSettingsSocketPath(getpid(), rawPath, sizeof(rawPath)))
        return;
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0)
        return;
    int flags = fcntl(fd, F_GETFL, 0);
    if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK) != 0 ||
        fcntl(fd, F_SETFD, FD_CLOEXEC) != 0) {
        close(fd);
        return;
    }
    struct stat st;
    if (lstat(rawPath, &st) == 0 && !S_ISDIR(st.st_mode))
        unlink(rawPath);
    struct sockaddr_un addr;
    memset(&addr, 0, sizeof(addr));
    addr.sun_family = AF_UNIX;
    strlcpy(addr.sun_path, rawPath, sizeof(addr.sun_path));
    if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0 || chmod(rawPath, 0600) != 0 ||
        listen(fd, 8) != 0) {
        unlink(rawPath);
        close(fd);
        return;
    }
    _settingsSocketPath = @(rawPath);
    _settingsQueue = dispatch_queue_create("app.typepilot.settings", DISPATCH_QUEUE_SERIAL);
    dispatch_source_t source =
        dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, (uintptr_t)fd, 0, _settingsQueue);
    if (!source) {
        unlink(rawPath);
        close(fd);
        _settingsSocketPath = nil;
        return;
    }
    __weak Controller *weakSelf = self;
    NSString *socketPath = _settingsSocketPath;
    dispatch_source_set_event_handler(source, ^{
      Controller *strongSelf = weakSelf;
      if (!strongSelf || strongSelf.quitting)
          return;
      for (;;) {
          if (strongSelf.quitting)
              break;
          int client = accept(fd, NULL, NULL);
          if (client < 0) {
              if (errno == EINTR)
                  continue;
              break;
          }
          // macOS accept() inherits O_NONBLOCK from the listening socket; restore blocking
          // mode so SO_RCVTIMEO / SO_SNDTIMEO govern the connection cleanly.
          int clientFlags = fcntl(client, F_GETFL, 0);
          int one = 1;
          struct timeval rcv = {.tv_sec = 0, .tv_usec = 200000};
          struct timeval snd = {.tv_sec = 0, .tv_usec = 500000};
          if (strongSelf.quitting || clientFlags < 0 ||
              fcntl(client, F_SETFL, clientFlags & ~O_NONBLOCK) != 0 ||
              fcntl(client, F_SETFD, FD_CLOEXEC) != 0 ||
              setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one)) != 0 ||
              setsockopt(client, SOL_SOCKET, SO_RCVTIMEO, &rcv, sizeof(rcv)) != 0 ||
              setsockopt(client, SOL_SOCKET, SO_SNDTIMEO, &snd, sizeof(snd)) != 0) {
              close(client);
              continue;
          }
          @autoreleasepool {
              if (!strongSelf.quitting &&
                  verifyCompanionPeer(client, strongSelf.panelID, strongSelf.panelBundleURL,
                                      strongSelf.panelExecutablePath)) {
                  uint8_t cmd = 0;
                  ssize_t n = recv(client, &cmd, 1, 0);
                  if (n == 1 && !strongSelf.quitting) {
                      NSData *reply = [strongSelf handleSettingsCommand:cmd];
                      if (reply.length)
                          writeAll(client, reply.bytes, reply.length);
                  }
              }
          }
          close(client);
      }
    });
    dispatch_source_set_cancel_handler(source, ^{
      close(fd);
      unlink(socketPath.fileSystemRepresentation);
    });
    _settingsSource = source;
    dispatch_resume(source);
    postSettingsChanged(NSBundle.mainBundle.bundleIdentifier);
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    _panelID = tpBundleID(@"panel");
    _panelBundleURL = tpPanelURL(NSBundle.mainBundle.bundleURL);
    _panelExecutablePath =
        [_panelBundleURL URLByAppendingPathComponent:@"Contents/MacOS/typepilot-panel"]
            .URLByResolvingSymlinksInPath.path;
    _needsInstallation = tpNeedsInstallation(NSBundle.mainBundle.bundleURL);
    _disk = dispatch_queue_create("app.typepilot.storage", DISPATCH_QUEUE_SERIAL);
    _catalog = sources();
    _status = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
    _status.menu = [NSMenu new];
    _status.menu.delegate = self;
    [self updateTray];
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    [nc addObserverForName:NSWorkspaceDidActivateApplicationNotification
                    object:nil
                     queue:NSOperationQueue.mainQueue
                usingBlock:^(NSNotification *note) {
                  (void)note;
                  [self schedule];
                }];
    for (NSString *name in
         @[ NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceWillSleepNotification ]) {
        [nc addObserverForName:name
                        object:nil
                         queue:NSOperationQueue.mainQueue
                    usingBlock:^(NSNotification *note) {
                      (void)note;
                      self.sleeping = YES;
                      self.awaitingSource = nil;
                      [self.helper cancel];
                      self.helper = nil;
                      tp_cancel(self.pilot);
                      [self save];
                      [self stopChrome];
                    }];
    }
    for (NSString *name in
         @[ NSWorkspaceSessionDidBecomeActiveNotification, NSWorkspaceDidWakeNotification ]) {
        [nc addObserverForName:name
                        object:nil
                         queue:NSOperationQueue.mainQueue
                    usingBlock:^(NSNotification *note) {
                      (void)note;
                      self.sleeping = NO;
                      [self schedule];
                    }];
    }
    for (NSString *name in @[
             (__bridge NSString *)kTISNotifySelectedKeyboardInputSourceChanged,
             (__bridge NSString *)kTISNotifyEnabledKeyboardInputSourcesChanged
         ]) {
        CFNotificationCenterAddObserver(CFNotificationCenterGetDistributedCenter(),
                                        (__bridge void *)self, inputChanged, (__bridge CFStringRef)name,
                                        NULL, CFNotificationSuspensionBehaviorDeliverImmediately);
    }
    _stopWatching = watchDocument(_directory, @"rules.json", ^{
      if (tp_reload(self.pilot))
          [self changed];
    });
    if (!_stopWatching) {
        _warning = @"无法监听设置，请重启";
    }
    if (tp_flags(_pilot) & InvalidState) {
        _stopRecovery = watchDocument(_directory, @"state.json", ^{
          [self recoverState];
        });
        [self recoverState];
    }
    tp_reload(_pilot);
    [self updateTray];
#ifdef TP_SPARKLE
    _updates = [TPUpdater new];
    NSString *coreID = NSBundle.mainBundle.bundleIdentifier;
    _updates.onStateChanged = ^{
      postSettingsChanged(coreID);
    };
#endif
    [self startSettingsServer];
    if (_first)
        [self openPanel:nil];
    else
        [self schedule];
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)sender hasVisibleWindows:(BOOL)visible {
    [self openPanel:nil];
    return NO;
}
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    if (self.quitting)
        return NSTerminateLater;
    self.quitting = YES;
    if (_settingsSource) {
        dispatch_source_cancel(_settingsSource);
        _settingsSource = nil;
    }
    NSRunningApplication *panel = tpRunningCopy(_panelID, tpPanelURL(NSBundle.mainBundle.bundleURL));
    if (!panel && !_opening)
        return NSTerminateNow;

    // Sparkle also replaces the nested app on silent install. Let it finish any pending save.
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    __block id observer;
    dispatch_block_t done = ^{
      if (!observer)
          return;
      [nc removeObserver:observer];
      observer = nil;
      [sender replyToApplicationShouldTerminate:YES];
    };
    observer = [nc addObserverForName:NSWorkspaceDidTerminateApplicationNotification
                               object:nil
                                queue:NSOperationQueue.mainQueue
                           usingBlock:^(NSNotification *note) {
                             NSRunningApplication *other = note.userInfo[NSWorkspaceApplicationKey];
                             if ([other isEqual:panel])
                                 done();
                           }];
    [panel terminate];
    after(1500, done);
    return NSTerminateLater;
}
- (void)applicationWillTerminate:(NSNotification *)note {
    self.quitting = YES;
    if (_settingsSource) {
        dispatch_source_cancel(_settingsSource);
        _settingsSource = nil;
    }
    if (_settingsSocketPath) {
        unlink(_settingsSocketPath.fileSystemRepresentation);
        _settingsSocketPath = nil;
    }
    [_helper cancel];
    [self stopChrome];
    [self save];
    if (_stopWatching)
        _stopWatching();
    if (_stopRecovery)
        _stopRecovery();
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    dispatch_async(_disk, ^{
      dispatch_semaphore_signal(done);
    });
    dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC));
}
@end
static NSRunningApplication *existingCore(NSString *identifier) {
    NSRunningApplication *current = NSRunningApplication.currentApplication;
    for (NSRunningApplication *other in
         [NSRunningApplication runningApplicationsWithBundleIdentifier:identifier]) {
        if (other.processIdentifier == getpid() || other.terminated ||
            (other.bundleURL && tpNeedsInstallation(other.bundleURL)))
            continue;
        // Simultaneous launches must not both yield to each other.
        if (!other.finishedLaunching) {
            NSComparisonResult order = other.launchDate && current.launchDate
                                           ? [other.launchDate compare:current.launchDate]
                                           : NSOrderedSame;
            if (order == NSOrderedDescending ||
                (order == NSOrderedSame && other.processIdentifier > getpid()))
                continue;
        }
        return other;
    }
    return nil;
}

bool tp_should_refuse_duplicate_instance(void) {
    @autoreleasepool {
        NSString *identifier = NSBundle.mainBundle.bundleIdentifier;
        if (!identifier.length || [identifier hasSuffix:@".preview"] ||
            tpNeedsInstallation(NSBundle.mainBundle.bundleURL) || !existingCore(identifier))
            return false;
        // Allow an updater's previous process to exit. No periodic checks.
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.5, false);
        NSRunningApplication *peer = existingCore(identifier);
        if (!peer)
            return false;
        NSRunningApplication *panel = tpRunningCopy(tpBundleID(@"panel"), tpPanelURL(peer.bundleURL));
        [(panel ?: peer) activateWithOptions:0];
        return true;
    }
}

void tp_run(Pilot *pilot, const char *dir, bool first) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        Controller *controller = [Controller new];
        controller.pilot = pilot;
        controller.directory = @(dir);
        controller.first = first;
        NSApp.delegate = controller;
        [NSApp run];
        NSApp.delegate = nil;
    }
}

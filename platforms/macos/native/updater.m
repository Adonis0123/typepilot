#import "updater.h"
#import "bundle.h"
#import <Sparkle/Sparkle.h>

static NSString *const Feed =
    @"https://github.com/Adonis0123/typepilot/releases/latest/download/appcast.xml";

static BOOL validChannel(NSDictionary *info) {
    NSString *encoded = info[@"SUPublicEDKey"];
    if (![encoded isKindOfClass:NSString.class] || encoded.length != 44 ||
        ![info[@"SUFeedURL"] isEqual:Feed] || ![info[@"SURequireSignedFeed"] isEqual:@YES] ||
        ![info[@"SUVerifyUpdateBeforeExtraction"] isEqual:@YES])
        return NO;
    NSData *key = [[NSData alloc] initWithBase64EncodedString:encoded options:0];
    return key.length == 32 && ![key isEqual:[NSMutableData dataWithLength:32]] &&
           [[key base64EncodedStringWithOptions:0] isEqual:encoded];
}

static void *TPUpdaterCanCheckContext = &TPUpdaterCanCheckContext;

@interface TPUpdater () <SPUStandardUserDriverDelegate, SPUUpdaterDelegate>
@property SPUStandardUpdaterController *driver;
@property NSString *unavailable;
@property NSString *available;
@property BOOL checkFailed;
@property BOOL checkQueued;
@end

@implementation TPUpdater
- (instancetype)init {
    if (!(self = [super init]))
        return nil;
    NSBundle *bundle = NSBundle.mainBundle;
    if (![bundle.bundleIdentifier isEqual:@"app.typepilot.core"])
        return nil;
    if (tpNeedsInstallation(bundle.bundleURL)) {
        _unavailable = @"移到「应用程序」后再检查更新";
        return self;
    }
    _unavailable = @"更新配置无效，请重新安装";
    if (!validChannel(bundle.infoDictionary))
        return self;

    SPUStandardUpdaterController *driver =
        [[SPUStandardUpdaterController alloc] initWithStartingUpdater:NO
                                                      updaterDelegate:self
                                                   userDriverDelegate:self];
    // Sparkle can also read a legacy feed override from the user's defaults.
    if (![driver.updater.feedURL.absoluteString isEqual:Feed] || ![driver.updater startUpdater:NULL])
        return self;
    _driver = driver;
    [_driver.updater addObserver:self
                      forKeyPath:@"canCheckForUpdates"
                         options:0
                         context:TPUpdaterCanCheckContext];
    _unavailable = nil;
    return self;
}

- (void)dealloc {
    if (_driver)
        [_driver.updater removeObserver:self
                             forKeyPath:@"canCheckForUpdates"
                                context:TPUpdaterCanCheckContext];
}

- (void)observeValueForKeyPath:(NSString *)keyPath
                      ofObject:(id)object
                        change:(NSDictionary<NSKeyValueChangeKey, id> *)change
                       context:(void *)context {
    if (context == TPUpdaterCanCheckContext) {
        [self notifyChanged];
        return;
    }
    [super observeValueForKeyPath:keyPath ofObject:object change:change context:context];
}

- (NSString *)feedURLStringForUpdater:(SPUUpdater *)updater {
    return Feed;
}

- (void)notifyChanged {
    if (_onStateChanged)
        _onStateChanged();
}

- (BOOL)setAutoCheck:(BOOL)enabled {
    if (!_driver)
        return NO;
    SPUUpdater *updater = _driver.updater;
    if (!enabled && updater.automaticallyDownloadsUpdates)
        updater.automaticallyDownloadsUpdates = NO;
    updater.automaticallyChecksForUpdates = enabled;
    [self notifyChanged];
    return YES;
}

- (BOOL)setAutoDownload:(BOOL)enabled {
    if (!_driver)
        return NO;
    SPUUpdater *updater = _driver.updater;
    if (enabled && (!updater.automaticallyChecksForUpdates || !updater.allowsAutomaticUpdates))
        return NO;
    updater.automaticallyDownloadsUpdates = enabled;
    [self notifyChanged];
    return YES;
}

- (BOOL)canTriggerCheck {
    return _driver && !_checkQueued && (_available != nil || _driver.updater.canCheckForUpdates);
}

- (BOOL)triggerCheckForUpdates {
    if (![self canTriggerCheck])
        return NO;
    _checkQueued = YES;
    SPUStandardUpdaterController *driver = _driver;
    dispatch_async(dispatch_get_main_queue(), ^{
      self.checkQueued = NO;
      [NSApp activateIgnoringOtherApps:YES];
      [driver checkForUpdates:nil];
      [self notifyChanged];
    });
    return YES;
}

- (NSString *)formattedLastCheck {
    if (!_driver.updater.lastUpdateCheckDate)
        return nil;
    return [NSDateFormatter localizedStringFromDate:_driver.updater.lastUpdateCheckDate
                                          dateStyle:NSDateFormatterShortStyle
                                          timeStyle:NSDateFormatterShortStyle];
}

- (NSDictionary *)statusDictionary {
    if (!_driver) {
        BOOL needsInstall = tpNeedsInstallation(NSBundle.mainBundle.bundleURL);
        return @{
            @"state" : needsInstall ? @"needs_installation" : @"invalid",
            @"unavailableReason" : _unavailable ?: @"更新配置无效，请重新安装",
            @"autoCheck" : @NO,
            @"autoDownload" : @NO,
            @"allowsAutoDownload" : @NO,
            @"canCheck" : @NO,
            @"checkFailed" : @NO,
        };
    }
    SPUUpdater *updater = _driver.updater;
    BOOL checks = updater.automaticallyChecksForUpdates;
    BOOL allows = updater.allowsAutomaticUpdates;
    BOOL canCheck = [self canTriggerCheck];
    NSMutableDictionary *dict = [@{
        @"state" : @"ready",
        @"autoCheck" : checks ? @YES : @NO,
        @"autoDownload" : (checks && allows && updater.automaticallyDownloadsUpdates) ? @YES : @NO,
        @"allowsAutoDownload" : allows ? @YES : @NO,
        @"canCheck" : canCheck ? @YES : @NO,
        @"checkFailed" : _checkFailed ? @YES : @NO,
    } mutableCopy];
    if (_available)
        dict[@"available"] = _available;
    NSString *lastCheck = [self formattedLastCheck];
    if (lastCheck)
        dict[@"lastCheck"] = lastCheck;
    return dict;
}

- (void)toggleChecks:(id)sender {
    (void)sender;
    if (_driver)
        [self setAutoCheck:!_driver.updater.automaticallyChecksForUpdates];
}

- (void)toggleDownloads:(id)sender {
    (void)sender;
    if (_driver)
        [self setAutoDownload:!_driver.updater.automaticallyDownloadsUpdates];
}

- (void)menuCheckForUpdates:(id)sender {
    (void)sender;
    [self triggerCheckForUpdates];
}

- (BOOL)validateMenuItem:(NSMenuItem *)item {
    if (item.action == @selector(menuCheckForUpdates:))
        return [self canTriggerCheck];
    return YES;
}

- (void)addItemsToMenu:(NSMenu *)menu {
    if (_unavailable) {
        [menu addItemWithTitle:_unavailable action:NULL keyEquivalent:@""];
        return;
    }
    SPUUpdater *updater = _driver.updater;
    NSString *title = _available ? [NSString stringWithFormat:@"更新至 %@…", _available]
                      : updater.canCheckForUpdates ? @"检查更新…"
                                                   : @"正在检查更新…";
    [menu addItemWithTitle:title action:@selector(menuCheckForUpdates:) keyEquivalent:@""].target =
        self;
    NSMenu *options = [[NSMenu alloc] initWithTitle:@"自动更新"];
    [menu addItemWithTitle:options.title action:NULL keyEquivalent:@""].submenu = options;
    options.autoenablesItems = NO;
    NSMenuItem *checks = [options addItemWithTitle:@"每天检查更新"
                                            action:@selector(toggleChecks:)
                                     keyEquivalent:@""];
    checks.target = self;
    checks.state = updater.automaticallyChecksForUpdates;
    NSMenuItem *downloads = [options addItemWithTitle:@"自动下载，退出时安装"
                                               action:@selector(toggleDownloads:)
                                        keyEquivalent:@""];
    downloads.target = self;
    downloads.enabled = updater.automaticallyChecksForUpdates && updater.allowsAutomaticUpdates;
    downloads.state = downloads.enabled && updater.automaticallyDownloadsUpdates;
    [options addItem:NSMenuItem.separatorItem];
    NSString *version = NSBundle.mainBundle.infoDictionary[@"CFBundleShortVersionString"];
    [options addItemWithTitle:[@"当前版本 " stringByAppendingString:version ?: @"—"]
                       action:NULL
                keyEquivalent:@""]
        .enabled = NO;
    NSString *status = @"尚未检查更新";
    NSString *date = [self formattedLastCheck];
    if (_checkFailed)
        status = @"上次检查失败，可手动重试";
    else if (date)
        status = [@"上次检查 " stringByAppendingString:date];
    [options addItemWithTitle:status action:NULL keyEquivalent:@""].enabled = NO;
}

- (void)updater:(SPUUpdater *)updater
    didFinishUpdateCycleForUpdateCheck:(SPUUpdateCheck)check
                                 error:(NSError *)error {
    (void)updater;
    (void)check;
    _checkQueued = NO;
    _checkFailed =
        error && !([error.domain isEqual:SUSparkleErrorDomain] &&
                   (error.code == SUNoUpdateError || error.code == SUInstallationCanceledError));
    [self notifyChanged];
}

// A scheduled check must not pull keyboard focus away from the application being typed in.
- (BOOL)supportsGentleScheduledUpdateReminders {
    return YES;
}
- (BOOL)standardUserDriverShouldHandleShowingScheduledUpdate:(SUAppcastItem *)update
                                         andInImmediateFocus:(BOOL)immediateFocus {
    return NO;
}
- (void)standardUserDriverWillHandleShowingUpdate:(BOOL)show
                                        forUpdate:(SUAppcastItem *)update
                                            state:(SPUUserUpdateState *)state {
    (void)show;
    if (!state.userInitiated) {
        NSString *version = update.displayVersionString;
        _available = [version substringToIndex:MIN(version.length, 32)];
        [self notifyChanged];
    }
}
- (void)standardUserDriverDidReceiveUserAttentionForUpdate:(SUAppcastItem *)update {
    (void)update;
    _available = nil;
    [self notifyChanged];
}
- (void)standardUserDriverWillFinishUpdateSession {
    _checkQueued = NO;
    _available = nil;
    [self notifyChanged];
}
@end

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

@interface TPUpdater () <SPUStandardUserDriverDelegate, SPUUpdaterDelegate>
@property SPUStandardUpdaterController *driver;
@property NSString *unavailable;
@property NSString *available;
@property BOOL checkFailed;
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
    _unavailable = nil;
    return self;
}

- (NSString *)feedURLStringForUpdater:(SPUUpdater *)updater {
    return Feed;
}

- (void)toggleChecks:(id)sender {
    SPUUpdater *updater = _driver.updater;
    BOOL enable = !updater.automaticallyChecksForUpdates;
    if (!enable && updater.automaticallyDownloadsUpdates)
        updater.automaticallyDownloadsUpdates = NO;
    updater.automaticallyChecksForUpdates = enable;
}

- (void)toggleDownloads:(id)sender {
    SPUUpdater *updater = _driver.updater;
    if (updater.automaticallyChecksForUpdates && updater.allowsAutomaticUpdates)
        updater.automaticallyDownloadsUpdates = !updater.automaticallyDownloadsUpdates;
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
    [menu addItemWithTitle:title action:@selector(checkForUpdates:) keyEquivalent:@""].target = _driver;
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
    if (_checkFailed)
        status = @"上次检查失败，可手动重试";
    else if (updater.lastUpdateCheckDate) {
        NSString *date = [NSDateFormatter localizedStringFromDate:updater.lastUpdateCheckDate
                                                        dateStyle:NSDateFormatterShortStyle
                                                        timeStyle:NSDateFormatterShortStyle];
        status = [@"上次检查 " stringByAppendingString:date];
    }
    [options addItemWithTitle:status action:NULL keyEquivalent:@""].enabled = NO;
}

- (void)updater:(SPUUpdater *)updater
    didFinishUpdateCycleForUpdateCheck:(SPUUpdateCheck)check
                                 error:(NSError *)error {
    _checkFailed =
        error && !([error.domain isEqual:SUSparkleErrorDomain] &&
                   (error.code == SUNoUpdateError || error.code == SUInstallationCanceledError));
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
    if (!state.userInitiated) {
        NSString *version = update.displayVersionString;
        _available = [version substringToIndex:MIN(version.length, 32)];
    }
}
- (void)standardUserDriverDidReceiveUserAttentionForUpdate:(SUAppcastItem *)update {
    _available = nil;
}
- (void)standardUserDriverWillFinishUpdateSession {
    _available = nil;
}
@end

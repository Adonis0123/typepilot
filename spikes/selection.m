#import "sources.h"
#import "region.h"
#import "fallback.h"
#import "selection.h"
#import "watch.h"
#import "bundle.h"
#include <assert.h>

static NSInteger tsmRequests, directRequests, accepted, failed, cancelled, fallbackCount;
static uint64_t epoch;
static bool secure;
static NSString *shown, *target;
static OSStatus result;
static SInt32 transport;
static dispatch_block_t deferred;

static void captureDeadline(dispatch_time_t d, dispatch_queue_t q, dispatch_block_t op) {
    deferred = [op copy];
}

@interface TPTestHost : NSObject
@property pid_t processIdentifier;
@property NSApplicationActivationPolicy activationPolicy;
@property NSString *bundleIdentifier;
@end
static TPTestHost *observer;
@implementation TPTestHost
+ (NSWorkspace *)sharedWorkspace {
    return (NSWorkspace *)(id)observer;
}
- (NSRunningApplication *)frontmostApplication {
    return (NSRunningApplication *)(id)self;
}
@end

static NSString *fakeProp(TISInputSourceRef s, CFStringRef key) {
    if (CFEqual(key, kTISPropertyInputSourceID))
        return (__bridge NSString *)s;
    if (CFEqual(key, kTISPropertyInputSourceType))
        return [(__bridge NSString *)s isEqual:@"ABC"]
                   ? (__bridge NSString *)kTISTypeKeyboardLayout
                   : (__bridge NSString *)kTISTypeKeyboardInputMode;
    return nil;
}
static MacIMESelectionResult sendRequest(TISInputSourceRef input, const MacIMESelectionOptions *o) {
    ++tsmRequests;
    assert(o->expectedFocusPID == observer.processIdentifier && o->attempts == 1);
    assert(o->sendTimeoutMilliseconds == 2 && o->replyTimeoutMilliseconds == 35);
    if (result == noErr)
        shown = (__bridge NSString *)input;
    return (MacIMESelectionResult){.status = result,
                                   .transportStatus = transport,
                                   .tsmStatus = 0,
                                   .stage = result == kMacIMEErrorReportedSourceMismatch
                                                ? kMacIMESelectionStageVerifyReportedSource
                                                : kMacIMESelectionStageComplete,
                                   .focusPIDBefore = observer.processIdentifier,
                                   .focusPIDAfter = observer.processIdentifier};
}

// Intercept only the controller's system calls. Never change real focus or keyboard settings.
#define NSWorkspace TPTestHost
#define TISCopyCurrentKeyboardInputSource() ((TISInputSourceRef)CFBridgingRetain(shown))
#define prop fakeProp
#define IsSecureEventInputEnabled() secure
#define TISSelectInputSource(src) (directRequests++, shown = (__bridge NSString *)src, noErr)
#define MacIMESelectInputSourceWithOptions sendRequest
#define dispatch_after captureDeadline
#import "core.m"

@implementation TPFallback
- (void)startForPID:(pid_t)pid source:(TISInputSourceRef)src completion:(void (^)(BOOL))completion {
    ++fallbackCount;
    completion(NO);
}
- (void)cancel {
}
@end

// The epoch belongs to the active visit. A stale callback cannot complete another visit.
uint32_t tp_flags(Pilot *p) { return 0; }
bool tp_reload(Pilot *p) { return false; }
bool tp_recover_state(Pilot *p) { return false; }
const char *tp_setting(Pilot *p, const char *s) { return ""; }
bool tp_edit(Pilot *p, const char *a, const char *s) { return false; }
void tp_cancel(Pilot *p) {
    ++cancelled;
    ++epoch;
}
const char *tp_enter(Pilot *p, const char *a, uint32_t area, const char *s, uint64_t *out) {
    *out = ++epoch;
    return target.UTF8String;
}
void tp_observed(Pilot *p, const char *s) {}
void tp_unavailable(Pilot *p, uint64_t e) {}
void tp_complete(Pilot *p, uint64_t e, bool ok, const char *actual, const char *day) {
    if (e != epoch)
        return;
    if (ok && [target isEqual:@(actual)])
        ++accepted;
    else
        ++failed;
}
bool tp_dirty(Pilot *p) { return false; }
void *tp_snapshot(Pilot *p) { return NULL; }
bool tp_write(void *s) { return true; }
void tp_written(Pilot *p, bool v) {}

static Controller *trial(NSString *t, OSStatus status, SInt32 raw) {
    tsmRequests = directRequests = accepted = failed = cancelled = fallbackCount = 0;
    secure = NO;
    deferred = nil;
    observer = [TPTestHost new];
    observer.processIdentifier = getpid() + 100;
    observer.bundleIdentifier = @"app.typepilot.fixture";
    target = t;
    shown = [t isEqual:@"ABC"] ? @"pinyin" : @"ABC";
    result = status;
    transport = raw;
    Controller *c = [Controller new];
    c.catalog = @{@"ABC" : @"ABC", @"pinyin" : @"pinyin"};
    [c focusWithElement:nil];
    return c;
}

int main(void) {
    @autoreleasepool {
        Controller *c = trial(@"ABC", noErr, 0);
        BOOL routed = (tsmRequests == 1 && !directRequests && accepted == 1);
        if (!routed)
            puts("FAIL: layout changed only in the background");

        c = trial(@"pinyin", kMacIMEErrorReportedSourceMismatch, 0);
        BOOL waits = deferred != nil && !accepted && !failed && tsmRequests == 1;
        if (!waits)
            puts("FAIL: successful foreground reply counted as failure before TIS notification");
        if (!routed || !waits)
            return 1;
        [c sourceChanged];
        assert(!accepted && !failed);
        shown = target;
        [c sourceChanged];
        [c sourceChanged];
        deferred();
        assert(accepted == 1 && !failed && tsmRequests == 1);

        c = trial(@"ABC", kMacIMEErrorReportedSourceMismatch, 0);
        deferred();
        shown = target;
        [c sourceChanged];
        assert(!accepted && failed == 1 && tsmRequests == 1);

        c = trial(@"ABC", kMacIMEErrorReportedSourceMismatch, 0);
        secure = YES;
        shown = target;
        [c sourceChanged];
        secure = NO;
        deferred();
        assert(!accepted && !failed && cancelled);

        c = trial(@"ABC", kMacIMEErrorReportedSourceMismatch, 0);
        observer.processIdentifier++;
        shown = target;
        [c sourceChanged];
        deferred();
        assert(!accepted && !failed);

        c = trial(@"ABC", kMacIMEErrorReportedSourceMismatch, 0);
        dispatch_block_t old = deferred;
        observer.processIdentifier++;
        target = @"pinyin";
        shown = @"ABC";
        [c focusWithElement:nil];
        old();
        assert(!accepted && !failed && tsmRequests == 2);
        shown = target;
        [c sourceChanged];
        deferred();
        assert(accepted == 1 && !failed);

        c = trial(@"ABC", kMacIMEErrorTransport, kCFMessagePortReceiveTimeout);
        assert(tsmRequests == 1 && !directRequests && !fallbackCount && !accepted && failed == 1);

        c = trial(@"ABC", kMacIMEErrorTransport, kCFMessagePortSendTimeout);
        assert(tsmRequests == 1 && directRequests == 1 && !fallbackCount && accepted == 1);

        c = trial(@"pinyin", kMacIMEErrorNoTSMPort, 0);
        assert(tsmRequests == 1 && !directRequests && fallbackCount == 1 && failed == 1);

        c = trial(@"pinyin", kMacIMEErrorFocusChanged, 0);
        assert(tsmRequests == 1 && !directRequests && !fallbackCount && !failed && !accepted &&
               cancelled);
        puts("Foreground selection fixtures: PASS");
    }
}

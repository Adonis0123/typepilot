// Model a missing activation notification without opening a window or switching input.
#import "../native/fallback.h"
#include <assert.h>

static dispatch_block_t deadlineTimer, dismissTimer, onShow;
static BOOL secure, selectOK;
static int calls;
static void captureTimer(dispatch_time_t when, dispatch_queue_t queue, dispatch_block_t block) {
    if (!deadlineTimer)
        deadlineTimer = [block copy];
    else
        dismissTimer = [block copy];
}

@interface TestWindow : NSObject
@property CGFloat alphaValue;
@property BOOL ignoresMouseEvents, keyWindow;
@end
@implementation TestWindow
- (instancetype)initWithContentRect:(NSRect)rect styleMask:(NSUInteger)style
                            backing:(NSUInteger)store defer:(BOOL)defer { return [super init]; }
- (void)makeKeyAndOrderFront:(id)sender {
    self.keyWindow = YES;
    if (onShow)
        onShow();
}
- (void)orderOut:(id)sender { self.keyWindow = NO; }
@end
@interface TestHost : NSObject
@property pid_t processIdentifier;
@property BOOL active;
@property NSNotificationCenter *notificationCenter;
@end
static TestHost *host;
@implementation TestHost
+ (TestHost *)sharedWorkspace { return host; }
- (TestHost *)frontmostApplication { return self; }
- (void)activateIgnoringOtherApps:(BOOL)flag { self.active = YES; }
- (void)hide:(id)sender { self.active = NO; }
@end
#define NSWorkspace TestHost
#define NSApp host
#define NSWindow TestWindow
#define IsSecureEventInputEnabled() secure
#define TISCopyCurrentKeyboardInputSource() CFBridgingRetain(@"ABC")
#define TISSelectInputSource(target) (calls++, selectOK ? noErr : paramErr)
#define dispatch_after captureTimer
#import "../native/fallback.m"

static BOOL trial(pid_t current, BOOL selected, BOOL blocked, BOOL notified, BOOL cancelled) {
    deadlineTimer = dismissTimer = nil;
    host = [TestHost new];
    host.notificationCenter = [NSNotificationCenter new];
    host.processIdentifier = 41;
    secure = NO;
    selectOK = selected;
    calls = 0;
    TPFallback *helper = [TPFallback new];
    __block int replies = 0;
    __block BOOL success = NO;
    [helper startForPID:41 source:(__bridge TISInputSourceRef)@"pinyin" completion:^(BOOL ok) {
        ++replies;
        success = ok;
    }];
    host.processIdentifier = getpid();
    [helper focusChanged:nil];
    assert(calls == 1 && !replies && dismissTimer && deadlineTimer);
    dismissTimer();
    assert(!host.active && !replies);
    if (cancelled)
        [helper cancel];
    secure = blocked;
    host.processIdentifier = current;
    if (notified)
        [helper focusChanged:nil];
    deadlineTimer();
    [helper focusChanged:nil];
    assert(calls == 1 && replies == !cancelled);
    return success;
}

static BOOL interruptedBeforeActivation(BOOL password) {
    deadlineTimer = dismissTimer = nil;
    host = [TestHost new];
    host.notificationCenter = [NSNotificationCenter new];
    host.processIdentifier = 41;
    secure = NO;
    calls = 0;
    onShow = ^{
      if (password)
          secure = YES;
      else
          host.processIdentifier = 42;
    };
    __block BOOL rejected = NO;
    TPFallback *helper = [TPFallback new];
    [helper startForPID:41 source:(__bridge TISInputSourceRef)@"pinyin" completion:^(BOOL ok) {
        rejected = !ok;
    }];
    onShow = nil;
    BOOL safe = rejected && !host.active && !calls;
    [helper cancel];
    return safe;
}

int main(void) {
    @autoreleasepool {
        assert(trial(41, YES, NO, YES, NO));
        assert(!trial(41, NO, NO, NO, NO));
        assert(!trial(42, YES, NO, NO, NO));
        assert(!trial(0, YES, NO, NO, NO));
        assert(!trial(41, YES, YES, NO, NO));
        assert(!trial(41, YES, NO, NO, YES));
        assert(!trial(42, YES, NO, YES, NO));
        if (!trial(41, YES, NO, NO, NO)) {
            puts("FAIL: returned to original app without a notification");
            return 1;
        }
        if (!interruptedBeforeActivation(NO) || !interruptedBeforeActivation(YES)) {
            puts("FAIL: requested focus after the active app or secure input changed");
            return 1;
        }
        puts("Fallback return fixtures: PASS");
    }
}

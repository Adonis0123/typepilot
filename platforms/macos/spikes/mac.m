#include <poll.h>
#import <Cocoa/Cocoa.h>
#import "../native/selection.h"
#import "../native/fallback.h"

// The switching process must not own the text view. Measure actual composition
// separately from the synchronous request. Never post keys to another app.
static TISInputSourceRef source(NSString *name) {
    NSDictionary *filter = @{(__bridge NSString *)kTISPropertyInputSourceID : name};
    NSArray *list = CFBridgingRelease(TISCreateInputSourceList((__bridge CFDictionaryRef)filter, false));
    return list.count ? (TISInputSourceRef)CFRetain((__bridge CFTypeRef)list.firstObject) : NULL;
}
static BOOL ready(void) {
    NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
    CGEventFlags modifiers = kCGEventFlagMaskCommand | kCGEventFlagMaskControl |
                             kCGEventFlagMaskAlternate | kCGEventFlagMaskShift | kCGEventFlagMaskAlphaShift;
    return [session[(__bridge NSString *)kCGSessionOnConsoleKey] boolValue] &&
           ![session[@"CGSSessionScreenIsLocked"] boolValue] && !IsSecureEventInputEnabled() &&
           !(CGEventSourceFlagsState(kCGEventSourceStateHIDSystemState) & modifiers);
}
static double now(void) { return NSProcessInfo.processInfo.systemUptime * 1000; }
static void later(int ms, dispatch_block_t block) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, ms * NSEC_PER_MSEC), dispatch_get_main_queue(),
                   block);
}
static void reply(int rc, double start) {
    printf("%d %.3f\n", rc, now() - start);
    fflush(stdout);
}
static int helper(pid_t parent) {
    TISInputSourceRef pinyin = source(@"com.apple.inputmethod.SCIM.ITABC");
    if (!pinyin)
        return 2;
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
      int ch;
      while ((ch = getchar()) != EOF) {
          int mode = ch;
          dispatch_async(dispatch_get_main_queue(), ^{
            double start = now();
            pid_t focused = 0;
            if (!ready() || MacIMEGetKeyFocusProcessID(&focused) || focused != parent) {
                reply(-1, start);
                return;
            }
            if (mode == 'a' || mode == 'c') {
                reply(0, start);
            } else if (mode == 'p') {
                MacIMESelectionOptions options = selectionOptions(parent);
                reply(MacIMESelectInputSourceWithOptions(pinyin, &options).status, start);
            } else if (mode == 'd') {
                reply(TISSelectInputSource(pinyin), start);
            } else {
                TPFallback *fallback = [TPFallback new];
                [fallback startForPID:parent
                               source:pinyin
                           completion:^(BOOL ok) {
                             reply(ok ? 0 : -2, start);
                           }];
            }
          });
      }
      exit(0);
    });
    [NSApp run];
    return 0;
}
static NSTextView *field;
static NSWindow *window;
static TISInputSourceRef initial, abc;
static NSTask *task;
static NSPipe *inPipe, *outPipe;
static int remaining, trials, success, rejects, stale;
static char mode;
static NSMutableArray<NSNumber *> *times, *commitTimes;
static double requested;
static const int64_t probeEvent = 0x545050;
static BOOL validCharacter(void) {
    if (mode == 'a')
        return !field.hasMarkedText && [field.string isEqual:@"ni "];
    return !field.hasMarkedText && ([field.string isEqual:@"你"] || [field.string isEqual:@"尼"]);
}
static _Noreturn void finish(int code) {
    if (initial && NSApp.active && !IsSecureEventInputEnabled())
        TISSelectInputSource(initial);
    [inPipe.fileHandleForWriting closeFile];
    if (times.count) {
        [times sortUsingSelector:@selector(compare:)];
        printf("mode=%c trials=%lu correct=%d rejected=%d stale=%d call_p50=%.3fms call_p95=%.3fms\n",
               mode, times.count, success, rejects, stale, [times[times.count / 2] doubleValue],
               [times[(NSUInteger)ceil(times.count * .95) - 1] doubleValue]);
    }
    if (commitTimes.count) {
        [commitTimes sortUsingSelector:@selector(compare:)];
        printf("request_to_commit_n=%lu request_to_commit_p95=%.3fms\n", commitTimes.count,
               [commitTimes[(NSUInteger)ceil(commitTimes.count * .95) - 1] doubleValue]);
    }
    printf("result=%d\n", code);
    exit(code);
}
static void run(void) {
    if (!remaining)
        finish(success == trials && !rejects && commitTimes.count == (NSUInteger)trials ? 0 : 1);
    if (!NSApp.active || !window.keyWindow || !ready()) {
        fprintf(stderr, "inactive=%d key=%d secure=%d\n", !NSApp.active, window.keyWindow,
                IsSecureEventInputEnabled());
        finish(3);
    }
    [field.inputContext discardMarkedText];
    field.string = @"";
    if (TISSelectInputSource(abc))
        finish(4);
    if (mode == 'c') {
        TISInputSourceRef pinyin = source(@"com.apple.inputmethod.SCIM.ITABC");
        if (!pinyin || TISSelectInputSource(pinyin))
            finish(4);
        CFRelease(pinyin);
    }
    later(55, ^{
      if (!NSApp.active || !window.keyWindow || !ready() || !task.running)
          finish(3);
      requested = now();
      [inPipe.fileHandleForWriting writeData:[NSData dataWithBytes:&mode length:1]];
      dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        struct pollfd fd = {outPipe.fileHandleForReading.fileDescriptor, POLLIN, 0};
        if (poll(&fd, 1, 1000) <= 0) {
            dispatch_async(dispatch_get_main_queue(), ^{
              finish(5);
            });
            return;
        }
        NSData *data = outPipe.fileHandleForReading.availableData;
        NSString *msg = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
        dispatch_async(dispatch_get_main_queue(), ^{
          int rc;
          double elapsed;
          if (!msg || sscanf(msg.UTF8String, "%d %lf", &rc, &elapsed) != 2)
              finish(6);
          [times addObject:@(elapsed)];
          rejects += rc != 0;
          if (!NSApp.active || !window.keyWindow || !ready()) {
              stale++;
              finish(7);
          }
          for (int k = 0; k < 3; k++) {
              CGKeyCode key = (CGKeyCode[]){45, 34, 49}[k];
              for (int i = 0; i < 2; i++) {
                  CGEventRef ev = CGEventCreateKeyboardEvent(NULL, key, i == 0);
                  if (!ev)
                      finish(9);
                  CGEventSetFlags(ev, 0);
                  CGEventSetIntegerValueField(ev, kCGEventSourceUserData, probeEvent);
                  // Use AppKit's normal text input path without cross-process event permissions.
                  NSEvent *input = [NSEvent eventWithCGEvent:ev];
                  CFRelease(ev);
                  if (!input)
                      finish(9);
                  [NSApp postEvent:input atStart:NO];
              }
          }
          later(185, ^{
            if (!NSApp.active || !window.keyWindow || !ready())
                finish(7);
            BOOL ok = validCharacter();
            requested = 0;
            success += ok;
            remaining--;
            run();
          });
        });
      });
    });
}
int main(int argc, char **argv) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        if (argc == 2 && !strcmp(argv[1], "child"))
            return helper(getppid());
        if (argc != 3 || strlen(argv[1]) != 1 || !strchr("dpwac", argv[1][0]) ||
            !strlen(argv[2]) || strlen(argv[2]) > 5 || strspn(argv[2], "0123456789") != strlen(argv[2]) ||
            atoi(argv[2]) < 1 || atoi(argv[2]) > 10000)
            return 64;
        mode = argv[1][0];
        remaining = trials = atoi(argv[2]);
        times = [NSMutableArray array];
        commitTimes = [NSMutableArray array];
        initial = TISCopyCurrentKeyboardInputSource();
        abc = source(@"com.apple.keylayout.ABC");
        if (!abc || !initial || !ready()) {
            fprintf(stderr, "need unlocked desktop, ABC and inactive secure input\n");
            return 2;
        }
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 420, 130)
                                             styleMask:NSWindowStyleMaskTitled
                                               backing:NSBackingStoreBuffered
                                                 defer:NO];
        window.restorable = NO;
        [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown | NSEventMaskFlagsChanged |
                                                     NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown
                                              handler:^NSEvent *(NSEvent *event) {
                                                if (event.type != NSEventTypeKeyDown || !event.CGEvent ||
                                                    CGEventGetIntegerValueField(event.CGEvent,
                                                        kCGEventSourceUserData) != probeEvent)
                                                    finish(10);
                                                return event;
                                              }];
        window.title = @"TypePilot · 输入验证";
        [window center];
        field = [[NSTextView alloc] initWithFrame:window.contentView.bounds];
        field.font = [NSFont systemFontOfSize:28];
        [NSNotificationCenter.defaultCenter addObserverForName:NSTextDidChangeNotification
                                                        object:field
                                                         queue:nil
                                                    usingBlock:^(NSNotification *note) {
                                                      (void)note;
                                                      if (requested > 0 && validCharacter()) {
                                                          [commitTimes addObject:@(now() - requested)];
                                                          requested = 0;
                                                      }
                                                    }];
        window.contentView = field;
        [window makeKeyAndOrderFront:nil];
        [window makeFirstResponder:field];
        task = [NSTask new];
        task.executableURL = NSBundle.mainBundle.executableURL;
        task.arguments = @[ @"child" ];
        task.standardInput = inPipe = [NSPipe pipe];
        task.standardOutput = outPipe = [NSPipe pipe];
        if (![task launchAndReturnError:nil])
            return 8;
        [NSApp activateIgnoringOtherApps:YES];
        later(500, ^{
          run();
        });
        [NSApp run];
    }
}

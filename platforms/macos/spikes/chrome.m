#import <Carbon/Carbon.h>
#import "../native/region.h"
static int changes, matches, notifications, repeated, unknown;
static TPRegion last;
static TPRegionCache controls;
static void observe(AXObserverRef observer, AXUIElementRef node, CFStringRef note, void *ctx) {
    (void)observer;
    (void)note;
    int ticket = ++notifications;
    id root = (__bridge id)ctx;
    id element = (__bridge id)node;
    NSTimeInterval received = NSProcessInfo.processInfo.systemUptime;
    afterChromeFocus(^{
      if (ticket != notifications || IsSecureEventInputEnabled())
          return;
      NSTimeInterval start = NSProcessInfo.processInfo.systemUptime;
      TPRegion region = focusedRegion((__bridge AXUIElementRef)root, element, &controls, start + 0.002);
      NSTimeInterval end = NSProcessInfo.processInfo.systemUptime;
      if (region == TPUnknown) {
          // The engine leaves the previous region untouched. Do not shift the rest of the sequence.
          printf("unknown=%d event=%d ms=%.3f total=%.3f\n", ++unknown, ticket,
                 (end - start) * 1000, (end - received) * 1000);
          fflush(stdout);
          return;
      }
      if (region == last) {
          repeated++;
          return;
      }
      last = region;
      matches += region == (changes % 2 == 0 ? TPAddress : TPPage);
      printf("change=%d event=%d ms=%.3f total=%.3f region=%s\n", ++changes, ticket,
             (end - start) * 1000, (end - received) * 1000, region == TPAddress ? "address" : "page");
      fflush(stdout);
      if (changes == 100)
          CFRunLoopStop(CFRunLoopGetCurrent());
    });
}
int main(int argc, char **argv) {
    @autoreleasepool {
        NSArray *instances =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:@"com.google.Chrome"];
        NSRunningApplication *chrome = nil;
        if (argc == 1 && instances.count == 1)
            chrome = instances.firstObject;
        else if (argc == 2)
            for (NSRunningApplication *candidate in instances)
                if ([@(candidate.processIdentifier).stringValue isEqual:@(argv[1])])
                    chrome = candidate;
        if (!chrome && instances.count) {
            fputs("Choose one running Chrome instance: chrome-probe <pid>\n", stderr);
            return 64;
        }
        if (!chrome || !AXIsProcessTrusted() || IsSecureEventInputEnabled()) {
            puts("need unlocked Chrome and accessibility");
            return 2;
        }
        AXUIElementRef app = AXUIElementCreateApplication(chrome.processIdentifier);
        if (!app)
            return 3;
        AXObserverRef observer = createFocusObserver(chrome.processIdentifier, observe, (void *)app);
        if (!observer) {
            CFRelease(app);
            return 3;
        }
        CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer),
                           kCFRunLoopDefaultMode);
        NSTimeInterval start = NSProcessInfo.processInfo.systemUptime;
        TPRegion initial = focusedRegion(app, nil, &controls, start + 0.002);
        NSTimeInterval elapsed = NSProcessInfo.processInfo.systemUptime - start;
        puts("ready");
        printf("initial=%s ms=%.3f\n", initial == TPAddress ? "address"
                                      : initial == TPPage ? "page"
                                                          : "unknown", elapsed * 1000);
        fflush(stdout);
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 180, false);
        CFRunLoopRemoveSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer),
                              kCFRunLoopDefaultMode);
        CFRelease(observer);
        CFRelease(app);
        printf("matched=%d/100 notifications=%d repeated=%d unknown=%d\n", matches, notifications,
               repeated, unknown);
        return initial != TPUnknown && matches == 100 && !unknown ? 0 : 1;
    }
}

#import <Cocoa/Cocoa.h>
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        NSStatusItem *item =
            [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        item.button.title = @"TP";
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 12 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
          [NSStatusBar.systemStatusBar removeStatusItem:item];
          [NSApp terminate:nil];
        });
        [NSApp run];
    }
}

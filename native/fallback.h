#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>

// A bounded, single-use handoff. The original application must regain focus
// before a selection can be reported as complete.
@interface TPFallback : NSObject
- (void)startForPID:(pid_t)pid source:(TISInputSourceRef)source completion:(void (^)(BOOL))completion;
- (void)cancel;
@end

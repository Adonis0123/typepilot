#import "fallback.h"

@implementation TPFallback {
    pid_t _pid;
    NSWindow *_window;
    id _target, _before;
    void (^_done)(BOOL);
    BOOL _selected, _returning, _attempted;
}

- (void)dismiss {
    if (!_window)
        return;
    [_window orderOut:nil];
    _window = nil;
    if (NSApp.active)
        [NSApp hide:nil];
}

- (void)cancel {
    _done = nil;
    [NSNotificationCenter.defaultCenter removeObserver:self];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
    [self dismiss];
}

- (void)finish:(BOOL)ok {
    void (^completion)(BOOL) = _done;
    [self cancel];
    if (completion)
        completion(ok);
}

- (void)focusChanged:(NSNotification *)note {
    if (!_done)
        return;
    pid_t active = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    if (IsSecureEventInputEnabled() || (active && active != getpid() && active != _pid)) {
        [self finish:NO];
        return;
    }
    if (_returning) {
        if (active == _pid)
            [self finish:_selected];
        return;
    }
    if (_attempted || !NSApp.active || active != getpid() || !_window.keyWindow)
        return;
    _attempted = YES;
    id current = CFBridgingRelease(TISCopyCurrentKeyboardInputSource());
    if (!current || !CFEqual((__bridge CFTypeRef)_before, (__bridge CFTypeRef)current)) {
        [self finish:NO];
        return;
    }
    _selected = TISSelectInputSource((__bridge TISInputSourceRef)_target) == noErr;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 45 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
      if (!self->_done)
          return;
      self->_returning = YES;
      [self dismiss];
      [self focusChanged:nil];
    });
}

- (void)startForPID:(pid_t)pid source:(TISInputSourceRef)source completion:(void (^)(BOOL))completion {
    dispatch_time_t deadline = dispatch_time(DISPATCH_TIME_NOW, 125 * NSEC_PER_MSEC);
    _pid = pid;
    _target = (__bridge id)source;
    _before = CFBridgingRelease(TISCopyCurrentKeyboardInputSource());
    _done = [completion copy];
    _window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 2, 2)
                                          styleMask:NSWindowStyleMaskTitled
                                            backing:NSBackingStoreBuffered
                                              defer:NO];
    _window.alphaValue = 0;
    _window.ignoresMouseEvents = YES;
    if (!_before || IsSecureEventInputEnabled() ||
        NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier != pid) {
        [self finish:NO];
        return;
    }
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(focusChanged:)
                                               name:NSWindowDidBecomeKeyNotification
                                             object:_window];
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(focusChanged:)
                                               name:NSApplicationDidBecomeActiveNotification
                                             object:NSApp];
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(focusChanged:)
                                               name:NSApplicationDidResignActiveNotification
                                             object:NSApp];
    [NSWorkspace.sharedWorkspace.notificationCenter
        addObserver:self
           selector:@selector(focusChanged:)
               name:NSWorkspaceDidActivateApplicationNotification
             object:nil];
    dispatch_after(deadline, dispatch_get_main_queue(), ^{
      // Hiding the helper can return focus without a workspace activation notification.
      if (self->_done && self->_returning)
          [self focusChanged:nil];
      if (self->_done)
          [self finish:NO];
    });
    [_window makeKeyAndOrderFront:nil];
    if (!_done)
        return;
    pid_t active = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    if (IsSecureEventInputEnabled() || (active != pid && active != getpid())) {
        [self finish:NO];
        return;
    }
    if (active == pid)
        [NSApp activateIgnoringOtherApps:YES];
    else
        [self focusChanged:nil];
}
@end

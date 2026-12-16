#import <Cocoa/Cocoa.h>

// Chrome emits several focus notifications before the omnibox hierarchy settles.
static inline void afterChromeFocus(dispatch_block_t inspect) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 6 * NSEC_PER_MSEC), dispatch_get_main_queue(),
                   inspect);
}

// Registration includes Chrome's initial AX handshake. Never spend that time on a focus event.
static inline AXObserverRef createFocusObserver(pid_t pid, AXObserverCallback callback, void *context) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app)
        return NULL;
    AXObserverRef observer = NULL;
    if (AXUIElementSetMessagingTimeout(app, 0.050) != kAXErrorSuccess ||
        AXObserverCreate(pid, callback, &observer) != kAXErrorSuccess ||
        AXObserverAddNotification(observer, app, kAXFocusedUIElementChangedNotification, context) !=
            kAXErrorSuccess) {
        if (observer)
            CFRelease(observer);
        observer = NULL;
    }
    CFRelease(app);
    return observer;
}

// Read only role metadata. A DOM element can have an arbitrary CSS class,
// so a web text field must never be classified on class name alone.
static BOOL beginQuery(AXUIElementRef node, NSTimeInterval deadline) {
    NSTimeInterval remaining = deadline - NSProcessInfo.processInfo.systemUptime;
    // Leave the transport a whole millisecond. The absolute result deadline still applies.
    return node && remaining > 0 &&
           AXUIElementSetMessagingTimeout(node, (float)(ceil(remaining * 1000) / 1000)) == kAXErrorSuccess;
}

static id attribute(AXUIElementRef node, CFStringRef key, NSTimeInterval deadline) {
    if (!beginQuery(node, deadline))
        return nil;
    CFTypeRef value = NULL;
    AXError result = AXUIElementCopyAttributeValue(node, key, &value);
    id object = CFBridgingRelease(value);
    return result == kAXErrorSuccess ? object : nil;
}

static NSArray *metadata(AXUIElementRef node, NSArray *names, NSTimeInterval deadline) {
    if (!beginQuery(node, deadline))
        return nil;
    CFArrayRef values = NULL;
    AXError result = AXUIElementCopyMultipleAttributeValues(node, (__bridge CFArrayRef)names, 0, &values);
    NSArray *objects = CFBridgingRelease(values);
    return result == kAXErrorSuccess && objects.count == names.count ? objects : nil;
}

typedef NS_ENUM(uint32_t, TPRegion) {
    TPApplication = 0,
    TPAddress = 1,
    TPPage = 2,
    TPUnknown = 3,
};

static TPRegion classifyField(id field, NSTimeInterval deadline) {
    if (!field || CFGetTypeID((__bridge CFTypeRef)field) != AXUIElementGetTypeID())
        return TPUnknown;
    AXUIElementRef node = (__bridge AXUIElementRef)field;
    NSArray *values = metadata(node, @[ @"AXRole", @"AXDOMClassList", @"AXParent" ], deadline);
    id role = values[0];
    if (![role isKindOfClass:NSString.class])
        return TPUnknown;
    if ([role isEqual:@"AXWebArea"])
        return TPPage;
    id classes = values[1];
    BOOL omnibox = ([role isEqual:@"AXTextField"] || [role isEqual:@"AXComboBox"]) &&
                   [classes isKindOfClass:NSArray.class] && [classes containsObject:@"OmniboxViewViews"];
    id parent = values[2];
    for (int i = 0; i < 8 && parent; i++) {
        if (CFGetTypeID((__bridge CFTypeRef)parent) != AXUIElementGetTypeID())
            return TPUnknown;
        AXUIElementRef element = (__bridge AXUIElementRef)parent;
        NSArray *ancestor = metadata(element, @[ @"AXRole", @"AXParent" ], deadline);
        id kind = ancestor[0];
        if (![kind isKindOfClass:NSString.class])
            return TPUnknown;
        if ([kind isEqual:@"AXWebArea"])
            return TPPage;
        if ([kind isEqual:@"AXWindow"])
            return omnibox ? TPAddress : TPUnknown;
        parent = ancestor[1];
    }
    return TPUnknown;
}

// Opaque AX identities only, scoped to a single active Chrome observer.
typedef struct {
    __strong id address;
    __strong id page;
    NSTimeInterval lastEvent;
} TPRegionCache;

static TPRegion verifiedControl(TPRegionCache *cache, id element) {
    if ([cache->address isEqual:element])
        return TPAddress;
    if ([cache->page isEqual:element])
        return TPPage;
    return TPUnknown;
}

static TPRegion focusedRegion(AXUIElementRef root, id notification, TPRegionCache *cache,
                              NSTimeInterval deadline) {
    NSTimeInterval now = NSProcessInfo.processInfo.systemUptime;
    if (now >= deadline)
        return TPUnknown;
    if (!notification || now - cache->lastEvent > 3)
        *cache = (TPRegionCache){0};
    cache->lastEvent = now;
    TPRegion region = verifiedControl(cache, notification);
    if (region != TPUnknown)
        return region;

    id field = attribute(root, kAXFocusedUIElementAttribute, deadline);
    region = verifiedControl(cache, field);
    if (region == TPUnknown)
        region = classifyField(field, deadline);
    if (NSProcessInfo.processInfo.systemUptime > deadline)
        return TPUnknown;
    // Chrome can deliver a notification for a control that already lost focus.
    if ([field isEqual:notification]) {
        if (region == TPAddress)
            cache->address = field;
        else if (region == TPPage)
            cache->page = field;
    }
    return region;
}

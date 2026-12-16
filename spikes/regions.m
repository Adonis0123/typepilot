// Each AX node here is an opaque identity. No cross-process attributes are read.
#import <Cocoa/Cocoa.h>
#include <assert.h>

static AXUIElementRef root, field, parent, above;
static NSString *kind, *ancestor, *container;
static NSArray *classes;
static int reads;
static AXError readSample(AXUIElementRef node, CFStringRef name, CFTypeRef *out) {
    reads++;
    id value = nil;
    if (node == root && CFEqual(name, kAXFocusedUIElementAttribute))
        value = (__bridge id)field;
    else if (node == field && CFEqual(name, kAXRoleAttribute))
        value = kind;
    else if (node == field && CFEqual(name, CFSTR("AXDOMClassList")))
        value = classes;
    else if (node == field && CFEqual(name, kAXParentAttribute))
        value = (__bridge id)parent;
    else if (node == parent && CFEqual(name, kAXRoleAttribute))
        value = ancestor;
    else if (node == parent && CFEqual(name, kAXParentAttribute))
        value = (__bridge id)above;
    else if (node == above && CFEqual(name, kAXRoleAttribute))
        value = container;
    else if (node == above && CFEqual(name, kAXParentAttribute))
        value = nil;
    else
        assert(!"Unexpected attribute");
    *out = CFBridgingRetain(value);
    return value ? kAXErrorSuccess : kAXErrorCannotComplete;
}
static AXError readSamples(AXUIElementRef node, CFArrayRef names,
                           AXCopyMultipleAttributeOptions options, CFArrayRef *out) {
    assert(options == 0);
    NSMutableArray *values = [NSMutableArray array];
    for (NSString *name in (__bridge NSArray *)names) {
        CFTypeRef value = NULL;
        readSample(node, (__bridge CFStringRef)name, &value);
        [values addObject:CFBridgingRelease(value) ?: NSNull.null];
    }
    *out = (__bridge_retained CFArrayRef)values;
    return kAXErrorSuccess;
}
#define AXUIElementCopyAttributeValue readSample
#define AXUIElementCopyMultipleAttributeValues readSamples
#import "../native/region.h"
#undef AXUIElementCopyMultipleAttributeValues
#undef AXUIElementCopyAttributeValue

static TPRegionCache controls;
static TPRegion event(id node) {
    return focusedRegion(root, node, &controls, NSProcessInfo.processInfo.systemUptime + 1);
}
static TPRegion classify(void) {
    return event(nil);
}
int main(void) {
    @autoreleasepool {
        root = AXUIElementCreateApplication(getpid());
        field = AXUIElementCreateApplication(getpid());
        parent = AXUIElementCreateApplication(getpid());
        assert(focusedRegion(root, nil, &controls, 0) == TPUnknown && reads == 0);
        assert(classify() == TPUnknown);
        kind = @"AXWebArea";
        assert(classify() == TPPage);
        kind = @"AXTextField";
        classes = @[ @"OmniboxViewViews" ];
        assert(classify() == TPUnknown);
        ancestor = @"AXToolbar";
        above = AXUIElementCreateApplication(getpid());
        container = @"AXWebArea";
        assert(classify() == TPPage);
        container = @"AXWindow";
        assert(classify() == TPAddress);
        CFRelease(above);
        above = NULL;
        ancestor = @"AXWebArea";
        assert(classify() == TPPage);
        classes = nil;
        assert(classify() == TPPage);
        ancestor = @"AXWindow";
        assert(classify() == TPUnknown);
        classes = @[ @"FindBar" ];
        if (classify() != TPUnknown) {
            puts("Native find field was treated as a web page");
            return 1;
        }
        kind = @"AXButton";
        assert(classify() == TPUnknown);
        ancestor = @"AXWebArea";
        assert(classify() == TPPage);
        ancestor = @"AXWindow";
        classes = @[ @"OmniboxViewViews" ];
        kind = @"AXComboBox";
        assert(classify() == TPAddress);
        id address = (__bridge id)field;
        assert(event(address) == TPAddress);
        int before = reads;
        assert(event(address) == TPAddress && reads == before);
        assert(focusedRegion(root, address, &controls, 0) == TPUnknown && reads == before);
        AXUIElementRef other = AXUIElementCreateApplication(INT_MAX);
        if (event((__bridge id)other) != TPAddress || reads != before + 1) {
            puts("Expected a single focus read for an already verified control");
            return 1;
        }
        before = reads;
        field = other;
        ancestor = @"AXWebArea";
        assert(event((__bridge id)field) == TPPage && reads > before);
        before = reads;
        assert(event((__bridge id)field) == TPPage && reads == before);
        field = (__bridge AXUIElementRef)address;
        assert(event(address) == TPAddress && reads == before);
        controls.lastEvent -= 4;
        assert(event(address) == TPPage && reads > before);
        ancestor = @"AXWindow";
        assert(classify() == TPAddress && !controls.page && !controls.address);
        assert(event((__bridge id)other) == TPAddress && !controls.address);
        CFRelease(other);
        CFRelease(root);
        CFRelease(field);
        CFRelease(parent);
        puts("Chrome role fixtures: PASS");
    }
}

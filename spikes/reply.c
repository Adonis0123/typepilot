// Exercise the real send path against a local port. No input source changes.
#include "MacIMEKitC.c"
#include <dispatch/dispatch.h>
#include <stdio.h>
#include <unistd.h>

static CFStringRef portName;

static Boolean flatten(TISInputSourceRef source, CFTypeRef *value) {
    *value = CFRetain(CFSTR("probe"));
    return true;
}

static CFMessagePortRef connectProbe(CFAllocatorRef allocator, CFStringRef name, pid_t pid) {
    return CFMessagePortCreateRemote(allocator, portName);
}

static CFDataRef receive(CFMessagePortRef port, SInt32 message, CFDataRef data, void *info) {
    const void *key = CFSTR("tsmInputModeReplyToServerErrorKey");
    SInt32 status = noErr;
    const void *value = CFNumberCreate(NULL, kCFNumberSInt32Type, &status);
    CFDictionaryRef response = CFDictionaryCreate(NULL, &key, &value, 1, NULL, NULL);
    CFDataRef reply = CFPropertyListCreateData(NULL, response, kCFPropertyListBinaryFormat_v1_0, 0, NULL);
    CFRelease(response);
    CFRelease(value);
    return reply;
}

int main(void) {
    portName = CFStringCreateWithFormat(NULL, NULL, CFSTR("app.typepilot.probe.%d"), getpid());
    CFMessagePortRef local = CFMessagePortCreateLocal(NULL, portName, receive, NULL, NULL);
    if (!local)
        return 2;
    CFMessagePortSetDispatchQueue(local, dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0));
    MacIMEPrivateAPI fake = {.createPerProcessRemote = connectProbe, .createFlattenedInputSource = flatten};
    MacIMESelectionOptions options = MacIMEDefaultSelectionOptions();
    __block bool delivered = false;
    CFRunLoopPerformBlock(CFRunLoopGetCurrent(), kCFRunLoopDefaultMode, ^{
        delivered = true;
    });
    MacIMESendResult result = MacIMESendActivationMessage(&fake, NULL, getpid(), &options);
    bool nested = delivered;
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.01, false);
    CFMessagePortInvalidate(local);
    CFRelease(local);
    CFRelease(portName);
    if (result.status != noErr || nested || !delivered) {
        fprintf(stderr, "reply isolation failed: result=%d nested=%d delivered=%d\n",
                (int)result.status, nested, delivered);
        return 1;
    }
    puts("reply isolation: PASS");
}

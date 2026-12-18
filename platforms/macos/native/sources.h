#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>

static NSString *prop(TISInputSourceRef source, CFStringRef key) {
    return (__bridge NSString *)TISGetInputSourceProperty(source, key);
}
static NSDictionary<NSString *, id> *sources(void) {
    NSDictionary *filter = @{
        (__bridge NSString *)
        kTISPropertyInputSourceCategory : (__bridge NSString *)kTISCategoryKeyboardInputSource,
        (__bridge NSString *)kTISPropertyInputSourceIsSelectCapable : @YES
    };
    NSArray *list = CFBridgingRelease(TISCreateInputSourceList((__bridge CFDictionaryRef)filter, false));
    NSMutableDictionary *map = [NSMutableDictionary dictionary];
    for (id item in list) {
        TISInputSourceRef s = (__bridge TISInputSourceRef)item;
        NSString *key = prop(s, kTISPropertyInputSourceID);
        if (key.length)
            map[key] = item;
    }
    return map;
}
static NSString *sourceName(id item) {
    TISInputSourceRef s = (__bridge TISInputSourceRef)item;
    return prop(s, kTISPropertyLocalizedName) ?: prop(s, kTISPropertyInputSourceID);
}

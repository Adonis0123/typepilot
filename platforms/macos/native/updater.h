#import <Cocoa/Cocoa.h>

@interface TPUpdater : NSObject
@property(nonatomic, copy) dispatch_block_t onStateChanged;
- (void)addItemsToMenu:(NSMenu *)menu;
- (NSDictionary *)statusDictionary;
- (BOOL)setAutoCheck:(BOOL)enabled;
- (BOOL)setAutoDownload:(BOOL)enabled;
- (BOOL)triggerCheckForUpdates;
@end

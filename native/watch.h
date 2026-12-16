#import <Cocoa/Cocoa.h>
#import <fcntl.h>
#import <sys/stat.h>

static dispatch_source_t watchPath(NSString *path, unsigned long flags, dispatch_block_t changed) {
    int fd = open(path.fileSystemRepresentation, O_EVTONLY | O_CLOEXEC | O_NOFOLLOW);
    if (fd < 0)
        return nil;
    dispatch_source_t watch =
        dispatch_source_create(DISPATCH_SOURCE_TYPE_VNODE, fd, flags, dispatch_get_main_queue());
    if (!watch) {
        close(fd);
        return nil;
    }
    dispatch_source_set_event_handler(watch, changed);
    dispatch_source_set_cancel_handler(watch, ^{
      close(fd);
    });
    dispatch_resume(watch);
    return watch;
}

// Editors can update the same inode. TypePilot replaces it atomically.
// Only rebind after a replacement, never on a sibling's statistics write.
static dispatch_block_t watchDocument(NSString *directory, NSString *name, dispatch_block_t changed) {
    NSString *path = [directory stringByAppendingPathComponent:name];
    __block dispatch_source_t file = nil;
    BOOL (^attach)(void) = ^BOOL {
      struct stat disk, handle;
      BOOL exists = lstat(path.fileSystemRepresentation, &disk) == 0;
      if (!file && !exists)
          return NO;
      if (file) {
          int fd = (int)dispatch_source_get_handle(file);
          if (exists && !fstat(fd, &handle) && handle.st_dev == disk.st_dev &&
              handle.st_ino == disk.st_ino)
              return NO;
          dispatch_source_cancel(file);
          file = nil;
      }
      if (exists && S_ISREG(disk.st_mode))
          file = watchPath(path, DISPATCH_VNODE_WRITE | DISPATCH_VNODE_EXTEND, changed);
      return YES;
    };
    dispatch_source_t dir =
        watchPath(directory, DISPATCH_VNODE_WRITE | DISPATCH_VNODE_RENAME | DISPATCH_VNODE_DELETE, ^{
          if (attach())
              changed();
        });
    if (!dir)
        return nil;
    attach();
    return ^{
      dispatch_source_cancel(dir);
      if (file)
          dispatch_source_cancel(file);
    };
}

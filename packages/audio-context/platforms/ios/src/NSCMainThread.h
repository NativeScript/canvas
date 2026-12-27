#import <Foundation/Foundation.h>

#ifdef __cplusplus
extern "C" {
#endif

/// Runs `block` on the main thread and waits for it, letting other threads run JS meanwhile: the
/// main thread may be waiting to. Not from -dealloc, which can run inside a garbage collection.
void NSCSyncOnMain(dispatch_block_t block);

#ifdef __cplusplus
}
#endif

#import "NSCMainThread.h"
#import "include/v8.h"

void NSCSyncOnMain(dispatch_block_t block) {
    if ([NSThread isMainThread]) {
        block();
        return;
    }
    v8::Isolate *isolate = v8::Isolate::TryGetCurrent();
    if (!isolate || !v8::Locker::IsLocked(isolate)) {
        dispatch_sync(dispatch_get_main_queue(), block);
        return;
    }
    isolate->Exit();
    {
        v8::Unlocker unlocker(isolate);
        dispatch_sync(dispatch_get_main_queue(), block);
    }
    isolate->Enter();
}

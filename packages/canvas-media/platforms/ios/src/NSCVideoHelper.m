//
//  NSCVideoHelper.m
//  CanvasMedia
//
//  Created by Osei Fortune on 20/05/2025.
//
#import "NSCVideoHelper.h"
#if __has_include(<UniformTypeIdentifiers/UniformTypeIdentifiers.h>)
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#endif
#import "NSCVideoHelper+Internal.h"

// visionOS removed the synchronous -tracksWithMediaType:. Bridge to the async loader.
// Callers below have already run -loadValuesAsynchronouslyForKeys: including @"tracks",
// so the tracks are loaded and this returns immediately. The async completion is
// delivered on a background queue, so the semaphore wait is safe even on the main thread.
static NSArray<AVAssetTrack *> *NSCTracksWithMediaType(AVAsset *asset, AVMediaType mediaType) {
#if TARGET_OS_VISION
    __block NSArray<AVAssetTrack *> *result = nil;
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    [asset loadTracksWithMediaType:mediaType completionHandler:^(NSArray<AVAssetTrack *> * _Nullable tracks, NSError * _Nullable error) {
        result = tracks;
        dispatch_semaphore_signal(sem);
    }];
    dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);
    return result;
#else
    return [asset tracksWithMediaType:mediaType];
#endif
}

@implementation NSCVideoHelper {
    BOOL _canPlayFired;
    BOOL _canPlayThroughFired;
    NSUInteger _frameCheckGeneration;
}

- (instancetype)init {
    _isLoop = NO;
    if (self = [super init]) {
        _controller = [[AVPlayerViewController alloc] init];
        _player = [[AVPlayer alloc] init];
				_inForeground = YES;
        _readyState = NSCPlayerReadyStateHaveNothing;
        _state = NSCPlayerStateIdle;
        _controller.player = _player;
        _pendingSeek = -1;
        _playbackRate = 1;
        [_player addObserver:self forKeyPath:@"timeControlStatus" options:NSKeyValueObservingOptionNew context:nil];
			
        __weak typeof(self) weakSelf = self;
        _suspendListenerId = [[NSNotificationCenter defaultCenter]
                              addObserverForName:UIApplicationDidEnterBackgroundNotification
                              object:nil queue:nil
                              usingBlock:^(NSNotification *note) {
            weakSelf.inForeground = NO;
        }];

        _resumeListenerId = [[NSNotificationCenter defaultCenter]
                             addObserverForName:UIApplicationDidBecomeActiveNotification
                             object:nil queue:nil
                             usingBlock:^(NSNotification *note) {
            weakSelf.inForeground = YES;
        }];
    }
    return self;
}

-(BOOL) loop {
	return _isLoop;
}


- (void)setLoop:(BOOL)loop {
	_isLoop = loop;
}



-(BOOL) isInForeground {
	return _inForeground;
}

- (void)setSrc:(NSString *)src {
    _currentSrc = src;
    _readyState = NSCPlayerReadyStateHaveNothing;
    self.loadedDataFired = NO;
    self.firstFrameReady = NO;
    self.pendingSeek = -1;
    self.didEnd = NO;
    // Invalidates a load still in flight.
    self.asset = nil;

    if (!src) return;

    _canPlayFired = NO;
    _canPlayThroughFired = NO;
    NSURL *url = [src hasPrefix:@"/"] ? [NSURL fileURLWithPath:src] : [NSURL URLWithString:src];
    if (!url) {
        [self _failWithMessage:@"The source is not a valid URL"];
        return;
    }

    if (_playEndNotificationId) {
        [[NSNotificationCenter defaultCenter] removeObserver:_playEndNotificationId];
        _playEndNotificationId = nil;
    }

    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    self.asset = asset;
    NSArray *keys = @[@"duration", @"tracks", @"commonMetadata"];

    __weak typeof(self) weakSelf = self;
    [self.asset loadValuesAsynchronouslyForKeys:keys completionHandler:^{
        dispatch_async(dispatch_get_main_queue(), ^{
            __strong typeof(weakSelf) strongSelf = weakSelf;
            if (!strongSelf || strongSelf.asset != asset) return;

            AVAssetTrack *videoTrack = [NSCTracksWithMediaType(strongSelf.asset, AVMediaTypeVideo) firstObject];
            strongSelf->_videoSize = videoTrack ? videoTrack.naturalSize : CGSizeZero;

            float fps = (videoTrack && videoTrack.nominalFrameRate > 0) ? videoTrack.nominalFrameRate : 30.0f;
            CMTime interval = CMTimeMake(1, (int32_t)fps);

            if (strongSelf.playbackFramesObserver) {
                [strongSelf.player removeTimeObserver:strongSelf.playbackFramesObserver];
                strongSelf.playbackFramesObserver = nil;
            }

            __weak typeof(strongSelf) weakFrameSelf = strongSelf;
            strongSelf.playbackFramesObserver = [strongSelf.player addPeriodicTimeObserverForInterval:interval queue:nil usingBlock:^(CMTime time) {
                __strong typeof(weakFrameSelf) frameSelf = weakFrameSelf;
                if (!frameSelf) return;
                if (frameSelf.state == NSCPlayerStatePlaying) {
                    [frameSelf.listener onVideoFrameCallback];
                }
            }];

            [strongSelf _stopObservingItem];

            AVPlayerItem *item = [AVPlayerItem playerItemWithAsset:strongSelf.asset];

            strongSelf->_currentItem = item;
            item.preferredPeakBitRate = strongSelf->_maxBitrate;

            NSDictionary *outputSettings = @{
                (NSString *)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_32BGRA),
#if !TARGET_OS_SIMULATOR
                (NSString *)kCVPixelBufferIOSurfacePropertiesKey:  @{},
#if !TARGET_OS_VISION && !TARGET_OS_MACCATALYST
                (NSString *)kCVPixelBufferOpenGLESCompatibilityKey: @YES,
#endif
                (NSString *)kCVPixelBufferOpenGLCompatibilityKey: @YES,
#endif
                (NSString *)kCVPixelBufferMetalCompatibilityKey: @YES,
            };

            strongSelf->_assetOutput = [[AVPlayerItemVideoOutput alloc] initWithPixelBufferAttributes:outputSettings];

            [item addObserver:strongSelf forKeyPath:@"status" options:NSKeyValueObservingOptionNew context:nil];
            [item addObserver:strongSelf forKeyPath:@"loadedTimeRanges" options:NSKeyValueObservingOptionNew | NSKeyValueObservingOptionInitial context:nil];
            [item addObserver:strongSelf forKeyPath:@"presentationSize" options:NSKeyValueObservingOptionNew context:nil];

            __weak typeof(strongSelf) weakPlayEndSelf = strongSelf;
            strongSelf->_playEndNotificationId = [[NSNotificationCenter defaultCenter]
                                                 addObserverForName:AVPlayerItemDidPlayToEndTimeNotification
                                                 object:item queue:nil usingBlock:^(NSNotification *note) {
                __strong typeof(weakPlayEndSelf) innerSelf = weakPlayEndSelf;
                if (!innerSelf) return;
                if (innerSelf->_isLoop) {
                    [innerSelf->_player seekToTime:kCMTimeZero];
                    [innerSelf->_player play];
                    innerSelf->_state = NSCPlayerStatePlaying;
                    if ([innerSelf.listener respondsToSelector:@selector(onStateChange:)]) {
                        [innerSelf.listener onStateChange:innerSelf->_state];
                    }
                } else {
                    [innerSelf _stopAtEnd];
                }
            }];
            strongSelf.failedToEndNotificationId = [[NSNotificationCenter defaultCenter]
                                                 addObserverForName:AVPlayerItemFailedToPlayToEndTimeNotification
                                                 object:item queue:nil usingBlock:^(NSNotification *note) {
                NSError *error = note.userInfo[AVPlayerItemFailedToPlayToEndTimeErrorKey];
                [weakPlayEndSelf _failWithMessage:error.localizedDescription];
            }];

            [strongSelf.player replaceCurrentItemWithPlayerItem:item];
            strongSelf.readyState = NSCPlayerReadyStateHaveMetadata;
            [strongSelf performSelectorOnMainThread:@selector(_scheduleFirstFrameCheck) withObject:nil waitUntilDone:NO];
            if (strongSelf.state == NSCPlayerStatePlaying) {
                [strongSelf _startPlayer];
            } else if (strongSelf.autoplay) {
                [strongSelf play];
            }
        });
    }];
}

- (NSString *)src {
    return _currentSrc;
}

- (void)observeValueForKeyPath:(NSString *)keyPath
                      ofObject:(id)object
                        change:(NSDictionary<NSKeyValueChangeKey,id> *)change
                       context:(void *)context {

    if ([keyPath isEqualToString:@"timeControlStatus"]) {
        __weak typeof(self) weakSelf = self;
        dispatch_async(dispatch_get_main_queue(), ^{
            [weakSelf _timeControlStatusChanged];
        });
        return;
    }

    if ([keyPath isEqualToString:@"presentationSize"]) {
        [self _updateVideoSize];
        return;
    }

    if ([keyPath isEqualToString:@"status"]) {
        if (object != self.player.currentItem) return;
        if (self.player.currentItem.status == AVPlayerItemStatusFailed) {
            [self _failWithMessage:self.player.currentItem.error.localizedDescription];
        } else if (self.player.currentItem.status == AVPlayerItemStatusReadyToPlay) {
            [self _updateVideoSize];
            if (self.pendingSeek >= 0) {
                double seconds = self.pendingSeek;
                self.pendingSeek = -1;
                self.currentTime = seconds;
            }
            [self.player.currentItem addOutput:self.assetOutput];
            self.readyState = NSCPlayerReadyStateHaveCurrentData;
            // The output is only attached now, so check again.
            [self _scheduleFirstFrameCheck];
        }
    }
}

/// HLS assets list no tracks.
- (void)_updateVideoSize {
    CGSize size = [NSCTracksWithMediaType(self.asset, AVMediaTypeVideo) firstObject].naturalSize;
    if (CGSizeEqualToSize(size, CGSizeZero)) {
        size = self.currentItem.presentationSize;
    }
    _videoSize = size;
}

- (void)_stopObservingItem {
    if (_failedToEndNotificationId) {
        [[NSNotificationCenter defaultCenter] removeObserver:_failedToEndNotificationId];
        _failedToEndNotificationId = nil;
    }
    for (NSString *keyPath in @[@"status", @"loadedTimeRanges", @"presentationSize"]) {
        @try {
            [_currentItem removeObserver:self forKeyPath:keyPath];
        } @catch (NSException *exception) {}
    }
}

- (void)_timeControlStatusChanged {
    if (self.state != NSCPlayerStatePlaying) return;
    if (self.player.timeControlStatus == AVPlayerTimeControlStatusWaitingToPlayAtSpecifiedRate) {
        if ([self.listener respondsToSelector:@selector(onWaiting)]) {
            [self.listener onWaiting];
        }
    } else if (self.player.timeControlStatus == AVPlayerTimeControlStatusPlaying && !self.waitingForFirstFrame) {
        [self.listener onStateChange:self.state];
    }
}

- (void)_removeTimeObserver {
    if (self.playbackTimeObserver) {
        [self.player removeTimeObserver:self.playbackTimeObserver];
        self.playbackTimeObserver = nil;
    }
}

- (void)_stopAtEnd {
    [self _removeTimeObserver];
    self.state = NSCPlayerStatePaused;
    self.didEnd = YES;
    if ([self.listener respondsToSelector:@selector(onEnded)]) {
        [self.listener onEnded];
    }
}

- (void)_failWithMessage:(NSString *)message {
    __weak typeof(self) weakSelf = self;
    NSString *src = self.currentSrc;
    dispatch_async(dispatch_get_main_queue(), ^{
        __strong typeof(weakSelf) strongSelf = weakSelf;
        if (!strongSelf || strongSelf.currentSrc != src) return;
        [strongSelf _removeTimeObserver];
        [strongSelf.player pause];
        strongSelf.state = NSCPlayerStatePaused;
        strongSelf.frameWaitGeneration++;
        strongSelf.waitingForFirstFrame = NO;
        if ([strongSelf.listener respondsToSelector:@selector(onError:)]) {
            [strongSelf.listener onError:message ?: @"The media could not be played"];
        }
    });
}

- (void)_startPlayer {
    [self.player play];
    if (_playbackRate != 1) {
        self.player.rate = _playbackRate;
    }
}

- (void)setPlaybackRate:(float)playbackRate {
    _playbackRate = playbackRate > 0 ? playbackRate : 1;
    if (self.state == NSCPlayerStatePlaying) {
        self.player.rate = _playbackRate;
    }
}

- (void)setMaxBitrate:(double)maxBitrate {
    _maxBitrate = MAX(0, maxBitrate);
    self.currentItem.preferredPeakBitRate = _maxBitrate;
}

- (void)_scheduleFirstFrameCheck {
   [self _checkForFirstFrameWithAttempts:200 delayMs:50 generation:++_frameCheckGeneration];
}

- (void)_checkForFirstFrameWithAttempts:(int)attemptsRemaining delayMs:(int)delayMs generation:(NSUInteger)generation {
    if (generation != _frameCheckGeneration || self.loadedDataFired || attemptsRemaining <= 0) return;

    if ([self _hasDecodedFrame]) {
        [self _fireLoadedData];
        return;
    }

    __weak typeof(self) weakSelf = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(delayMs * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
        [weakSelf _checkForFirstFrameWithAttempts:attemptsRemaining - 1 delayMs:delayMs generation:generation];
    });
}

/// Non-consuming: `copyPixelBufferForItemTime:` would steal the first frame from whoever draws it.
- (BOOL)_hasDecodedFrame {
    if (self.firstFrameReady) return YES;
    if (!self.assetOutput) return NO;
    if ([self.assetOutput hasNewPixelBufferForItemTime:self.player.currentTime]) {
        self.firstFrameReady = YES;
    }
    return self.firstFrameReady;
}

- (void)_fireLoadedData {
    if (self.loadedDataFired) return;
    self.loadedDataFired = YES;
    dispatch_async(dispatch_get_main_queue(), ^{
        if ([self.listener respondsToSelector:@selector(onLoadedData)]) {
            [self.listener onLoadedData];
        }
    });
}

/// Reports `playing` (resolving `play()`) once a frame is decoded, as on the web. Audio-only
/// reports at once; after ~10 s it reports anyway so `play()` cannot hang.
- (void)_notifyPlayingWhenFrameReady:(int)attemptsRemaining generation:(NSUInteger)generation {
    if (generation != self.frameWaitGeneration) return;
    if (self.state != NSCPlayerStatePlaying) {
        self.waitingForFirstFrame = NO;
        return;
    }
    self.waitingForFirstFrame = YES;

    BOOL audioOnly = self.currentItem != nil && CGSizeEqualToSize(self.videoSize, CGSizeZero);
    if ([self _hasDecodedFrame] || audioOnly || attemptsRemaining <= 0) {
        self.waitingForFirstFrame = NO;
        if (self.firstFrameReady) {
            [self _fireLoadedData];
        }
        [self.listener onStateChange:self.state];
        return;
    }

    __weak typeof(self) weakSelf = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(16 * NSEC_PER_MSEC)), dispatch_get_main_queue(), ^{
        [weakSelf _notifyPlayingWhenFrameReady:attemptsRemaining - 1 generation:generation];
    });
}

- (double)duration {
    if (!_currentItem) return NAN;
    return CMTimeGetSeconds(_currentItem.asset.duration);
}

- (NSString *)canPlayType:(NSString *)type {
    if (!type) return @"";
    NSString *mime = [type lowercaseString];
    NSRange sc = [mime rangeOfString:@";"];
    if (sc.location != NSNotFound) {
        mime = [mime substringToIndex:sc.location];
    }
    mime = [mime stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];

#if __has_include(<UniformTypeIdentifiers/UniformTypeIdentifiers.h>)
    if (@available(iOS 14.0, *)) {
        UTType *utType = [UTType typeWithMIMEType:mime];
        if (utType && ([utType conformsToType:UTTypeVideo] || [utType conformsToType:UTTypeAudiovisualContent])) {
            if ([mime containsString:@"webm"] || [mime containsString:@"vp8"] || [mime containsString:@"vp9"] || [mime containsString:@"ogg"]) return @"maybe";
            return @"probably";
        }
    }
#endif

    if ([mime containsString:@"mp4"] || [mime containsString:@"mpeg"] || [mime containsString:@"h264"] || [mime containsString:@"video/mp4"]) return @"probably";
    if ([mime containsString:@"webm"] || [mime containsString:@"vp8"] || [mime containsString:@"vp9"] || [mime containsString:@"video/webm"]) return @"maybe";
    if ([mime containsString:@"ogg"] || [mime containsString:@"theora"] || [mime containsString:@"video/ogg"]) return @"maybe";
    return @"";
}

- (double)currentTime {
    return CMTimeGetSeconds(self.player.currentTime);
}

- (void)setCurrentTime:(double)currentTime {
    self.didEnd = NO;
    if (self.player.currentItem != _currentItem || _currentItem.status != AVPlayerItemStatusReadyToPlay || self.asset != _currentItem.asset) {
        self.pendingSeek = currentTime;
        return;
    }
    [self.player seekToTime:CMTimeMakeWithSeconds(currentTime, NSEC_PER_MSEC)];
}

- (BOOL)controls {
    return self.controller.showsPlaybackControls;
}

- (void)setControls:(BOOL)controls {
    self.controller.showsPlaybackControls = controls;
}

- (BOOL)muted {
    return self.player.muted;
}

- (void)setMuted:(BOOL)muted {
    self.player.muted = muted;
}

- (BOOL)playsinline {
#if TARGET_OS_TV
    // tvOS AVPlayerViewController is always full screen; there is no inline mode to toggle.
    return NO;
#else
    return !self.controller.entersFullScreenWhenPlaybackBegins;
#endif
}

- (void)setPlaysinline:(BOOL)playsinline {
#if !TARGET_OS_TV
    self.controller.entersFullScreenWhenPlaybackBegins = !playsinline;
#endif
}

- (void)play {
    if (self.state == NSCPlayerStatePlaying) {
        // Autoplay started but has not reported playing yet.
        if (!self.firstFrameReady && !self.waitingForFirstFrame) {
            [self _startWaitingForFrame];
        }
        return;
    }
    if (self.didEnd) {
        self.currentTime = 0;
    }
    [self addTimeObserver];
    self.state = NSCPlayerStatePlaying;
    [self _startPlayer];
    [self _startWaitingForFrame];
}

/// Deferred a turn, like the web's queued `play()` resolution, so an immediate `pause()` wins.
- (void)_startWaitingForFrame {
    NSUInteger generation = ++self.frameWaitGeneration;
    self.waitingForFirstFrame = YES;
    __weak typeof(self) weakSelf = self;
    dispatch_async(dispatch_get_main_queue(), ^{
        [weakSelf _notifyPlayingWhenFrameReady:600 generation:generation];
    });
}

- (void)addTimeObserver {
    [self _removeTimeObserver];
    CMTime interval = CMTimeMake(1, 4);
    __weak typeof(self) weakSelf = self;
    self.playbackTimeObserver = [self.player addPeriodicTimeObserverForInterval:interval queue:nil usingBlock:^(CMTime time) {
        if (weakSelf.state == NSCPlayerStatePlaying) {
            [weakSelf.listener onTimeUpdate:CMTimeGetSeconds(time)];
        }
    }];
}

- (void)pause {
    if (self.state != NSCPlayerStatePlaying) return;
    if (self.playbackTimeObserver) {
        [self.player removeTimeObserver:self.playbackTimeObserver];
        self.playbackTimeObserver = nil;
    }
    [self.player pause];
    self.state = NSCPlayerStatePaused;
    [self.listener onStateChange:self.state];
}

- (void)dealloc {
    if (self.state == NSCPlayerStatePlaying) {
        [self.player pause];
        self.state = NSCPlayerStateStopped;
        [self.listener onStateChange:self.state];
    }

    if (self.playbackTimeObserver) {
        [self.player removeTimeObserver:self.playbackTimeObserver];
        self.playbackTimeObserver = nil;
    }
    if (self.playbackFramesObserver) {
        [self.player removeTimeObserver:self.playbackFramesObserver];
        self.playbackFramesObserver = nil;
    }
    [self _stopObservingItem];
    @try {
        [_player removeObserver:self forKeyPath:@"timeControlStatus"];
    } @catch (NSException *exception) {}

    if (_playEndNotificationId) {
        [[NSNotificationCenter defaultCenter] removeObserver:_playEndNotificationId];
    }

    if (_resumeListenerId) {
        [[NSNotificationCenter defaultCenter] removeObserver:_resumeListenerId];
    }

    if (_suspendListenerId) {
        [[NSNotificationCenter defaultCenter] removeObserver:_suspendListenerId];
    }
}

- (void)load {
    __weak typeof(self) weakSelf = self;
    dispatch_async(dispatch_get_main_queue(), ^{
        __strong typeof(weakSelf) strongSelf = weakSelf;
        if (!strongSelf) return;
        @try {
            [strongSelf pause];

            if (strongSelf.playbackTimeObserver) {
                [strongSelf.player removeTimeObserver:strongSelf.playbackTimeObserver];
                strongSelf.playbackTimeObserver = nil;
            }

            if (strongSelf.playbackFramesObserver) {
                [strongSelf.player removeTimeObserver:strongSelf.playbackFramesObserver];
                strongSelf.playbackFramesObserver = nil;
            }

            if (strongSelf->_playEndNotificationId) {
                [[NSNotificationCenter defaultCenter] removeObserver:strongSelf->_playEndNotificationId];
                strongSelf->_playEndNotificationId = nil;
            }

            [strongSelf _stopObservingItem];

            if (strongSelf.assetOutput) {
                [strongSelf.assetOutput setDelegate:nil queue:NULL];
            }

            [strongSelf.player replaceCurrentItemWithPlayerItem:nil];

            strongSelf.loadedDataFired = NO;

            if (strongSelf.currentSrc && strongSelf.currentSrc.length > 0) {
                NSString *src = [strongSelf.currentSrc copy];
                strongSelf.currentSrc = nil;
                [strongSelf setSrc:src];
            }
        } @catch (NSException *ex) {
            NSLog(@"NSCVideoHelper load() error: %@", ex);
        }
    });
}

@end

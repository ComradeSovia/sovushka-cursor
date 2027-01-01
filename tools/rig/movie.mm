// Offline encoder only. Consume exactly N BGRA or length-prefixed PNG frames on stdin.
#import <AVFoundation/AVFoundation.h>
#import <CoreVideo/CoreVideo.h>
#import <ImageIO/ImageIO.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>

// The browser proof passes lossless frames over a length-prefixed pipe.
// Only the export tool uses ImageIO. It is not linked into the companion.
static bool readFrame(uint8_t *base, size_t stride, int width, int height, bool png) {
    if (!png) {
        for (int j = 0; j < height; ++j)
            if (fread(base + j * stride, 4, width, stdin) != (size_t)width)
                return false;
        return true;
    }
    uint32_t length = 0;
    if (fread(&length, 4, 1, stdin) != 1 || !length || length > 32 * 1024 * 1024)
        return false;
    NSMutableData *data = [NSMutableData dataWithLength:length];
    if (fread(data.mutableBytes, 1, length, stdin) != length)
        return false;
    CGImageSourceRef src = CGImageSourceCreateWithData((__bridge CFDataRef)data, nullptr);
    if (!src)
        return false;
    CGImageRef frame = CGImageSourceCreateImageAtIndex(src, 0, nullptr);
    CFRelease(src);
    if (!frame)
        return false;
    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx =
        CGBitmapContextCreate(base, width, height, 8, stride, cs,
                              (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little);
    const bool match =
        ctx && CGImageGetWidth(frame) == (size_t)width && CGImageGetHeight(frame) == (size_t)height;
    if (match)
        CGContextDrawImage(ctx, CGRectMake(0, 0, width, height), frame);
    if (ctx)
        CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
    CGImageRelease(frame);
    return match;
}

static int encode(NSURL *url, int width, int height, int rate, int count) {
    bool png = getenv("OWL_PNG_STREAM") != nullptr;
    NSError *error = nil;
    AVAssetWriter *writer = [[AVAssetWriter alloc] initWithURL:url fileType:AVFileTypeMPEG4 error:&error];
    if (!writer) {
        NSLog(@"%@", error);
        return 1;
    }
    NSDictionary *options = @{
        AVVideoCodecKey : AVVideoCodecTypeH264,
        AVVideoWidthKey : @(width),
        AVVideoHeightKey : @(height),
        AVVideoCompressionPropertiesKey : @{
            AVVideoAverageBitRateKey : @5400000,
            AVVideoExpectedSourceFrameRateKey : @(rate),
            AVVideoMaxKeyFrameIntervalKey : @(rate * 2),
            AVVideoProfileLevelKey : AVVideoProfileLevelH264HighAutoLevel
        }
    };
    AVAssetWriterInput *input = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo
                                                                   outputSettings:options];
    input.expectsMediaDataInRealTime = NO;
    NSDictionary *attributes = @{
        (id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_32BGRA),
        (id)kCVPixelBufferWidthKey : @(width),
        (id)kCVPixelBufferHeightKey : @(height),
        (id)kCVPixelBufferIOSurfacePropertiesKey : @{}
    };
    AVAssetWriterInputPixelBufferAdaptor *bridge = [AVAssetWriterInputPixelBufferAdaptor
        assetWriterInputPixelBufferAdaptorWithAssetWriterInput:input
                                   sourcePixelBufferAttributes:attributes];
    if (![writer canAddInput:input])
        return 2;
    [writer addInput:input];
    if (![writer startWriting]) {
        NSLog(@"%@", writer.error);
        return 3;
    }
    [writer startSessionAtSourceTime:kCMTimeZero];
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    dispatch_queue_t q = dispatch_queue_create("local.sovia.movie", DISPATCH_QUEUE_SERIAL);
    __block int index = 0;
    __block BOOL stopped = NO;
    [input
        requestMediaDataWhenReadyOnQueue:q
                              usingBlock:^{
                                  while (!stopped && input.readyForMoreMediaData) {
                                      @autoreleasepool {
                                          if (index >= count) {
                                              stopped = YES;
                                              [input markAsFinished];
                                              [writer endSessionAtSourceTime:CMTimeMake(count, rate)];
                                              [writer finishWritingWithCompletionHandler:^{
                                                  dispatch_semaphore_signal(done);
                                              }];
                                              return;
                                          }
                                          CVPixelBufferRef buffer = NULL;
                                          if (CVPixelBufferPoolCreatePixelBuffer(NULL, bridge.pixelBufferPool,
                                                                                 &buffer) != kCVReturnSuccess)
                                              abort();
                                          CVPixelBufferLockBaseAddress(buffer, 0);
                                          size_t stride = CVPixelBufferGetBytesPerRow(buffer);
                                          uint8_t *base = (uint8_t *)CVPixelBufferGetBaseAddress(buffer);
                                          if (!readFrame(base, stride, width, height, png)) {
                                              CVPixelBufferUnlockBaseAddress(buffer, 0);
                                              CVPixelBufferRelease(buffer);
                                              stopped = YES;
                                              [writer cancelWriting];
                                              dispatch_semaphore_signal(done);
                                              return;
                                          }
                                          CVPixelBufferUnlockBaseAddress(buffer, 0);
                                          BOOL ok = [bridge appendPixelBuffer:buffer
                                                         withPresentationTime:CMTimeMake(index, rate)];
                                          CVPixelBufferRelease(buffer);
                                          if (!ok) {
                                              stopped = YES;
                                              [writer cancelWriting];
                                              dispatch_semaphore_signal(done);
                                              return;
                                          }
                                          ++index;
                                      }
                                  }
                                  if (!stopped && writer.status == AVAssetWriterStatusFailed) {
                                      stopped = YES;
                                      dispatch_semaphore_signal(done);
                                  }
                              }];
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 1200LL * NSEC_PER_SEC)))
        return 4;
    if (index != count || writer.status != AVAssetWriterStatusCompleted) {
        NSLog(@"Failed at %d: %@", index, writer.error);
        return 5;
    }
    return 0;
}

static int verify(NSURL *url, int width, int height, int rate, int count) {
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    NSArray<AVAssetTrack *> *tracks = [asset tracksWithMediaType:AVMediaTypeVideo];
    if (tracks.count != 1 || [asset tracksWithMediaType:AVMediaTypeAudio].count)
        return 6;
    AVAssetTrack *track = tracks.firstObject;
    if (track.naturalSize.width != width || track.naturalSize.height != height ||
        fabs(CMTimeGetSeconds(asset.duration) - (double)count / rate) > .001)
        return 7;
    NSError *error = nil;
    AVAssetReader *reader = [AVAssetReader assetReaderWithAsset:asset error:&error];
    AVAssetReaderTrackOutput *out = [AVAssetReaderTrackOutput
        assetReaderTrackOutputWithTrack:track
                         outputSettings:@{
                             (id)kCVPixelBufferPixelFormatTypeKey : @(kCVPixelFormatType_32BGRA)
                         }];
    [reader addOutput:out];
    if (![reader startReading])
        return 8;
    int actual = 0;
    for (;;) {
        CMSampleBufferRef frame = [out copyNextSampleBuffer];
        if (!frame)
            break;
        const CMTime stamp = CMSampleBufferGetPresentationTimeStamp(frame);
        const bool ok =
            CMSampleBufferGetImageBuffer(frame) && CMTimeCompare(stamp, CMTimeMake(actual, rate)) == 0;
        CFRelease(frame);
        if (!ok)
            return 9;
        ++actual;
    }
    printf("Movie: %d frames, %d fps, %.2f seconds, %dx%d\n", actual, rate, CMTimeGetSeconds(asset.duration),
           width, height);
    return actual == count && reader.status == AVAssetReaderStatusCompleted ? 0 : 10;
}
int main(int argc, char **argv) {
    @autoreleasepool {
        const bool readOnly = argc > 1 && strcmp(argv[1], "--verify") == 0;
        if (readOnly) {
            --argc;
            ++argv;
        }
        if (argc != 5 && argc != 6)
            return 11;
        NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[1]]];
        int w = atoi(argv[2]), rate = atoi(argv[3]), n = atoi(argv[4]);
        int h = argc == 6 ? atoi(argv[5]) : w;
        if (w <= 0 || h <= 0 || rate <= 0 || n <= 0)
            return 12;
        if (readOnly)
            return verify(url, w, h, rate, n);
        int status = encode(url, w, h, rate, n);
        if (status)
            return status;
        return verify(url, w, h, rate, n);
    }
}

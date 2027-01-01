#import <Metal/Metal.h>
#import "rig_config.h"

typedef struct {
    float camera[4], state[4], rows[OWL_JOINT_COUNT * 12];
} Pose;

extern Pose pose_for(double);
extern const uint8_t *envelope_mesh(void);
extern size_t envelope_length(void);
static NSString *resource(NSString *file) {
    NSString *path = [NSBundle.mainBundle.resourcePath stringByAppendingPathComponent:file];
    if ([NSFileManager.defaultManager fileExistsAtPath:path])
        return path;
    NSString *bin = NSProcessInfo.processInfo.arguments.firstObject.stringByDeletingLastPathComponent;
    return [[bin stringByAppendingPathComponent:@"../../art/runtime/assets"] stringByAppendingPathComponent:file];
}

// All input, AppKit, and renderer calls stay on the main thread. ARC retains
// GPU resources and the layer. Each command buffer retains its encoded inputs
// through completion, including the depth texture across a resize.
typedef struct {
    float spin[4], placement[4], state[4], form[4];
} Ball;

@interface Renderer : NSObject
@property(nonatomic, strong) CAMetalLayer *layer, *orb;
@property(nonatomic) Ball ball;
@property(nonatomic) BOOL lightBall;
@property(nonatomic) BOOL evening;
@property(nonatomic) CGFloat marbleRadius;
// Optional timing for the process-local fixture. No readback in live rendering.
@property(nonatomic) BOOL measure;
@property(nonatomic) double acquisition;
@property(nonatomic, copy) NSString *capture;
- (BOOL)draw:(Pose)pose;
- (void)resize:(double)width scale:(double)scale;
@end

@implementation Renderer {
    id<MTLDevice> device;
    id<MTLCommandQueue> queue;
    id<MTLBuffer> mesh, envelope;
    id<MTLTexture> depth, albedo, offline, floorMap, sampleBall;
    id<MTLDepthStencilState> test;
    id<MTLRenderPipelineState> pipeline, caster, shade, lacquer;
    MTLRenderPassDescriptor *pass, *floorPass, *ballPass;
    BOOL check;
}

- (id<MTLTexture>)textureNamed:(NSString *)name {
    NSURL *url = [NSURL fileURLWithPath:resource(name)];
    CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
    if (!src)
        return nil;
    CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, NULL);
    CFRelease(src);
    if (!img)
        return nil;
    size_t w = CGImageGetWidth(img);
    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx =
        CGBitmapContextCreate(NULL, w, w, 8, w * 4, cs, (CGBitmapInfo)kCGImageAlphaNoneSkipLast);
    CGColorSpaceRelease(cs);
    if (!ctx) {
        CGImageRelease(img);
        return nil;
    }
    CGContextDrawImage(ctx, CGRectMake(0, 0, w, w), img);
    CGImageRelease(img);
    MTLTextureDescriptor *d =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm
                                                           width:w
                                                          height:w
                                                       mipmapped:YES];
    d.usage = MTLTextureUsageShaderRead;
    // Let Metal choose CPU-visible storage for this GPU. Intel and AMD
    // textures need managed storage even on Macs with integrated graphics.
    id<MTLTexture> map = [device newTextureWithDescriptor:d];
    if (map) {
        [map replaceRegion:MTLRegionMake2D(0, 0, w, w)
               mipmapLevel:0
                 withBytes:CGBitmapContextGetData(ctx)
               bytesPerRow:w * 4];
        id<MTLCommandBuffer> command = [queue commandBuffer];
        id<MTLBlitCommandEncoder> blit = [command blitCommandEncoder];
        [blit generateMipmapsForTexture:map];
        [blit endEncoding];
        [command commit];
    }
    CGContextRelease(ctx);
    return map;
}

- (instancetype)init {
    if (!(self = [super init]))
        return nil;
    check = getenv("OWL_CHECK") != NULL;
    device = MTLCreateSystemDefaultDevice();
    if (!device)
        return nil;
    queue = [device newCommandQueue];
    NSError *error = nil;
    NSString *src = [NSString stringWithContentsOfFile:resource(@"owl.metal")
                                              encoding:NSUTF8StringEncoding
                                                 error:&error];
    if (!src)
        return nil;
    id<MTLLibrary> lib = [device newLibraryWithSource:src options:nil error:&error];
    if (!lib) {
        NSLog(@"Shader: %@", error);
        return nil;
    }
    MTLRenderPipelineDescriptor *desc = [MTLRenderPipelineDescriptor new];
    desc.vertexFunction = [lib newFunctionWithName:@"transform"];
    desc.fragmentFunction = [lib newFunctionWithName:@"paint"];
    desc.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm;
    desc.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    pipeline = [device newRenderPipelineStateWithDescriptor:desc error:&error];
    desc.vertexFunction = [lib newFunctionWithName:@"rectangle"];
    desc.fragmentFunction = [lib newFunctionWithName:@"penumbra"];
    shade = [device newRenderPipelineStateWithDescriptor:desc error:&error];
    desc.depthAttachmentPixelFormat = MTLPixelFormatInvalid;
    desc.fragmentFunction = [lib newFunctionWithName:@"lacquer"];
    lacquer = [device newRenderPipelineStateWithDescriptor:desc error:&error];
    desc.vertexFunction = [lib newFunctionWithName:@"transform"];
    desc.fragmentFunction = [lib newFunctionWithName:@"silhouette"];
    MTLRenderPipelineColorAttachmentDescriptor *mask = desc.colorAttachments[0];
    mask.pixelFormat = MTLPixelFormatR8Unorm;
    mask.blendingEnabled = YES;
    mask.rgbBlendOperation = MTLBlendOperationMax;
    mask.sourceRGBBlendFactor = mask.destinationRGBBlendFactor = MTLBlendFactorOne;
    caster = [device newRenderPipelineStateWithDescriptor:desc error:&error];
    if (!pipeline || !caster || !shade || !lacquer) {
        NSLog(@"Pipeline: %@", error);
        return nil;
    }
    NSData *bytes = [NSData dataWithContentsOfFile:resource(@"owl.bin")
                                           options:NSDataReadingMappedIfSafe
                                             error:&error];
    if (bytes.length != OWL_VERTICES * 32 + OWL_INDICES * 2)
        return nil;
    mesh = [device newBufferWithBytes:bytes.bytes length:bytes.length options:MTLResourceStorageModeShared];
    envelope = [device newBufferWithBytes:envelope_mesh()
                                   length:envelope_length()
                                  options:MTLResourceStorageModeShared];
    MTLDepthStencilDescriptor *ds = [MTLDepthStencilDescriptor new];
    ds.depthCompareFunction = MTLCompareFunctionLess;
    ds.depthWriteEnabled = YES;
    test = [device newDepthStencilStateWithDescriptor:ds];
    _layer = [CAMetalLayer layer];
    _layer.device = device;
    _layer.opaque = NO;
    _layer.pixelFormat = MTLPixelFormatBGRA8Unorm;
    // A click can preempt a pose submitted just before vblank. Two slots
    // stall nextDrawable while both are presented. Keep a third slot for
    // that burst without adding a frame queue or changing the display clock.
    _layer.maximumDrawableCount = 3;
    _orb = [CAMetalLayer layer];
    _orb.device = device;
    _orb.opaque = NO;
    _orb.pixelFormat = MTLPixelFormatBGRA8Unorm;
    _orb.maximumDrawableCount = 3;
    pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0);
    floorPass = [pass copy];
    ballPass = [pass copy];
    pass.depthAttachment.storeAction = MTLStoreActionStore;
    pass.depthAttachment.loadAction = MTLLoadActionClear;
    pass.depthAttachment.clearDepth = 1;
    if (!mesh || !queue || !test)
        return nil;
    albedo = [self textureNamed:@"small.jpg"];
    if (!albedo)
        return nil;
    return self;
}

- (void)resize:(double)width scale:(double)scale {
    int n = MIN(1536, ceil(width * MIN(3., MAX(2., scale * 1.5))));
    double r = _marbleRadius > 0 ? _marbleRadius : fmin(20.5, fmax(5.6, 3.15 + .063 * width / 1.5));
    int q = ceil(5.4 * r * MIN(3., MAX(2., scale * 1.5)));
    if (depth.width == n && _orb.drawableSize.width == q)
        return;
    if (n > 504 && albedo.width < 2048)
        albedo = [self textureNamed:@"plumage.jpg"] ?: albedo;
    if (n < 408 && albedo.width > 1024)
        albedo = [self textureNamed:@"small.jpg"] ?: albedo;
    _layer.drawableSize = CGSizeMake(n, n);
    MTLTextureDescriptor *d =
        [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatDepth32Float
                                                           width:n
                                                          height:n
                                                       mipmapped:NO];
    d.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
    d.storageMode = MTLStorageModePrivate;
    depth = [device newTextureWithDescriptor:d];
    pass.depthAttachment.texture = depth;
    d.pixelFormat = MTLPixelFormatR8Unorm;
    d.width = d.height = MIN(160, MAX(72, (n + 2) / 3));
    floorMap = [device newTextureWithDescriptor:d];
    floorPass.colorAttachments[0].texture = floorMap;
    _orb.drawableSize = CGSizeMake(q, q);
    if (check) {
        MTLTextureDescriptor *readback =
            [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm
                                                               width:n
                                                              height:n
                                                           mipmapped:NO];
        readback.usage = MTLTextureUsageRenderTarget;
        offline = [device newTextureWithDescriptor:readback];
        readback.width = readback.height = q;
        sampleBall = [device newTextureWithDescriptor:readback];
    }
}

// Readback is only for the offscreen smoke test. Never read a live desktop.
- (void)saveTexture:(id<MTLTexture>)texture path:(NSString *)path {
    int n = (int)texture.width;
    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, n, n, 8, n * 4, cs,
                                             kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
    [texture getBytes:CGBitmapContextGetData(ctx)
          bytesPerRow:n * 4
           fromRegion:MTLRegionMake2D(0, 0, n, n)
          mipmapLevel:0];
    CGImageRef snap = CGBitmapContextCreateImage(ctx);
    NSURL *url = [NSURL fileURLWithPath:path];
    CGImageDestinationRef out =
        CGImageDestinationCreateWithURL((__bridge CFURLRef)url, CFSTR("public.png"), 1, NULL);
    CGImageDestinationAddImage(out, snap, NULL);
    if (!CGImageDestinationFinalize(out))
        abort();
    CFRelease(out);
    CGImageRelease(snap);
    CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
}

- (void)geometry:(id<MTLRenderCommandEncoder>)encoder pose:(const Pose *)pose ground:(int)ground {
    [encoder setVertexBuffer:mesh offset:0 atIndex:0];
    [encoder setVertexBytes:pose length:sizeof(Pose) atIndex:1];
    [encoder setVertexBytes:&ground length:sizeof(ground) atIndex:2];
    [encoder drawIndexedPrimitives:MTLPrimitiveTypeTriangle
                        indexCount:(pose->state[1] > 0 ? OWL_INDICES : OWL_BODY_INDICES)
                         indexType:MTLIndexTypeUInt16
                       indexBuffer:mesh
                 indexBufferOffset:OWL_VERTICES * 32];
    if (envelope && ((int)pose->state[1] & 768)) {
        [encoder setVertexBuffer:envelope offset:0 atIndex:0];
        [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:envelope.length / 32];
    }
}

- (BOOL)draw:(Pose)pose {
    double started = _measure ? CACurrentMediaTime() : 0.;
    id<CAMetalDrawable> drawable = check ? nil : [_layer nextDrawable];
    if (!check && !drawable)
        return NO;
    id<CAMetalDrawable> highlight = check || !_lightBall ? nil : [_orb nextDrawable];
    if (_measure)
        _acquisition = CACurrentMediaTime() - started;
    if (!check && _lightBall && !highlight)
        return NO;
    id<MTLCommandBuffer> command = [queue commandBuffer];
    id<MTLRenderCommandEncoder> encoder = [command renderCommandEncoderWithDescriptor:floorPass];
    [encoder setRenderPipelineState:caster];
    [self geometry:encoder pose:&pose ground:1];
    [encoder endEncoding];

    pass.colorAttachments[0].texture = check ? offline : drawable.texture;
    encoder = [command renderCommandEncoderWithDescriptor:pass];
    [encoder setRenderPipelineState:shade];
    float light[4] = {pose.camera[2], fmaxf(.14f, .917f - fmaxf(0, pose.state[0]) * 3.34f), _evening, 0};
    [encoder setFragmentTexture:floorMap atIndex:0];
    [encoder setFragmentBytes:light length:sizeof(light) atIndex:0];
    [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    [encoder setRenderPipelineState:pipeline];
    [encoder setDepthStencilState:test];
    [encoder setFragmentTexture:albedo atIndex:0];
    [self geometry:encoder pose:&pose ground:0];
    [encoder endEncoding];
    if (_lightBall) {
        ballPass.colorAttachments[0].texture = check ? sampleBall : highlight.texture;
        encoder = [command renderCommandEncoderWithDescriptor:ballPass];
        [encoder setRenderPipelineState:lacquer];
        [encoder setFragmentTexture:depth atIndex:0];
        [encoder setFragmentBytes:&_ball length:sizeof(Ball) atIndex:0];
        [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
        [encoder endEncoding];
    }
    if (!check) {
        [command presentDrawable:drawable];
        if (highlight)
            [command presentDrawable:highlight];
    } else if (_capture && offline.storageMode == MTLStorageModeManaged) {
        // Only the offscreen fixture reads these textures back on the CPU.
        id<MTLBlitCommandEncoder> blit = [command blitCommandEncoder];
        [blit synchronizeResource:offline];
        if (_lightBall)
            [blit synchronizeResource:sampleBall];
        [blit endEncoding];
    }
    [command commit];
    if (check) {
        [command waitUntilCompleted];
        if (command.error) {
            NSLog(@"Metal error: %@", command.error);
            abort();
        }
        if (_capture) {
            [self saveTexture:offline path:_capture];
            if (_lightBall)
                [self saveTexture:sampleBall path:@"work/ball-readback.png"];
        }
    }
    pass.colorAttachments[0].texture = nil;
    ballPass.colorAttachments[0].texture = nil;
    return YES;
}
@end

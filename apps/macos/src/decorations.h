// The RGBA glyph sheet and the fixed layer pool are created once on AppKit's
// main thread. The Rust track is immutable for the lifetime of the process.
typedef struct __attribute__((packed)) {
    uint8_t icon, opacity;
    int16_t x, y;
    uint16_t width, height;
    int16_t angle;
} Spark;
_Static_assert(sizeof(Spark) == 12, "Invalid particle track layout");
extern const Spark *sparks(int);

static id loadArtwork(NSString *name) {
    NSURL *path = [NSURL fileURLWithPath:resource(name)];
    CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)path, NULL);
    if (!src)
        return nil;
    NSDictionary *flags = @{(__bridge NSString *)kCGImageSourceShouldCacheImmediately : @YES};
    CGImageRef image = CGImageSourceCreateImageAtIndex(src, 0, (__bridge CFDictionaryRef)flags);
    CFRelease(src);
    return CFBridgingRelease(image);
}

@interface Decorations : NSObject
@property(nonatomic) BOOL showDot, showEffects, realBall, concealGoal, readingEntrance;
@property(nonatomic) CGFloat marbleRadius;
@property(nonatomic, readonly) CALayer *marker;
- (instancetype)initIn:(CALayer *)root hotspot:(CALayer *)hotspot;
- (void)moveBallX:(CGFloat)x y:(CGFloat)y squash:(CGFloat)k liquid:(const float *)shape;
- (void)update:(int)index
          size:(CGFloat)points
        center:(CGPoint)center
       pointer:(CGPoint)pointer
         guide:(CGFloat)guide
         pulse:(CGFloat)pulse
         trail:(CGFloat)trail;
@end

@implementation Decorations {
    CALayer *pool[12], *body, *touch, *waypoint, *ack;
    id images[32];
    int previous;
    CGFloat lastSize, lastRadius, lastTrail, lastGuide, lastPulse;
}
- (instancetype)initIn:(CALayer *)root hotspot:(CALayer *)hotspot {
    if (!(self = [super init]))
        return nil;
    NSURL *path = [NSURL fileURLWithPath:resource(@"effects.png")];
    CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)path, NULL);
    if (!src)
        return nil;
    NSDictionary *flags = @{(__bridge NSString *)kCGImageSourceShouldCacheImmediately : @YES};
    CGImageRef sheet = CGImageSourceCreateImageAtIndex(src, 0, (__bridge CFDictionaryRef)flags);
    CFRelease(src);
    if (!sheet)
        return nil;
    for (int i = 0; i < 32; i++) {
        CGImageRef glyph =
            CGImageCreateWithImageInRect(sheet, CGRectMake((i % 8) * 96, (i / 8) * 96, 96, 96));
        images[i] = CFBridgingRelease(glyph);
    }
    CGImageRelease(sheet);
    previous = -1;
    body = [CALayer layer];
    touch = [CALayer layer];
    body.anchorPoint = touch.anchorPoint = CGPointZero;
    body.bounds = touch.bounds = CGRectMake(0, 0, 1, 1);
    [root addSublayer:body];
    // The marker is in a second, bounded window. The two positions can
    // be several screens apart without a full-screen alpha surface.
    [hotspot addSublayer:touch];
    waypoint = [CALayer layer];
    waypoint.contents = images[28];
    [touch addSublayer:waypoint];
    ack = [CALayer layer];
    ack.contents = images[11];
    [touch addSublayer:ack];
    lastGuide = lastPulse = -1;
    for (int i = 0; i < 12; i++) {
        pool[i] = [CALayer layer];
        pool[i].hidden = YES;
    }
    _marker = [CALayer layer];
    _marker.contents = loadArtwork(@"ball.png");
    _marker.minificationFilter = kCAFilterTrilinear;
    _marker.zPosition = 2;
    [touch addSublayer:_marker];
    return self;
}
- (void)moveBallX:(CGFloat)x y:(CGFloat)y squash:(CGFloat)k liquid:(const float *)shape {
    CGPoint pos = CGPointMake(x, -y);
    if (!CGPointEqualToPoint(_marker.position, pos))
        _marker.position = pos;
    k = _realBall ? 0 : k * .52;
    CGFloat w = _realBall ? 1 : 1 + shape[3];
    CGFloat a = _realBall ? 0 : shape[0], b = _realBall ? 0 : -shape[1];
    CGAffineTransform form = CGAffineTransformMake(w * (1 + k + a), w * b, w * b, w * (1 - k - a), 0, 0);
    if (!CGAffineTransformEqualToTransform(_marker.affineTransform, form))
        _marker.affineTransform = form;
}
- (void)update:(int)index
          size:(CGFloat)points
        center:(CGPoint)center
       pointer:(CGPoint)pointer
         guide:(CGFloat)guide
         pulse:(CGFloat)pulse
         trail:(CGFloat)trail {
    if (!CGPointEqualToPoint(body.position, center))
        body.position = center;
    if (!CGPointEqualToPoint(touch.position, pointer))
        touch.position = pointer;
    if (points != lastSize || _marbleRadius != lastRadius) {
        lastRadius = _marbleRadius;
        lastGuide = -1;
        CGFloat r = _marbleRadius > 0 ? _marbleRadius : fmin(20.5, fmax(5.6, 3.15 + .063 * points));
        CGFloat diameter = 5.4 * r;
        waypoint.position = ack.position = CGPointMake(0, -.81649658093 * r);
        _marker.bounds = CGRectMake(0, 0, diameter, diameter);
        _marker.position = CGPointZero;
    }
    if (!_showEffects || (_concealGoal && !_readingEntrance)) {
        index = -2;
        guide = pulse = 0;
    }
    if (!_showDot)
        guide = 0;
    if (guide != lastGuide || points != lastSize) {
        CGFloat radius = _marker.bounds.size.width * (1.81 / 2.7) * (.80 + .20 * guide);
        waypoint.bounds = CGRectMake(0, 0, radius, radius * .57735026919);
        waypoint.opacity = .68 * guide;
        lastGuide = guide;
    }
    if (pulse != lastPulse || points != lastSize) {
        CGFloat radius = fmax(33., points * .59) * (1. - .78 * pulse * pulse);
        ack.bounds = CGRectMake(0, 0, radius, radius * .57735026919);
        ack.opacity = pulse;
        lastPulse = pulse;
    }
    if (index == previous && points == lastSize && fabs(trail - lastTrail) < .04)
        return;
    lastTrail = trail;
    previous = index;
    lastSize = points;
    const Spark *sample = index < 0 ? NULL : sparks(index);
    for (int i = 0; i < 12; i++) {
        CALayer *node = pool[i];
        if (!sample || !sample[i].opacity) {
            if (!node.hidden)
                node.hidden = YES;
            continue;
        }
        Spark p = sample[i];
        CALayer *anchor = p.icon & 32 ? touch : body;
        if (node.superlayer != anchor) {
            if (anchor == touch)
                [anchor insertSublayer:node below:_marker];
            else
                [anchor addSublayer:node];
        }
        node.hidden = NO;
        node.contents = images[p.icon & 31];
        CGFloat unit = points * .001;
        CGFloat px = p.x * unit, py = p.y * unit, angle = p.angle * .001, width = p.width * unit;
        if (trail && anchor == body) {
            // Compress only the horizontal trail direction. Airborne snow
            // keeps its vertical displacement and is not spun around the boots.
            CGFloat right = cos(trail), down = sin(trail) * .57735026919;
            py += px * down;
            px *= right;
            if (p.icon == 21) {
                width *= hypot(right, down);
                angle += atan2(down, right);
            }
        }
        node.bounds = CGRectMake(0, 0, width, p.height * unit);
        node.position = CGPointMake(px, -py);
        node.opacity = p.opacity / 255.f;
        node.affineTransform = CGAffineTransformMakeRotation(-angle);
    }
}
@end

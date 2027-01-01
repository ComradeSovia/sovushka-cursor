// A bounded, independent playfield. Its clock and renderer are owned by the
// Settings window on the main thread. No cursor grabs or synthesized events.
typedef struct {
    Output output;
    Pose pose;
    double delay, height, ball;
} PlayFrame;
extern void play_event(int, double, double, double);
extern PlayFrame play_frame(double, double, double, int, int);
_Static_assert(sizeof(PlayFrame) == 1944, "Unexpected playfield ABI");

@interface OwlPlayfield : NSView
@end
@implementation OwlPlayfield
- (BOOL)mouseDownCanMoveWindow {
    return NO;
}
@end

@interface OwlScene : NSView
@property(nonatomic) double height, diameter;
@property(nonatomic) BOOL showBall, orders, effects;
@property(nonatomic) BOOL reactions, stories;
@property(nonatomic, readonly) BOOL playing;
@property(nonatomic, copy) void (^playChanged)(BOOL);
- (void)preview:(NSButton *)sender;
- (void)stop;
- (void)refresh;
- (void)forward:(NSEvent *)event;
@end

@implementation OwlScene {
    NSImage *owlArt, *orbArt;
    NSButton *startButton, *nextButton, *speedButton;
    NSTextField *hint;
    OwlPlayfield *field;
    Renderer *gpu;
    Decorations *sparkles;
    CALayer *actor;
    id base, expressions;
    NSTimer *clock;
    BOOL slow, grabbed;
    double nextPaint;
}
- (NSButton *)action:(NSString *)title x:(CGFloat)x width:(CGFloat)w tag:(NSInteger)tag {
    NSButton *b = [NSButton buttonWithTitle:title target:self action:@selector(preview:)];
    b.frame = NSMakeRect(x, 523, w, 31);
    b.font = [NSFont systemFontOfSize:12 weight:NSFontWeightSemibold];
    b.tag = tag;
    [self addSubview:b];
    return b;
}
- (instancetype)initWithFrame:(NSRect)frame {
    if ((self = [super initWithFrame:frame])) {
        owlArt = [[NSImage alloc] initWithContentsOfFile:resource(@"perch.png")];
        orbArt = [[NSImage alloc] initWithContentsOfFile:resource(@"ball.png")];
        [self setAccessibilityLabel:@"Character and ball preview"];
        startButton = [self action:@"Test" x:14 width:66 tag:1];
        nextButton = [self action:@"Next pose" x:85 width:93 tag:2];
        speedButton = [self action:@"0.5×" x:183 width:67 tag:3];
        startButton.toolTip = @"Test mouse clicks, dragging and scrolling here.";
        nextButton.toolTip = @"Show the next expression and pose.";
        speedButton.toolTip = @"Switch between half and normal speed in the preview.";
        slow = YES;
        _reactions = _stories = YES;
        hint = [NSTextField labelWithString:@"Actual size"];
        hint.frame = NSMakeRect(6, 486, 252, 24);
        hint.font = [NSFont systemFontOfSize:12 weight:NSFontWeightMedium];
        hint.textColor = NSColor.secondaryLabelColor;
        hint.alignment = NSTextAlignmentCenter;
        [self addSubview:hint];
    }
    return self;
}
- (BOOL)isFlipped {
    return YES;
}
- (BOOL)mouseDownCanMoveWindow {
    return NO;
}
- (void)drawRect:(NSRect)dirty {
    [NSColor.controlBackgroundColor setFill];
    NSRectFill(self.bounds);
    [NSColor.separatorColor setFill];
    NSRectFillUsingOperation(NSMakeRect(NSWidth(self.bounds) - .5, 0, .5, NSHeight(self.bounds)),
                             NSCompositingOperationSourceOver);
    NSMutableParagraphStyle *center = [NSMutableParagraphStyle new];
    center.alignment = NSTextAlignmentCenter;
    [@"Mouse Preview" drawInRect:NSMakeRect(0, 64, NSWidth(self.bounds), 24) withAttributes:@{
        NSFontAttributeName: [NSFont systemFontOfSize:14 weight:NSFontWeightSemibold],
        NSForegroundColorAttributeName: NSColor.secondaryLabelColor,
        NSParagraphStyleAttributeName: center
    }];
    if (_playing)
        return;
    CGFloat w = NSWidth(self.bounds), h = NSHeight(self.bounds);
    CGFloat scale = fmin(1., fmin(224. / _height, 212. / (_height * .69 + (_showBall ? _diameter : 0))));
    CGFloat points = scale * _height, diameter = scale * _diameter;
    CGFloat foot = h * .49 + points * .44;
    CGFloat x = w * .5 - (_showBall ? .135 * points + diameter * .16 : 0);
    NSGraphicsContext.currentContext.imageInterpolation = NSImageInterpolationHigh;
    [owlArt drawInRect:NSMakeRect(x - .75 * points, foot - 1.189 * points, 1.5 * points, 1.5 * points)
              fromRect:NSZeroRect
             operation:NSCompositingOperationSourceOver
              fraction:1
        respectFlipped:YES
                 hints:nil];
    if (_showBall) {
        CGFloat cx = x + .293 * points + diameter * .54 + 4.;
        CGFloat cy = foot - diameter * .37 + .014 * points;
        [orbArt drawInRect:NSMakeRect(cx - 1.35 * diameter, cy - 1.35 * diameter, 2.7 * diameter,
                                      2.7 * diameter)
                  fromRect:NSZeroRect
                 operation:NSCompositingOperationSourceOver
                  fraction:1
            respectFlipped:YES
                     hints:nil];
    }
}
- (void)arm:(double)delay {
    [clock invalidate];
    clock = nil;
    if (!_playing || delay < 0)
        return;
    __weak OwlScene *weak = self;
    clock = [NSTimer timerWithTimeInterval:MAX(.001, delay)
                                   repeats:NO
                                     block:^(NSTimer *t) {
                                         [weak paintScene];
                                     }];
    [NSRunLoop.mainRunLoop addTimer:clock forMode:NSRunLoopCommonModes];
}
- (void)paintScene {
    if (!_playing)
        return;
    double t = now();
    play_event(-4, _reactions, _stories, t);
    PlayFrame f = play_frame(t, _height, _diameter, _orders, _showBall);
    Output p = f.output;
    CGFloat h = f.height, d = f.ball;
    CGPoint center = CGPointMake(p.x + .75 * h, 480 + p.y + .75 * h);
    CGPoint hit = CGPointMake(p.goal_x, 480 + p.goal_y);
    CGPoint hot = CGPointMake(p.hot_x, 480 + p.hot_y);
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    sparkles.showDot = _showBall;
    sparkles.showEffects = _effects;
    sparkles.marbleRadius = d * .5;
    actor.opacity = p.opacity;
    actor.position = center;
    if (gpu) {
        actor.bounds = CGRectMake(0, 0, 1.5 * h, 1.5 * h);
        gpu.marbleRadius = d * .5;
        [gpu resize:h * 1.5 scale:self.window.backingScaleFactor];
        gpu.lightBall = _showBall;
        gpu.orb.hidden = !_showBall;
        gpu.orb.bounds = CGRectMake(0, 0, 2.7 * d, 2.7 * d);
        gpu.orb.position = CGPointMake(hot.x + p.ball_x, hot.y - p.ball_y);
        Ball u = {{p.spin[0], p.spin[1], p.spin[2], p.spin[3]},
                  {(hot.x + p.ball_x - center.x) / h, (center.y - hot.y + p.ball_y) / h, d * .5 / h, 5.4},
                  {5.4 / MAX(1., gpu.orb.drawableSize.width), _effects ? p.guide : 0, p.squash, 1},
                  {p.form[0], p.form[1], p.form[2], p.form[3]}};
        gpu.ball = u;
        [gpu draw:f.pose];
    } else {
        BOOL act = p.frame >= 180;
        int cell = act ? p.frame - 180 : p.frame, rows = act ? 12 : 15;
        actor.contents = act ? expressions : base;
        actor.bounds = CGRectMake(0, 0, h * (act ? 1.5 : 118. / 96.), h * (act ? 1.5 : 124. / 96.));
        actor.contentsRect =
            CGRectMake((cell % 12) / 12., (rows - 1 - cell / 12) / (CGFloat)rows, 1. / 12., 1. / rows);
    }
    sparkles.marker.hidden = gpu != nil || !_showBall;
    [sparkles update:p.effect size:h center:center pointer:hit guide:p.guide pulse:p.pulse trail:p.trail];
    [sparkles moveBallX:p.ball_x + hot.x - hit.x y:p.ball_y + hit.y - hot.y squash:p.squash liquid:p.form];
    [CATransaction commit];
    nextPaint = t + 1. / 60.;
    [self arm:f.delay];
}
- (void)refresh {
    if (!_playing) {
        double scale = fmin(
            1., fmin(224. / MAX(1., _height), 212. / MAX(1., _height * .69 + (_showBall ? _diameter : 0))));
        hint.stringValue =
            scale >= 1 ? @"Actual size" : [NSString stringWithFormat:@"Preview at %.0f%%", scale * 100];
        self.needsDisplay = YES;
    } else {
        hint.stringValue = _orders ? @"Click to move · Drag or scroll" : @"Move · Click · Drag · Scroll";
        [self arm:0.001];
    }
}
- (void)preview:(NSButton *)sender {
    if (sender == startButton && _playing) {
        [self stop];
        return;
    }
    if (sender == speedButton) {
        slow = !slow;
        sender.title = slow ? @"0.5×" : @"1×";
        if (!_playing)
            return;
    }
    if (!_playing) {
        _playing = YES;
        field = [[OwlPlayfield alloc] initWithFrame:NSMakeRect(0, 94, 264, 386)];
        field.wantsLayer = YES;
        field.layer.masksToBounds = YES;
        [self addSubview:field];
        gpu = getenv("OWL_ATLAS") ? nil : [Renderer new];
        actor = gpu ? gpu.layer : [CALayer layer];
        if (!gpu) {
            base = loadArtwork(@"96.png");
            expressions = loadArtwork(@"acting.png");
        }
        [field.layer addSublayer:actor];
        sparkles = [[Decorations alloc] initIn:field.layer hotspot:field.layer];
        sparkles.realBall = gpu != nil;
        if (gpu)
            [field.layer addSublayer:gpu.orb];
        startButton.title = @"Stop";
        self.needsDisplay = YES;
        if (_playChanged)
            _playChanged(YES);
    }
    play_event(-2, slow, 0, now());
    if (sender == nextButton)
        play_event(-3, 0, 0, now());
    [self refresh];
    [self paintScene];
}
- (void)stop {
    if (!_playing)
        return;
    _playing = grabbed = NO;
    [clock invalidate];
    clock = nil;
    play_event(-1, 0, 0, now());
    [field removeFromSuperview];
    field = nil;
    gpu = nil;
    actor = nil;
    sparkles = nil;
    base = nil;
    expressions = nil;
    startButton.title = @"Test";
    [self refresh];
    if (_playChanged)
        _playChanged(NO);
}
- (void)forward:(NSEvent *)event {
    if (!_playing)
        return;
    NSPoint pos = [self convertPoint:event.locationInWindow fromView:nil];
    if (!grabbed && !NSPointInRect(pos, field.frame))
        return;
    int k = 0;
    switch (event.type) {
    case NSEventTypeMouseMoved:
    case NSEventTypeLeftMouseDragged:
        break;
    case NSEventTypeLeftMouseDown:
        k = 1;
        grabbed = YES;
        break;
    case NSEventTypeLeftMouseUp:
        k = 2;
        grabbed = NO;
        break;
    case NSEventTypeRightMouseDown:
        k = 3;
        break;
    case NSEventTypeOtherMouseDown:
        if (event.buttonNumber != 2)
            return;
        k = 10;
        break;
    case NSEventTypeOtherMouseUp:
        if (event.buttonNumber != 2)
            return;
        k = 11;
        break;
    case NSEventTypeScrollWheel: {
        double dx = event.scrollingDeltaX, dy = event.scrollingDeltaY;
        if (dx == 0 && dy == 0)
            return;
        k = (fabs(dx) > fabs(dy) ? dx : dy) > 0 ? 4 : 7;
        break;
    }
    default:
        return;
    }
    double t = now();
    play_event(k, pos.x, pos.y, t);
    if (k == 0 && t < nextPaint) {
        if (!clock || clock.fireDate.timeIntervalSinceNow > nextPaint - t + .001)
            [self arm:nextPaint - t];
    } else
        [self paintScene];
}
@end

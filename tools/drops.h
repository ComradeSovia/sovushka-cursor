// Offscreen study. Both sizes use the actual Metal fragment and the Rust
// control path. No screenshots, system pointer changes or desktop input.
@interface Owl (DropFixture)
- (void)dropFixture:(BOOL)movie;
@end

static void centered(NSString *text, CGFloat x, CGFloat y, CGFloat px, unsigned color, NSFontWeight weight) {
    NSFont *font = [NSFont systemFontOfSize:px weight:weight];
    CGFloat width = [text sizeWithAttributes:@{NSFontAttributeName : font}].width;
    label(text, x - width * .5, y, px, color, weight);
}
static void drawDrop(NSImage *image, CGFloat x, CGFloat y, CGFloat diameter) {
    CGFloat width = diameter * 2.7;
    [image drawInRect:NSMakeRect(x - width * .5, y - width * .5, width, width)];
}
static void snowStage(CGContextRef context, NSDictionary *copy, BOOL movie) {
    NSGradient *sky = [[NSGradient alloc] initWithStartingColor:ink(0xe4f1fc) endingColor:ink(0xcadfee)];
    [sky drawInRect:NSMakeRect(0, 0, 800, 450) angle:-82];
    [NSGraphicsContext saveGraphicsState];
    NSRectClip(NSMakeRect(0, 0, 800, 346));
    NSBezierPath *path = [NSBezierPath bezierPath];
    path.lineWidth = .85;
    for (int j = -7; j < 14; j++) {
        for (int d = -1; d <= 1; d += 2) {
            double x = j * 76.;
            [path moveToPoint:NSMakePoint(x, 0)];
            [path lineToPoint:NSMakePoint(x + d * 640, 369.504)];
        }
    }
    [[NSColor colorWithWhite:1 alpha:.35] setStroke];
    [path stroke];
    [NSGraphicsContext restoreGraphicsState];
    NSImage *badge = [[NSImage alloc] initWithContentsOfFile:@"art/runtime/icons/128.png"];
    [badge drawInRect:NSMakeRect(28, 368, 54, 54)];
    label(copy[@"title"], 97, 396, 21, 0x263e58, NSFontWeightBold);
    label(movie ? copy[@"subtitle"] : copy[@"overview"], 98, 369, 14, 0x476988, NSFontWeightMedium);
    fill(NSMakeRect(628, 383, 143, 32), [NSColor colorWithWhite:1 alpha:.65], 16);
    centered(movie ? copy[@"speed"] : copy[@"stamp"], 699, 390, 13, 0x40617b, NSFontWeightSemibold);
}
@implementation Owl (DropFixture)
- (void)dropFixture:(BOOL)movie {
    checking = YES;
    size = 217;
    ballSize = 48;
    reset_motion();
    ball_diameter(ballSize);
    renderer = [Renderer new];
    renderer.marbleRadius = ballSize * .5;
    checkWindow(renderer != nil, @"No Metal device");
    [renderer resize:1.5 * size scale:2.];
    renderer.capture = @"work/typing/drop-owl.png";
    decor = [[Decorations alloc] initIn:[CALayer layer] hotspot:[CALayer layer]];
    decor.showDot = YES;
    NSData *dictionary = [NSData dataWithContentsOfFile:@"tools/drops.en.json"];
    NSDictionary *copy = [NSJSONSerialization JSONObjectWithData:dictionary options:0 error:NULL];
    NSArray *kinds = copy[@"kinds"];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, 1600, 900, 8, 6400, space,
                                             kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(space);
    CGContextScaleCTM(ctx, 2, 2);
    int order[] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0};
    int steps = movie ? 420 : 6;
    double t = 1.;
    NSPoint pos = NSMakePoint(137, 106);
    for (int i = 0; i < steps; i++)
        @autoreleasepool {
            int index = movie ? i / 35 : i;
            int kind = order[index];
            if (!movie || i % 35 == 0) {
                input_event(5, pos.x, pos.y, t);
                cursor_shape(kind, t);
            }
            t += movie ? .4 / 25. : .42;
            Output p = sample_frame(t, size, 0, 0, 800, 450);
            checkWindow(fabs(p.hot_x - pos.x) + fabs(p.hot_y - pos.y) < 1e-5, @"Pointer drifted");
            [self prepareBall:p];
            checkWindow([renderer draw:pose_for(t)], @"Drop preview failed");
            NSImage *owl = [[NSImage alloc] initWithContentsOfFile:renderer.capture];
            NSImage *ball = [[NSImage alloc] initWithContentsOfFile:@"work/ball-readback.png"];
            checkWindow(owl && ball, @"Preview textures missing");
            [NSGraphicsContext saveGraphicsState];
            NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx
                                                                                       flipped:NO];
            if (movie || !i) {
                snowStage(ctx, copy, movie);
                [owl drawInRect:NSMakeRect(p.x, p.y, size * 1.5, size * 1.5)];
                drawDrop(ball, p.hot_x, p.hot_y, ballSize);
            }
            if (movie) {
                fill(NSMakeRect(396, 63, 360, 269), [NSColor colorWithWhite:1 alpha:.61], 28);
                centered(copy[@"zoom"], 576, 290, 13, 0x61778e, NSFontWeightMedium);
                drawDrop(ball, 576, 204, 104);
                centered(kinds[kind], 576, 84, 20, 0x263e58, NSFontWeightSemibold);
                fill(NSMakeRect(36, 20, 728, 3), [NSColor colorWithWhite:1 alpha:.55], 1.5);
                fill(NSMakeRect(36, 20, (i + 1) / 420. * 728, 3), ink(0xd9684c), 1.5);
            } else {
                CGFloat x = 414 + (i % 3) * 139, y = i < 3 ? 270 : 116;
                fill(NSMakeRect(x - 64, y - 67, 128, 139), [NSColor colorWithWhite:1 alpha:.66], 21);
                drawDrop(ball, x, y + 18, 57);
                centered(kinds[kind], x, y - 52, 14, 0x34506b, NSFontWeightSemibold);
            }
            [NSGraphicsContext restoreGraphicsState];
            if (!movie && i == steps - 1)
                snapshot(ctx, @"reports/liquid.png");
            if (movie)
                checkWindow(fwrite(CGBitmapContextGetData(ctx), 1, 1600 * 900 * 4, stdout) == 1600 * 900 * 4,
                            @"Frame pipe failed");
        }
    CGContextRelease(ctx);
}
@end

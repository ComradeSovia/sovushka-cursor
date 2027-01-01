// Offscreen Metal, with the same rig, IK and marble as the live companion.
// No window capture or input monitoring. Each frame is read back for export.
@interface Owl (PlayFixture)
- (void)playFixture;
@end
@implementation Owl (PlayFixture)
- (void)playFixture {
    checking = YES;
    size = 175;
    ballSize = 25;
    reset_motion();
    ball_diameter(ballSize);
    renderer = [Renderer new];
    renderer.marbleRadius = ballSize * .5;
    checkWindow(renderer != nil, @"No Metal device");
    [renderer resize:1.5 * size scale:2.];
    renderer.capture = @"work/typing/drag.png";
    decor = [[Decorations alloc] initIn:[CALayer layer] hotspot:[CALayer layer]];
    decor.showDot = YES;
    NSData *dictionary = [NSData dataWithContentsOfFile:@"tools/playback.en.json"];
    NSDictionary *copy = [NSJSONSerialization JSONObjectWithData:dictionary options:0 error:NULL];
    NSImage *badge = [[NSImage alloc] initWithContentsOfFile:@"art/runtime/icons/128.png"];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, 1600, 900, 8, 6400, space,
                                             kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(space);
    CGContextScaleCTM(ctx, 2, 2);
    NSGradient *sky = [[NSGradient alloc] initWithStartingColor:ink(0xe4f1fc) endingColor:ink(0xc9dfee)];
    NSPoint pos = NSMakePoint(218, 128);
    double dt = .65 / 25.;
    double t = 1.;
    input_event(5, pos.x, pos.y, t);
    for (int i = 0; i < 525; i++)
        @autoreleasepool {
            t += dt;
            if (i == 21)
                input_event(1, pos.x, pos.y, t);
            if (i >= 24 && i < 178) {
                double f = (i - 24.) / 153.;
                double theta = 2 * M_PI * f;
                pos.x = 218 + 186 * (1 - cos(theta)) + 164 * (f * f * (3 - 2 * f));
                pos.y = 128 + 56 * sin(theta) + 29 * sin(theta * 2);
                input_event(0, pos.x, pos.y, t);
            }
            if (i == 178)
                input_event(2, pos.x, pos.y, t);
            if (i >= 208 && i <= 298 && (i - 208) % 15 == 0)
                input_event(4, pos.x, pos.y, t);
            if (i == 366)
                t += 19.80 - (366. - 298.) * dt;
            if (i == 467) {
                pos.x += 8;
                input_event(0, pos.x, pos.y, t);
            }
            Output p = sample_frame(t, size, 0, 0, 800, 450);
            if (i >= 30 && i < 178)
                checkWindow(p.clip == 7, @"Grip lost");
            if (i >= 214 && i <= 298)
                checkWindow(p.clip == 12 && p.advance, @"Slow wheel stalled");
            if (i == 465)
                checkWindow(p.next < 0, @"Sleeper did not settle");
            checkWindow(fabs(p.hot_x - pos.x) + fabs(p.hot_y - pos.y) < 1e-5, @"Pointer drifted");
            [self prepareBall:p];
            checkWindow([renderer draw:pose_for(t)], @"Metal preview failed");
            NSImage *owl = [[NSImage alloc] initWithContentsOfFile:renderer.capture];
            NSImage *ball = [[NSImage alloc] initWithContentsOfFile:@"work/ball-readback.png"];
            checkWindow(owl && ball, @"Preview textures missing");
            [NSGraphicsContext saveGraphicsState];
            NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx
                                                                                       flipped:NO];
            [sky drawInRect:NSMakeRect(0, 0, 800, 450) angle:-82];
            [NSGraphicsContext saveGraphicsState];
            NSRectClip(NSMakeRect(0, 0, 800, 348));
            NSBezierPath *path = [NSBezierPath bezierPath];
            path.lineWidth = .85;
            for (int j = -7; j < 14; j++) {
                for (int d = -1; d <= 1; d += 2) {
                    double a = j * 76.;
                    [path moveToPoint:NSMakePoint(a, 0)];
                    [path lineToPoint:NSMakePoint(a + d * 640, 369.504)];
                }
            }
            [[NSColor colorWithWhite:1 alpha:.34] setStroke];
            [path stroke];
            [NSGraphicsContext restoreGraphicsState];
            NSString *title = i < 208   ? copy[@"drag"]
                              : i < 366 ? copy[@"spin"]
                              : i < 467 ? copy[@"night"]
                                        : copy[@"hello"];
            NSString *caption = i < 178   ? copy[@"pull"]
                                : i < 208 ? copy[@"brake"]
                                : i < 311 ? copy[@"wheel"]
                                : i < 366 ? copy[@"rise"]
                                : i < 467 ? copy[@"rest"]
                                          : copy[@"wake"];
            [badge drawInRect:NSMakeRect(25, 368, 56, 56)];
            label(title, 96, 396, 21, 0x263f5a, NSFontWeightBold);
            label(caption, 97, 372, 14, 0x486684, NSFontWeightRegular);
            fill(NSMakeRect(627, 381, 139, 32), [NSColor colorWithWhite:1 alpha:.6], 16);
            label(copy[@"rate"], 645, 389, 13, 0x40617b, NSFontWeightSemibold);
            [owl drawInRect:NSMakeRect(p.x, p.y, size * 1.5, size * 1.5)
                   fromRect:NSZeroRect
                  operation:NSCompositingOperationSourceOver
                   fraction:p.opacity];
            CGFloat d = 5.4 * p.radius;
            [ball drawInRect:NSMakeRect(p.hot_x + p.ball_x - d * .5, p.hot_y - p.ball_y - d * .5, d, d)];
            fill(NSMakeRect(36, 20, 728, 3), [NSColor colorWithWhite:1 alpha:.55], 1.5);
            fill(NSMakeRect(36, 20, (i + 1) / 525. * 728, 3), ink(0xd9684c), 1.5);
            [NSGraphicsContext restoreGraphicsState];
            if (i == 48 || i == 92 || i == 125 || i == 169 || i == 183 || i == 220 || i == 273 || i == 323 ||
                i == 394 || i == 434 || i == 465 || i == 483 || i == 518)
                snapshot(ctx, [NSString stringWithFormat:@"work/typing/play-%03d.png", i]);
            checkWindow(fwrite(CGBitmapContextGetData(ctx), 1, 1600 * 900 * 4, stdout) == 1600 * 900 * 4,
                        @"Frame pipe failed");
        }
    CGContextRelease(ctx);
}
@end

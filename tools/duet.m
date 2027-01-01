// The Metal half uses the live Settings rig. The other half reads the
// premultiplied software layers from the Rust Windows example. This tool
// draws only newly generated imagery, never the active desktop.
#import "../apps/macos/src/mac.m"

static CGContextRef canvas(int w, int h) {
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, w, h, 8, w * 4, space,
                                             kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    CGColorSpaceRelease(space);
    return ctx;
}
static void composite(CGContextRef into, CGContextRef source, CGRect frame) {
    CGImageRef image = CGBitmapContextCreateImage(source);
    CGContextDrawImage(into, frame, image);
    CGImageRelease(image);
}
@implementation Renderer (Proof)
- (void)drawProof:(CGContextRef)ctx
           center:(CGPoint)center
          pointer:(CGPoint)goal
           height:(double)h
             ball:(double)d {
    for (int i = 0; i < 2; i++) {
        id<MTLTexture> tex = i ? sampleBall : offline;
        int n = (int)tex.width;
        checkWindow(n > 0, @"Expected an offscreen drawable");
        CGContextRef image = canvas(n, n);
        [tex getBytes:CGBitmapContextGetData(image)
            bytesPerRow:n * 4
             fromRegion:MTLRegionMake2D(0, 0, n, n)
            mipmapLevel:0];
        CGFloat w = i ? d * 2.7 : h * 1.5;
        CGPoint origin = i ? goal : center;
        composite(ctx, image, CGRectMake(origin.x - w * .5, origin.y - w * .5, w, w));
        CGContextRelease(image);
    }
}
@end

static void label(NSString *text, CGFloat x, CGFloat y, CGFloat px, unsigned color, BOOL serif) {
    NSFont *font = serif ? [NSFont fontWithName:@"Georgia-BoldItalic" size:px]
                         : [NSFont systemFontOfSize:px weight:NSFontWeightSemibold];
    [text drawAtPoint:NSMakePoint(x, y)
        withAttributes:@{NSFontAttributeName : font, NSForegroundColorAttributeName : inkColor(color)}];
}
static void pill(CGFloat x, CGFloat y, CGFloat w, CGFloat h, NSColor *fill) {
    [fill setFill];
    [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(x, y, w, h) xRadius:h * .5 yRadius:h * .5] fill];
}
static void star(CGFloat x, CGFloat y, CGFloat r, NSColor *color) {
    NSBezierPath *path = [NSBezierPath bezierPath];
    for (int i = 0; i < 8; i++) {
        CGFloat a = i * M_PI / 4, t = i % 2 ? r * .27 : r;
        NSPoint p = NSMakePoint(x + t * cos(a) * .74, y + t * sin(a));
        if (!i)
            [path moveToPoint:p];
        else
            [path lineToPoint:p];
    }
    [path closePath];
    [color setFill];
    [path fill];
}
static void sky(int i) {
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *transform = [NSAffineTransform transform];
    [transform translateXBy:i * 720 yBy:0];
    [transform concat];
    NSRect rect = NSMakeRect(0, 0, 720, 900);
    [NSBezierPath clipRect:rect];
    NSGradient *g = [[NSGradient alloc] initWithStartingColor:inkColor(i ? 0x20243f : 0xbad9f5)
                                                  endingColor:inkColor(i ? 0x6a739c : 0xf5faff)];
    [g drawInRect:rect angle:-90];
    for (int layer = 0; layer < 3; layer++) {
        NSBezierPath *hill = [NSBezierPath bezierPath];
        [hill moveToPoint:NSZeroPoint];
        for (int p = -1; p < 16; p++) {
            double x = p * 54.;
            double far =
                414 - 58 * layer + 43 * sin(p * .73 + layer + 3 * i) + 28 * sin(p * 1.72 + 3 * layer);
            [hill lineToPoint:NSMakePoint(x, far)];
        }
        [hill lineToPoint:NSMakePoint(740, 0)];
        [hill closePath];
        NSColor *color = inkColor(i ? 0x252948 : 0x9bbdd9);
        [[color colorWithAlphaComponent:.15 + layer * .105] setFill];
        [hill fill];
    }
    NSBezierPath *ground = [NSBezierPath bezierPath];
    [ground moveToPoint:NSZeroPoint];
    [ground lineToPoint:NSMakePoint(0, 341)];
    [ground curveToPoint:NSMakePoint(720, 329)
           controlPoint1:NSMakePoint(261, 384)
           controlPoint2:NSMakePoint(428, 279)];
    [ground lineToPoint:NSMakePoint(720, 0)];
    [ground closePath];
    [inkColor(i ? 0x363b5d : 0xf2f9ff) setFill];
    [ground fill];
    for (int j = 0; j < 68; j++) {
        double x = (j * 237 + 89 * i) % 724, y = 160 + (j * 113 + 53 * j * j + 22 * i) % 731;
        if (y > 780 || (x > 143 && x < 556 && y < 675))
            continue;
        NSColor *snow = [inkColor(i ? 0xb8c4ff : 0xffffff) colorWithAlphaComponent:.6];
        if (j % 6 == 0)
            star(x, y, 6 + j % 7, snow);
        else
            pill(x, y, 2 + j % 4, 2 + j % 4, snow);
    }
    unsigned blue = i ? 0xe4eaff : 0x2d506e;
    label(i ? @"Windows" : @"macOS", 58, 798, 45, blue, YES);
    label(i ? @"x64   /   Software 3D" : @"Apple silicon   /   Metal", 60, 768, 19, blue, NO);
    star(642, 829, 18, inkColor(i ? 0xf8d490 : 0xfff8de));
    star(616, 807, 8, inkColor(i ? 0xf8d490 : 0xfff8de));
    [NSGraphicsContext restoreGraphicsState];
}
static void footer(int row, CGFloat f, int count) {
    NSArray *titles = @[
        @"Three kicks!", @"What a ride", @"Almost got it", @"Five more minutes", @"Oh, hello!",
        @"Special delivery", @"Lights out"
    ];
    NSArray *captions = @[
        @"A proud little wink after three quick kicks.",
        @"A long drag ends with a deep breath and a crooked smile.",
        @"Pull the ball away twice. Watch her ears before she pounces.",
        @"A sleepy eye rub, a tiny pout, then all is forgiven.",
        @"She spots you and gives a shy little wave.",
        @"A gust catches the letter. Two hops and it is safely tucked away.",
        @"The mailbag becomes a pillow. She hugs the ball and falls asleep."
    ];
    [inkColor(0xfffaf1) setFill];
    NSRectFill(NSMakeRect(0, 0, 1440, 161));
    for (int j = 0; j < 48; j++) {
        NSBezierPath *stripe = [NSBezierPath bezierPath];
        CGFloat x = j * 30;
        [stripe moveToPoint:NSMakePoint(x, 151)];
        [stripe lineToPoint:NSMakePoint(x + 15, 151)];
        [stripe lineToPoint:NSMakePoint(x + 22, 161)];
        [stripe lineToPoint:NSMakePoint(x + 7, 161)];
        [stripe closePath];
        [inkColor(j % 2 ? 0x8db0ce : 0xe98773) setFill];
        [stripe fill];
    }
    pill(56, 58, 66, 50, inkColor(0xd3523b));
    label([NSString stringWithFormat:@"%02d", row + 1], 72, 66, 26, 0xffffff, NO);
    label(titles[row], 152, 76, 41, 0x44332f, YES);
    label(captions[row], 154, 38, 21, 0x695a54, NO);
    label(@"Sovushka   /   0.5×", 1155, 82, 24, 0x604c45, NO);
    for (int k = 0; k < count; k++) {
        pill(1158 + k * 33, 54, 26, 8, inkColor(k < row ? 0xcc4a39 : 0xe6d9cd));
        if (k == row)
            pill(1158 + k * 33, 54, MAX(7., 26 * f), 8, inkColor(0xcc4a39));
    }
}
static void savePNG(CGContextRef ctx, NSString *path) {
    NSURL *url = [NSURL fileURLWithPath:path];
    CGImageDestinationRef out =
        CGImageDestinationCreateWithURL((__bridge CFURLRef)url, CFSTR("public.png"), 1, NULL);
    CGImageRef im = CGBitmapContextCreateImage(ctx);
    CGImageDestinationAddImage(out, im, NULL);
    checkWindow(CGImageDestinationFinalize(out), @"Could not write side-by-side proof");
    CFRelease(out);
    CGImageRelease(im);
}
static const int still[] = {62, 94, 50, 59, 61, 73, 170};

// Pixel-for-unit proof. Both backends get the same clock, ground target,
// diameter and lighting. No screen captures or scaled character cutouts.
static void sizeSheet(Renderer *render) {
    const int heights[] = {32, 48, 64, 96, 139};
    const int diameters[] = {8, 14, 16, 18, 19};
    const int columns[] = {58, 148, 262, 414, 597};
    NSArray *acts = @[
        @"01   Proud", @"02   Whew", @"03   Pounce", @"04   Sleepy", @"05   Hello", @"06   Air mail",
        @"07   Lights out"
    ];
    CGContextRef ctx = canvas(1440, 1572), win = canvas(256, 256);
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
    [inkColor(0xfffaf1) setFill];
    NSRectFill(NSMakeRect(0, 0, 1440, 1572));
    for (int side = 0; side < 2; side++) {
        int x = 720 * side;
        label(side ? @"Windows" : @"macOS", x + 32, 1501, 38, 0x3f3433, YES);
        label(side ? @"Software 3D    /    1×" : @"Metal    /    1×", x + 483, 1508, 17, 0x695651, NO);
        for (int col = 0; col < 5; col++)
            label([NSString stringWithFormat:@"%d px", heights[col]], x + columns[col] - 24, 1447, 17,
                  0x415879, NO);
    }
    for (int row = 0; row < 7; row++) {
        int base = (6 - row) * 204;
        BOOL dark = row % 2;
        [inkColor(dark ? 0x282e4c : 0xe5f2fd) setFill];
        NSRectFill(NSMakeRect(0, base, 1440, 204));
        for (int side = 0; side < 2; side++)
            label(acts[row], side * 720 + 24, base + 166, 14, dark ? 0xbbcdeb : 0x476483, NO);
        for (int col = 0; col < 5; col++)
            @autoreleasepool {
                double h = heights[col], d = diameters[col];
                play_event(-1, 0, 0, 0);
                play_event(-2, 1, 0, 0);
                play_frame(0, h, d, 0, 1);
                if (row < 6)
                    for (int j = 0; j <= row; j++)
                        play_event(-3, 0, 0, 0);
                PlayFrame f = {0};
                for (int i = 0; i <= still[row]; i++)
                    f = play_frame((row == 6 ? 38.86 : 0.) + i / 25., h, d, 0, 1);
                checkWindow(fread(CGBitmapContextGetData(win), 4, 256 * 256, stdin) == 256 * 256,
                            @"Missing size proof");
                Output p = f.output;
                NSPoint center = NSMakePoint(columns[col], base + 99);
                double dx = p.hot_x + p.ball_x - p.x - .75 * h, dy = p.hot_y - p.ball_y - p.y - .75 * h;
                NSPoint hot = NSMakePoint(center.x + dx, center.y + dy);
                render.evening = dark;
                render.marbleRadius = d * .5;
                render.lightBall = YES;
                [render resize:h * 1.5 scale:1.];
                Ball ball = {{p.spin[0], p.spin[1], p.spin[2], p.spin[3]},
                             {dx / h, -dy / h, d * .5 / h, 5.4},
                             {5.4 / render.orb.drawableSize.width, 0, p.squash, 1},
                             {p.form[0], p.form[1], p.form[2], p.form[3]}};
                render.ball = ball;
                checkWindow([render draw:f.pose], @"Size proof rendering failed");
                [render drawProof:ctx center:center pointer:hot height:h ball:d];
                composite(ctx, win, CGRectMake(720 + center.x - 128, center.y - 128, 256, 256));
            }
    }
    checkWindow(getchar() == EOF, @"Unexpected size proof");
    savePNG(ctx, @"reports/0.9.0/sizes.png");
    NSGraphicsContext.currentContext = nil;
    CGContextRelease(ctx);
    CGContextRelease(win);
}
// Compare the two independently rasterized frames before adding the scenery.
// The 80% alpha threshold omits the deliberately different ambient shadows.
// Keep absolute placement in the crop. Registering the images first would
// conceal a misplaced ball or a one-frame lag in the actor.
static BOOL compareFrames(CGContextRef mac, CGContextRef win, FILE *csv, unsigned minimum) {
    const uint32_t *a = CGBitmapContextGetData(mac);
    const uint32_t *b = CGBitmapContextGetData(win);
    unsigned n = 0, m = 0, both = 0;
    double ax = 0., ay = 0., bx = 0., by = 0.;
    for (unsigned y = 0; y < 680; ++y) {
        for (unsigned x = 0; x < 720; ++x) {
            BOOL left = (*a++ >> 24) >= 204;
            BOOL right = (*b++ >> 24) >= 204;
            if (left) {
                ++n;
                ax += x;
                ay += y;
            }
            if (right) {
                ++m;
                bx += x;
                by += y;
            }
            both += left && right;
        }
    }
    checkWindow(n > minimum && m > minimum, @"Missing character in pose comparison");
    double overlap = (double)both / (n + m - both);
    double difference = hypot(ax / n - bx / m, ay / n - by / m);
    fprintf(csv, "%u,%u,%.6f,%.6f\n", n, m, overlap, difference);
    return overlap >= .95 && difference <= 3.;
}
#import "duet-input.h"
int main(int argc, char **argv) {
    @autoreleasepool {
        BOOL proofs = argc == 2 && !strcmp(argv[1], "--proofs");
        BOOL verify = argc == 2 && !strcmp(argv[1], "--verify");
        int failures = 0;
        if (verify)
            puts("chapter,frame,metal_pixels,windows_pixels,mask_iou,centroid_gap_px");
        setenv("OWL_CHECK", "1", 1);
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        Renderer *render = [Renderer new];
        checkWindow(render != nil, @"Metal required for the macOS side");
        if (argc == 2 && !strcmp(argv[1], "--sizes")) {
            sizeSheet(render);
            return 0;
        }
        render.marbleRadius = 11;
        render.lightBall = YES;
        [render resize:139 * 1.5 scale:2.];
        CGContextRef skybox = canvas(1440, 900), ctx = canvas(1440, 900), win = canvas(720, 680);
        CGContextRef mask = verify ? canvas(720, 680) : NULL;
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:skybox flipped:NO];
        sky(0);
        sky(1);
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
        if (argc == 2 && !strcmp(argv[1], "--gestures")) {
            interactions(render, skybox, ctx, win);
            NSGraphicsContext.currentContext = nil;
            CGContextRelease(ctx);
            CGContextRelease(skybox);
            CGContextRelease(win);
            return 0;
        }
        int counts[] = {120, 150, 110, 115, 125, 194, 186};
        const double scale = 2.60;
        for (int row = 0; row < 7; row++) {
            play_event(-1, 0, 0, 0);
            play_event(-2, 1, 0, 0);
            play_frame(0, 139, 22, 0, 1);
            if (row < 6)
                for (int j = 0; j <= row; j++)
                    play_event(-3, 0, 0, 0);
            double cx = 0, cy = 0;
            for (int i = 0; i < counts[row]; i++)
                @autoreleasepool {
                    double wall = (row == 6 ? 38.86 : 0) + i / 25.;
                    PlayFrame f = play_frame(wall, 139, 22, 0, 1);
                    Output p = f.output;
                    if (i == 0) {
                        cx = p.x;
                        cy = p.y;
                    }
                    if (proofs && i != still[row])
                        continue;
                    checkWindow(fread(CGBitmapContextGetData(win), 4, 720 * 680, stdin) == 720 * 680,
                                @"Windows frame missing");
                    if (!verify) {
                        memcpy(CGBitmapContextGetData(ctx), CGBitmapContextGetData(skybox), 1440 * 900 * 4);
                        composite(ctx, win, CGRectMake(720, 142, 720, 680));
                    }
                    NSPoint center = NSMakePoint(335 + (p.x - cx) * scale, 477 + (p.y - cy) * scale);
                    double dx = p.hot_x + p.ball_x - p.x - .75 * f.height;
                    double dy = p.hot_y - p.ball_y - p.y - .75 * f.height;
                    NSPoint hot = NSMakePoint(center.x + dx * scale, center.y + dy * scale);
                    Ball ball = {{p.spin[0], p.spin[1], p.spin[2], p.spin[3]},
                                 {dx / f.height, -dy / f.height, 11. / f.height, 5.4},
                                 {5.4 / render.orb.drawableSize.width, 0, p.squash, 1},
                                 {p.form[0], p.form[1], p.form[2], p.form[3]}};
                    render.ball = ball;
                    checkWindow([render draw:f.pose], @"Metal rendering failed");
                    if (verify) {
                        CGContextClearRect(mask, CGRectMake(0, 0, 720, 680));
                        center.y -= 142;
                        hot.y -= 142;
                        [render drawProof:mask
                                   center:center
                                  pointer:hot
                                   height:f.height * scale
                                     ball:f.ball * scale];
                        printf("%d,%d,", row + 1, i);
                        if (!compareFrames(mask, win, stdout, 11000))
                            ++failures;
                        continue;
                    }
                    [render drawProof:ctx
                               center:center
                              pointer:hot
                               height:f.height * scale
                                 ball:f.ball * scale];
                    footer(row, (double)i / counts[row], 7);
                    if (i == still[row])
                        savePNG(ctx, [NSString stringWithFormat:@"reports/0.9.0/duet-%d.png", row + 1]);
                    if (!proofs)
                        checkWindow(fwrite(CGBitmapContextGetData(ctx), 4, 1440 * 900, stdout) == 1440 * 900,
                                    @"Frame output failed");
                }
        }
        NSGraphicsContext.currentContext = nil;
        if (mask)
            CGContextRelease(mask);
        CGContextRelease(ctx);
        CGContextRelease(skybox);
        CGContextRelease(win);
        if (verify) {
            checkWindow(getchar() == EOF, @"Unexpected extra Windows frames");
            fprintf(stderr, "%d of 1000 frames outside the mask limits.\n", failures);
            return failures ? 1 : 0;
        }
    }
    return 0;
}

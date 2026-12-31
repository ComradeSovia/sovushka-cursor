// Draw the common Settings background independently of the size preview.
// Coordinates are in the flipped 264 x 580 point artboard.
#import <AppKit/AppKit.h>

static NSColor *inkColor(unsigned hex) {
    return [NSColor colorWithSRGBRed:((hex >> 16) & 255) / 255.
                               green:((hex >> 8) & 255) / 255.
                                blue:(hex & 255) / 255.
                               alpha:1];
}

static void paintedOval(NSRect rect, NSColor *paint) {
    [paint setFill];
    [[NSBezierPath bezierPathWithOvalInRect:rect] fill];
}
static void paperFold(NSPoint a, NSPoint b, NSPoint c, unsigned tint) {
    NSBezierPath *path = [NSBezierPath bezierPath];
    [path moveToPoint:a];
    [path lineToPoint:b];
    [path lineToPoint:c];
    [path closePath];
    [inkColor(tint) setFill];
    [path fill];
}

static void drawOwlScenery(NSRect bounds) {
    NSRectClip(bounds);
    CGFloat w = NSWidth(bounds), h = NSHeight(bounds);
    NSGradient *sky =
        [[NSGradient alloc] initWithColors:@[ inkColor(0xbcd9f1), inkColor(0xe4f0fe), inkColor(0xffeed9) ]];
    [sky drawFromPoint:NSZeroPoint
               toPoint:NSMakePoint(0, h * .71)
               options:NSGradientDrawsAfterEndingLocation];
    for (NSInteger i = 0; i < 53; ++i) {
        CGFloat r = i % 4 == 0 ? 1.65 : .95;
        paintedOval(NSMakeRect((i * 71 + 17) % 263, (i * 53 + i * i * 3) % 330, r * 2, r * 2),
                    [NSColor.whiteColor colorWithAlphaComponent:.61]);
    }
    // Airmail trail and folded paper plane above the distant ridge.
    NSBezierPath *track = [NSBezierPath bezierPath];
    [track moveToPoint:NSMakePoint(-6, 180)];
    [track curveToPoint:NSMakePoint(87, 155)
          controlPoint1:NSMakePoint(58, 220)
          controlPoint2:NSMakePoint(108, 150)];
    [track curveToPoint:NSMakePoint(192, 134)
          controlPoint1:NSMakePoint(34, 166)
          controlPoint2:NSMakePoint(100, 207)];
    CGFloat dashes[] = {4, 5};
    [track setLineDash:dashes count:2 phase:0];
    track.lineWidth = 1.35;
    track.lineCapStyle = NSLineCapStyleRound;
    [[inkColor(0x6a8aa8) colorWithAlphaComponent:.66] setStroke];
    [track stroke];
    NSPoint tip = NSMakePoint(228, 109);
    paperFold(NSMakePoint(178, 124), tip, NSMakePoint(197, 129), 0xffffff);
    paperFold(NSMakePoint(197, 129), tip, NSMakePoint(199, 141), 0xb94536);
    paperFold(NSMakePoint(201, 131), tip, NSMakePoint(199, 141), 0x973b37);
    paperFold(NSMakePoint(201, 131), tip, NSMakePoint(216, 139), 0xf07456);
    for (int j = 0; j < 2; j++) {
        CGFloat level = 264 + 32 * j;
        NSBezierPath *mountains = [NSBezierPath bezierPath];
        [mountains moveToPoint:NSMakePoint(-1, level + 96)];
        for (int i = -1; i <= 9; i++) {
            CGFloat x = i * 36 - 13 * j;
            CGFloat y = level + 21 * sin(i * 1.6 + j) + 8 * sin(i * 3 + .4);
            [mountains lineToPoint:NSMakePoint(x, y)];
        }
        [mountains lineToPoint:NSMakePoint(w + 1, h)];
        [mountains lineToPoint:NSMakePoint(-1, h)];
        [mountains closePath];
        [inkColor(j ? 0xb7d2e7 : 0xd3e3ed) setFill];
        [mountains fill];
    }
    for (int j = 0; j < 19; ++j) {
        CGFloat x = j * 16 - 8;
        CGFloat y = 332 + 17 * sin(j * .76);
        CGFloat tall = 29 + ((j * 33) % 46);
        unsigned tint = j % 3 == 0 ? 0x9abed5 : 0xa6c8dd;
        for (int k = 0; k < 3; k++) {
            CGFloat width = tall * (.13 + .043 * k);
            paperFold(NSMakePoint(x, y - tall + k * tall * .203),
                      NSMakePoint(x + width, y - tall * (.51 - .22 * k)),
                      NSMakePoint(x - width, y - tall * (.51 - .22 * k)), tint);
        }
    }
    NSGradient *snow = [[NSGradient alloc] initWithStartingColor:inkColor(0xfafcfe)
                                                     endingColor:inkColor(0xdbeaf7)];
    NSBezierPath *ground = [NSBezierPath bezierPath];
    [ground moveToPoint:NSMakePoint(-1, 306)];
    [ground curveToPoint:NSMakePoint(w + 1, 289)
           controlPoint1:NSMakePoint(104, 276)
           controlPoint2:NSMakePoint(180, 349)];
    [ground lineToPoint:NSMakePoint(w + 1, h + 1)];
    [ground lineToPoint:NSMakePoint(-1, h + 1)];
    [ground closePath];
    [snow drawInBezierPath:ground angle:90];
    paintedOval(NSMakeRect(-76, 410, 461, 140), [NSColor.whiteColor colorWithAlphaComponent:.29]);
    paintedOval(NSMakeRect(-124, 448, 444, 120), [NSColor.whiteColor colorWithAlphaComponent:.48]);
    for (NSInteger i = 0; i < 27; i++)
        paintedOval(NSMakeRect((i * 109 + 11) % 262, 317 + (i * 79 + i * i * 3) % 143, 3.8, 1.3),
                    [inkColor(0x779dbc) colorWithAlphaComponent:.18]);
    NSFont *font = [NSFont fontWithName:@"Georgia-BoldItalic" size:31] ?: [NSFont boldSystemFontOfSize:30];
    NSDictionary *title = @{NSFontAttributeName : font, NSForegroundColorAttributeName : inkColor(0x304966)};
    NSString *name = @"Sovushka";
    [name drawAtPoint:NSMakePoint((w - [name sizeWithAttributes:title].width) * .5, 58) withAttributes:title];
}

// This separate fixture owns an invisible text view. It never posts input,
// brings a window forward, or obtains an accessibility handle to another app.
#import <QuartzCore/QuartzCore.h>
// Only the standalone fixture owns a replay clock. This keeps synthetic
// pointer events, caret changes, and Rust animation samples on one timeline.
static double replayTime;
static double fixtureTime(void) { return replayTime > 0. ? replayTime : CACurrentMediaTime(); }
#define CACurrentMediaTime fixtureTime
#import "../apps/macos/src/mac.m"
#undef CACurrentMediaTime
#include <assert.h>

static NSColor *ink(unsigned rgb) {
    return [NSColor colorWithSRGBRed:((rgb >> 16) & 255) / 255.
                               green:((rgb >> 8) & 255) / 255.
                                blue:(rgb & 255) / 255.
                               alpha:1];
}
static void fill(NSRect rect, NSColor *color, CGFloat radius) {
    [color setFill];
    [[NSBezierPath bezierPathWithRoundedRect:rect xRadius:radius yRadius:radius] fill];
}
static void label(NSString *string, CGFloat x, CGFloat y, CGFloat px, unsigned color, NSFontWeight weight) {
    [string drawAtPoint:NSMakePoint(x, y)
         withAttributes:@{
             NSFontAttributeName : [NSFont systemFontOfSize:px weight:weight],
             NSForegroundColorAttributeName : ink(color)
         }];
}
static void snapshot(CGContextRef context, NSString *path) {
    CGImageRef frame = CGBitmapContextCreateImage(context);
    CGImageDestinationRef out = CGImageDestinationCreateWithURL(
        (__bridge CFURLRef)[NSURL fileURLWithPath:path], CFSTR("public.png"), 1, NULL);
    CGImageDestinationAddImage(out, frame, NULL);
    checkWindow(CGImageDestinationFinalize(out), @"Could not write reading proof");
    CFRelease(out);
    CGImageRelease(frame);
}

// Movie pixels come from the shipping Metal skin and native Cocoa layout.
// No desktop capture, accessibility permission, or keyboard input is used.
static void paint(Renderer *render, Pose pose, Output state, NSTextView *text, NSPoint base, CGRect rect,
                  NSDictionary *copy, int frame, BOOL movie) {
    render.capture = @"work/typing/reader.png";
    checkWindow([render draw:pose], @"Metal readback failed");
    NSImage *owl = [[NSImage alloc] initWithContentsOfFile:render.capture];
    checkWindow(owl != nil, @"No offscreen reader");
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, 1600, 900, 8, 6400, space,
                                             kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(space);
    CGContextScaleCTM(ctx, 2, 2);
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:NO];
    NSGradient *sky = [[NSGradient alloc] initWithStartingColor:ink(0xe4f0f9) endingColor:ink(0xc5dded)];
    [sky drawInRect:NSMakeRect(0, 0, 800, 450) angle:-82];
    for (int k = 0; k < 110; k++) {
        CGFloat s = 1. + (k * 23 % 7) * .4;
        fill(NSMakeRect(k * 253 % 800, (k * 187 + k * k * 7) % 450, s, s),
             [NSColor colorWithWhite:1 alpha:.48], s * .5);
    }
    [NSGraphicsContext saveGraphicsState];
    NSShadow *shadow = [NSShadow new];
    shadow.shadowBlurRadius = 13;
    shadow.shadowOffset = NSMakeSize(1, -6);
    shadow.shadowColor = [ink(0x44647a) colorWithAlphaComponent:.15];
    [shadow set];
    fill(NSMakeRect(235, 46, 530, 360), ink(0xfffcf4), 14.);
    [NSGraphicsContext restoreGraphicsState];
    for (int i = 0; i < 24; i++) {
        NSBezierPath *path = [NSBezierPath bezierPath];
        CGFloat x = 247 + i * 21;
        [path moveToPoint:NSMakePoint(x, 46)];
        [path lineToPoint:NSMakePoint(x + 10, 46)];
        [path lineToPoint:NSMakePoint(x + 15, 53)];
        [path lineToPoint:NSMakePoint(x + 5, 53)];
        [path closePath];
        [ink(i % 2 ? 0x658db7 : 0xe78470) setFill];
        [path fill];
    }
    NSFont *book = [NSFont fontWithName:@"Georgia-Bold" size:29]
                       ?: [NSFont systemFontOfSize:28 weight:NSFontWeightSemibold];
    [copy[@"title"]
           drawAtPoint:NSMakePoint(286, 316)
        withAttributes:@{NSFontAttributeName : book, NSForegroundColorAttributeName : ink(0x44332f)}];
    label(copy[@"tag"], 288, 361, 12, 0xb66045, NSFontWeightSemibold);
    NSImage *badge = [[NSImage alloc] initWithContentsOfFile:@"art/runtime/icons/128.png"];
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *slant = [NSAffineTransform transform];
    [slant translateXBy:676 yBy:352];
    [slant rotateByDegrees:-8];
    [slant concat];
    fill(NSMakeRect(-35, -34, 70, 68), ink(0xa6c0d0), 1.);
    for (int i = 0; i < 9; i++) {
        for (int d = -1; d <= 1; d += 2) {
            fill(NSMakeRect(-33 + i * 7.6, d * 34 - 2.6, 5.2, 5.2), ink(0xfffcf4), 2.6);
            fill(NSMakeRect(d * 35 - 2.6, -32 + i * 7.3, 5.2, 5.2), ink(0xfffcf4), 2.6);
        }
    }
    fill(NSMakeRect(-30, -29, 60, 58), ink(0xfffcf4), 1.);
    [badge drawInRect:NSMakeRect(-27, -26, 54, 52)];
    [NSGraphicsContext restoreGraphicsState];
    CGFloat lineHeight = [text.layoutManager defaultLineHeightForFont:text.font];
    for (int i = 0; i < 6; i++)
        fill(NSMakeRect(285, 282 - lineHeight * (i + 1), 424, .65), ink(0xdddcd4), 0.);
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *down = [NSAffineTransform transform];
    [down translateXBy:288 yBy:284];
    [down scaleXBy:1 yBy:-1];
    [down concat];
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:ctx flipped:YES];
    NSTextContainer *box = text.textContainer;
    NSLayoutManager *layout = text.layoutManager;
    [layout drawGlyphsForGlyphRange:[layout glyphRangeForTextContainer:box] atPoint:NSZeroPoint];
    [NSGraphicsContext restoreGraphicsState];
    CGFloat x = NSMinX(rect) - base.x, y = NSMinY(rect) - base.y;
    fill(NSMakeRect(x, y + 1, 1.8, rect.size.height - 1), ink(0xc8483d), .8);
    label(copy[@"date"], 611, 84, 14, 0x897368, NSFontWeightRegular);
    NSRect sprite = NSMakeRect(state.x - base.x, state.y - base.y, 139 * 1.5, 139 * 1.5);
    if (state.clip == 25 && state.echo > 0 && !(state.hidden & 1)) {
        NSImage *echo = [[NSImage alloc] initWithContentsOfFile:@"art/runtime/assets/echo.png"];
        int dir = ((int)round(state.echo_yaw * 4 / M_PI) + 8) % 8;
        CGFloat w = echo.size.width * .25, h = echo.size.height * .5;
        NSRect tile = NSMakeRect((dir % 4) * w, (1 - dir / 4) * h, w, h);
        NSRect old = NSMakeRect(state.echo_x - base.x - sprite.size.width * .5,
                                state.echo_y - base.y - sprite.size.height * .5, sprite.size.width,
                                sprite.size.height);
        [echo drawInRect:old
                fromRect:tile
               operation:NSCompositingOperationSourceOver
                fraction:.56 * state.echo];
    }
    if (!(state.hidden & 1))
        [owl drawInRect:sprite
               fromRect:NSZeroRect
              operation:NSCompositingOperationSourceOver
               fraction:state.opacity];
    if (state.clip == 25 && state.echo > 0 &&
        hypot(NSMidX(sprite) + base.x - state.echo_x, NSMidY(sprite) + base.y - state.echo_y) > 139. * .05) {
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        CALayer *layer = [CALayer layer];
        layer.frame = CGRectMake(0, 0, 800, 450);
        Decorations *fx = [[Decorations alloc] initIn:layer hotspot:[CALayer layer]];
        fx.showEffects = fx.readingEntrance = YES;
        [fx update:state.effect
               size:139
             center:CGPointMake(NSMidX(sprite), NSMidY(sprite))
            pointer:CGPointZero
              guide:0
              pulse:0
              trail:0];
        [layer renderInContext:ctx];
        [CATransaction commit];
    }
    if (render.lightBall) {
        NSImage *ball = [[NSImage alloc] initWithContentsOfFile:@"work/ball-readback.png"];
        checkWindow(ball != nil, @"Missing Metal sphere");
        CGFloat diameter = 5.4 * state.radius;
        NSRect bounds = NSMakeRect(state.hot_x + state.ball_x - base.x - diameter * .5,
                                   state.hot_y - state.ball_y - base.y - diameter * .5, diameter, diameter);
        [ball drawInRect:bounds];
    }
    NSString *status = frame >= 1000                   ? (frame < 1060    ? copy[@"writing"]
                                                          : frame < 1100  ? copy[@"move"]
                                                          : state.advance ? copy[@"pursue"]
                                                                          : copy[@"caught"])
                       : (frame >= 186 && frame < 305) ? copy[@"pause"]
                       : (frame >= 121 && frame < 148) ? copy[@"break"]
                       : frame >= 305                  ? copy[@"again"]
                                                       : copy[@"reading"];
    if (frame >= 1265)
        status = frame < 1296 ? copy[@"blink"] : copy[@"reader"];
    NSFont *font = [NSFont systemFontOfSize:17 weight:NSFontWeightMedium];
    NSDictionary *attrs = @{NSFontAttributeName : font, NSForegroundColorAttributeName : ink(0x264763)};
    [status drawAtPoint:NSMakePoint(117 - [status sizeWithAttributes:attrs].width * .5, 134)
         withAttributes:attrs];
    NSFont *metaFont = [NSFont systemFontOfSize:11.5 weight:NSFontWeightRegular];
    NSDictionary *caption = @{NSFontAttributeName : metaFont, NSForegroundColorAttributeName : ink(0x52718c)};
    NSString *meta = frame >= 1000 ? copy[@"speed"] : copy[@"meta"];
    [meta drawAtPoint:NSMakePoint(117 - [meta sizeWithAttributes:caption].width * .5, 107)
        withAttributes:caption];
    [NSGraphicsContext restoreGraphicsState];
    if (frame == 64 || frame == 117 || frame == 127 || frame == 246 || frame == 388 || frame == 1059 ||
        frame == 1060 || frame == 1108 || frame == 1175 || frame == 1249 || frame == 1268 || frame == 1271 ||
        frame == 1274 || frame == 1317 || frame == 1424) {
        snapshot(ctx, [NSString stringWithFormat:@"work/typing/frame-%d.png", frame]);
    }
    if (movie)
        checkWindow(fwrite(CGBitmapContextGetData(ctx), 1, 1600 * 900 * 4, stdout) == 1600 * 900 * 4,
                    @"Frame pipe failed");
    CGContextRelease(ctx);
}

#import "playback.h"
#import "drops.h"
@interface Owl (EditorFixture)
- (void)verifyEditing:(BOOL)movie returnMovie:(BOOL)returnMovie;
@end

@implementation Owl (EditorFixture)
- (void)verifyEditing:(BOOL)movie returnMovie:(BOOL)returnMovie {
    checking = YES;
    avoidWriting = YES;
    liveInput = YES;
    size = 139;
    deadline = animation = -1;
    screens = NSScreen.screens;
    screen = screens.firstObject;
    timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_resume(timer);
    NSRect display = screen.frame;
    CGFloat top = NSMaxY(display);
    CGFloat left = NSMidX(display) - 400, bottom = NSMidY(display) - 225;
    NSPoint start = NSMakePoint(left + 311, bottom + 260);
    reset_motion();
    double base = now();
    input_event(5, start.x, start.y, base);
    sample_frame(base, size, NSMinX(display), NSMinY(display), NSMaxX(display), top);
    [self event:1 point:start];
    [self inspectInsertionCursor:NSCursor.IBeamCursor];
    checkWindow(writing && !exactCaret, @"I-beam press failed to reserve text");
    [self event:2 point:start];
    [self inspectInsertionCursor:NSCursor.arrowCursor];
    checkWindow(writing && !exactCaret, @"Focus delivery released a valid reservation");
    [self sourceChanged:nil];
    checkWindow(writing, @"Keyboard layout ended the edit");
    [self event:0 point:NSMakePoint(start.x + 2, start.y - .25)];
    checkWindow(writing, @"Small trackpad motion ended the edit");
    double t = now();
    checkWindow(![self activityHint:10 time:t + .1], @"A key before the click was reused");
    checkWindow([self activityHint:0.21 time:t + 12.0], @"Estimated editing activity was missed");
    checkWindow(writing, @"A long pause ended the edit");
    // A real movement inside the candidate strip must be enough to return.
    NSPoint move = NSMakePoint(start.x + 3., start.y);
    checkWindow(CGRectContainsPoint(textZone, move), @"Expected an in-editor movement");
    replayTime = t + 12.1;
    [self event:0 point:move];
    checkWindow(!writing && !haveClick, @"A three-point move in the text zone did not release the reader");
    checkWindow(NSEqualPoints(destination(), move), @"Return used the old click instead of the live cursor");
    NSPoint away = NSMakePoint(start.x + 267, start.y - 71);
    replayTime += .28;
    [self event:0 point:away];
    checkWindow(![self activityHint:.18 time:now() + .10] && !writing,
                @"A pre-move key incorrectly reclaimed the reader");
    replayTime += .30;
    checkWindow([self activityHint:.04 time:now()] && writing && !exactCaret &&
                    NSEqualPoints(textPoint, start) && NSEqualPoints(destination(), away),
                @"Typing after a move forgot the editor or redirected the real pointer");
    [self event:0 point:NSMakePoint(away.x + 1., away.y)];
    checkWindow(writing, @"Re-entry kept the old mouse anchor");
    [self event:0 point:NSMakePoint(away.x + 4., away.y)];
    checkWindow(!writing, @"Second departure failed");
    replayTime += .31;
    trusted = YES;
    [self keyActivity];
    checkWindow(writing && probeAt && !exactCaret && NSEqualPoints(textPoint, start),
                @"A real key did not resume the last editing location");
    NSPoint newCaret = NSMakePoint(start.x + 89., start.y - 23.);
    [self applyTextInfo:(TextInfo){CGRectMake(newCaret.x - .5, top - newCaret.y - 10, 1, 20), CGRectNull, YES,
                                   NO}];
    checkWindow(writing && exactCaret && NSEqualPoints(textPoint, newCaret),
                @"A fresh geometry result did not replace the estimate");
    [self event:0 point:away];
    [self frontChanged:nil];
    trusted = NO;
    checkWindow(![self activityHint:0 time:now() + .20] && !writing,
                @"Remembered caret leaked across applications");
    replayTime += .25;
    [self event:1 point:start];
    [self event:2 point:start];
    [self inspectInsertionCursor:NSCursor.arrowCursor];
    checkWindow(!writing && haveClick, @"A plain click started an edit");
    t = now();
    checkWindow([self activityHint:.18 time:t + 1.0] && writing && !exactCaret,
                @"No fallback for an editor with an unrecognized cursor");
    [self frontChanged:nil];
    checkWindow(!writing && !haveClick, @"Previous application retained its reservation");
    [self protectCaret:estimatedLine(start, CGRectNull) exact:NO];
    [self applyTextInfo:(TextInfo){CGRectNull, CGRectNull, NO, YES}];
    checkWindow(!writing, @"Excluded control retained the previous caret");
    trusted = YES;
    probing = YES;
    for (int i = 0; i < 10000; i++)
        [self requestCaret:t + i * 1e-6];
    checkWindow(probeAt > t && probeAt < t + .03, @"Repeated keys postponed or duplicated the pending read");
    NSUInteger generation = writingGeneration;
    [self event:0 point:move];
    checkWindow(!probeAt && writingGeneration != generation && !trackingWritingPointer,
                @"A stale geometry read survived pointer motion");
    probing = trusted = NO;
    // The caret can be several lines away from the mouse. Neither its motion
    // nor fractional pointer jitter should release a keyboard-only edit.
    for (NSNumber *height in @[ @32, @48, @96, @139, @192, @320 ]) {
        size = height.doubleValue;
        [self event:0 point:start];
        [self protectCaret:CGRectMake(start.x + 121, start.y - 85, 1, 21)];
        for (int step = 0; step < 12; ++step) {
            [self event:0 point:NSMakePoint(start.x - .25 * step, start.y)];
            [self protectCaret:CGRectMake(start.x + 121 + 3 * step, start.y - 85, 1, 21)];
            checkWindow(writing && !haveClick, @"Caret motion changed the pointer anchor");
        }
        [self event:0 point:NSMakePoint(start.x - 3., start.y)];
        checkWindow(!writing && !trackingWritingPointer, @"Slow motion did not resume tracking");
    }
    size = 139;
    [self event:1 point:start];
    [self event:2 point:start];
    checkWindow(insertionAt > 0, @"Missing pending cursor inspection");
    [self event:0 point:NSMakePoint(start.x + 2.25, start.y + 2.25)];
    [self inspectInsertionCursor:NSCursor.IBeamCursor];
    checkWindow(!writing && !haveClick && !insertionAt && ![self activityHint:1.2 time:now() + 1.],
                @"A stale text-click hint reclaimed the pointer");
    replayTime += .35;
    checkWindow([self activityHint:.04 time:now()] && writing && NSEqualPoints(textPoint, start),
                @"Early pointer motion discarded the edit before cursor classification");
    [self clearWriting];
    [self event:1 point:start];
    [self event:2 point:start];
    [self event:0 point:away];
    replayTime += 21.;
    [self keyActivity];
    checkWindow(!writing, @"An unconfirmed click was reused after expiry");
    for (int coalesced = 0; coalesced < 2; ++coalesced) {
        [self event:1 point:start];
        [self inspectInsertionCursor:NSCursor.IBeamCursor];
        if (!coalesced)
            [self event:0 point:move];
        [self event:2 point:move];
        checkWindow(!writing && !haveClick && !insertionAt && !leftDown,
                    @"Drag release incorrectly restarted text avoidance");
        Output selected=sample_frame(now(),size,NSMinX(display),NSMinY(display),NSMaxX(display),top);
        checkWindow((selected.hidden&6)==6 && selected.hot_x==move.x && selected.hot_y==move.y && selected.clip!=7,
                    @"I-beam selection grabbed the ball or lost the pointer");
        [self event:0 point:away];
        Output returned=sample_frame(now(),size,NSMinX(display),NSMinY(display),NSMaxX(display),top);
        checkWindow(!returned.hidden,@"A completed selection blocked the next move");
    }
    NSRect paper = NSMakeRect(left + 288, bottom + 82, 460, 202);
    NSWindow *window = [[NSWindow alloc] initWithContentRect:paper
                                                   styleMask:NSWindowStyleMaskBorderless
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    window.ignoresMouseEvents = YES;
    window.alphaValue = 0;
    NSTextView *text = [[NSTextView alloc] initWithFrame:window.contentView.bounds];
    text.textContainerInset = NSMakeSize(0., 0.);
    text.textContainer.lineFragmentPadding = 0.;
    text.font = [NSFont systemFontOfSize:20.];
    text.textColor = ink(0x473b35);
    text.automaticSpellingCorrectionEnabled = NO;
    text.continuousSpellCheckingEnabled = NO;
    [window.contentView addSubview:text];
    NSData *data = [NSData dataWithContentsOfFile:@"tools/typing.en.json"];
    NSDictionary *copy = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    checkWindow(copy && !window.isVisible && !window.isKeyWindow, @"Missing fixture");
    // All coordinates below come from NSTextInputClient or layout geometry.
    void (^put)(NSString *) = ^(NSString *word) {
        [text insertText:word replacementRange:text.selectedRange];
        [text.layoutManager ensureLayoutForTextContainer:text.textContainer];
    };
    reset_motion();
    replayTime = base = now();
    NSRect initial = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
    checkWindow(validCaret(initial), @"Missing initial insertion rectangle");
    start = NSMakePoint(NSMinX(initial), NSMidY(initial));
    [self event:5 point:start];
    [self considerInsertion:start];
    [self inspectInsertionCursor:NSCursor.IBeamCursor];
    CGPoint prior = start, parked = CGPointZero;
    int changes = 0, lines = 0;
    NSString *first = copy[@"line1"], *second = copy[@"line2"], *third = copy[@"line3"];
    renderer = [Renderer new];
    checkWindow(renderer != nil, @"No Metal device");
    [renderer resize:1.5 * size scale:2.];
    for (int i = -48; i < 400; i++)
        @autoreleasepool {
            double clock = replayTime = base + (i + 48) * .04;
            NSString *word = nil;
            if (i >= 52 && (i - 52) % 4 == 0 && (i - 52) / 4 < first.length)
                word = [first substringWithRange:NSMakeRange((i - 52) / 4, 1)];
            if (i == 121 || i == 305)
                word = @"\n";
            if (i >= 130 && (i - 130) % 4 == 0 && (i - 130) / 4 < second.length)
                word = [second substringWithRange:NSMakeRange((i - 130) / 4, 1)];
            if (i >= 312 && (i - 312) % 4 == 0 && (i - 312) / 4 < third.length)
                word = [third substringWithRange:NSMakeRange((i - 312) / 4, 1)];
            if (word) {
                put(word);
                typing_activity(clock);
            }
            NSRect rect = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
            checkWindow(validCaret(rect), @"Invalid native insertion geometry");
            CGRect ax = CGRectMake(NSMinX(rect), top - NSMaxY(rect), rect.size.width, rect.size.height);
            [self applyTextInfo:(TextInfo){ax, CGRectNull, YES, NO}];
            checkWindow(exactCaret && writing && fabs(textPoint.x - NSMinX(rect)) <= .501 &&
                            fabs(textPoint.y - NSMidY(rect)) < .001,
                        @"The native insertion point was not preserved");
            if (textPoint.x > prior.x + .75)
                ++changes;
            if (textPoint.y < prior.y - 1.)
                ++lines;
            prior = textPoint;
            Output state = sample_frame(clock, size, NSMinX(display), NSMinY(display), NSMaxX(display), top);
            Pose pose = pose_for(clock);
            checkWindow(state.hot_x == start.x && state.hot_y == start.y, @"Typing moved the mouse");
            if (i == 50)
                parked = CGPointMake(state.x, state.y);
            if (i >= 50) {
                checkWindow(!(state.hidden & 1) && state.advance == 0 && state.clip == 0,
                            @"The reader left her seat");
                checkWindow(hypot(state.x - parked.x, state.y - parked.y) < .01,
                            @"The reader chased the mouse");
            }
            if ((movie && i >= 0) || i == 64 || i == 117 || i == 127 || i == 246 || i == 388)
                paint(renderer, pose, state, text, NSMakePoint(left, bottom), rect, copy, i, movie);
        }
    checkWindow(changes >= 32 && lines == 2 && !window.isVisible && !window.isKeyWindow,
                @"Native text layout or focus failure");
    replayTime += .04;
    NSPoint goal = NSMakePoint(start.x, start.y - 3.);
    [self event:0 point:goal];
    checkWindow(!writing && !haveClick && !exactCaret && NSEqualPoints(destination(), goal),
                @"Movement after multiline editing did not restore the pointer");
    replayTime += .25;
    checkWindow([self activityHint:.02 time:now()] && writing &&
                    hypot(textPoint.x - prior.x, textPoint.y - prior.y) < .01,
                @"Typing did not reacquire the last multiline insertion position");
    [self event:3 point:NSMakePoint(start.x + 335, start.y - 230)];
    checkWindow(!writing && !haveClick, @"A new action did not return to the mouse");
    // A red ball can be within the reserved area even when the real caret
    // is on another line. Start with a fresh keyboard edit at that location.
    reset_motion();
    put(@"\n");
    NSRect line = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
    start = NSMakePoint(NSMinX(line) + 176., NSMidY(line) - 139.);
    goal = NSMakePoint(start.x + 3., start.y);
    base = replayTime + 4.;
    replayTime = base - 3.;
    [self event:5 point:start];
    [self protectCaret:line];
    decor = [Decorations new];
    decor.showDot = YES;
    NSString *closing = copy[@"closing"];
    int moving = 0;
    Output last = {};
    for (int i = -150; i < 250; ++i)
        @autoreleasepool {
            replayTime = base + i * .02;
            if (i >= 0 && i < 50 && i % 10 == 0 && i / 10 < closing.length) {
                put([closing substringWithRange:NSMakeRange(i / 10, 1)]);
                line = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
                typing_activity(replayTime);
                [self protectCaret:line];
            }
            if (i == 60) {
                checkWindow(CGRectContainsPoint(textZone, goal), @"The goal must stay in the text zone");
                [self event:0 point:goal];
            }
            last = sample_frame(replayTime, size, NSMinX(display), NSMinY(display), NSMaxX(display), top);
            Pose pose = pose_for(replayTime);
            if (i < 0)
                continue;
            if (i < 60) {
                checkWindow(writing && (last.hidden & 4) && !last.advance, @"Reader or marker left early");
            } else {
                checkWindow(!writing && last.hot_x == goal.x && last.hot_y == goal.y && !last.hidden &&
                                last.clip != 5 && last.clip != 14,
                            @"Pointer drift, false strike or hidden goal on release");
                moving += last.advance != 0;
            }
            if (returnMovie || i == 59 || i == 60 || i == 108 || i == 175 || i == 249) {
                [self prepareBall:last];
                paint(renderer, pose, last, text, NSMakePoint(left, bottom), line, copy, i + 1000,
                      returnMovie);
            }
        }
    checkWindow(moving >= 5 && !last.advance &&
                    hypot(last.x + size * .75 - goal.x, last.y + size * (.75 - .40824829046) - goal.y) <
                        size * .34,
                @"The reader did not finish chasing the stationary pointer");
    // Keep the pointer parked after the chase. A new key reclaims the
    // earlier edit, with an echo and a continuous visible arrival.
    NSString *more = copy[@"follow"];
    int flashes = 0;
    for (int i = 250; i < 425; i++)
        @autoreleasepool {
            replayTime = base + i * .02;
            if (i == 265) {
                checkWindow([self activityHint:.005 time:replayTime] && writing, @"Re-entry was lost");
            }
            if (i >= 265 && (i - 265) % 10 == 0 && (i - 265) / 10 < more.length) {
                put([more substringWithRange:NSMakeRange((i - 265) / 10, 1)]);
                line = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
                typing_activity(replayTime);
                [self protectCaret:line];
            }
            last = sample_frame(replayTime, size, NSMinX(display), NSMinY(display), NSMaxX(display), top);
            Pose pose = pose_for(replayTime);
            checkWindow(last.hot_x == goal.x && last.hot_y == goal.y, @"Re-entry changed the destination");
            if (i >= 265) {
                checkWindow(writing && !(last.hidden & 1) && last.opacity >= .169,
                            @"Invisible reading frame");
                if (last.clip == 25)
                    flashes++;
            }
            if (returnMovie || i == 268 || i == 271 || i == 274 || i == 317 || i == 424) {
                [self prepareBall:last];
                paint(renderer, pose, last, text, NSMakePoint(left, bottom), line, copy, i + 1000,
                      returnMovie);
            }
        }
    checkWindow(flashes >= 14 && flashes <= 16 && !last.advance, @"Expected exactly one reading entrance");
    replayTime = 0.;
    dispatch_source_cancel(timer);
    fprintf(stderr,
            "PASS: text click, fallback, exact geometry, %d advances, %d line breaks, pause, jitter, slow "
            "return at six sizes, drag, stale reads, re-entry, autonomous arrival.\n",
            changes, lines);
}
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        Owl *delegate = [Owl new];
        if (argc == 2 && (!strcmp(argv[1], "--forms") || !strcmp(argv[1], "--drops"))) {
            [delegate dropFixture:!strcmp(argv[1], "--forms")];
            return 0;
        }
        if (argc == 2 && !strcmp(argv[1], "--play")) {
            [delegate playFixture];
            return 0;
        }
        [delegate verifyEditing:argc == 2 && strcmp(argv[1], "--movie") == 0
                    returnMovie:argc == 2 && strcmp(argv[1], "--return") == 0];
    }
}

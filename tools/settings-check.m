// Deliver events to this process's real controls without sending input to
// the WindowServer or observing other applications. No focus or preferences.
#import <QuartzCore/QuartzCore.h>
static double replayClock;
static double localTime(void) {
    return replayClock ?: CACurrentMediaTime();
}
#define CACurrentMediaTime localTime
#import "../apps/macos/src/mac.m"
#undef CACurrentMediaTime

// Metal has no CAMetalDrawable in an invisible panel. Read its own test
// textures at the live layer frames, without requesting a desktop capture.
@implementation Renderer (SceneReadback)
- (void)drawSceneTextures:(CGContextRef)context {
    for (int i = 0; i < 2; ++i) {
        id<MTLTexture> tex = i ? sampleBall : offline;
        CALayer *display = i ? self.orb : self.layer;
        if (display.hidden)
            continue;
        NSUInteger n = tex.width;
        checkWindow(n > 0 && n == tex.height, @"Missing rehearsal surface");
        CGColorSpaceRef colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef image = CGBitmapContextCreate(
            NULL, n, n, 8, n * 4, colors, kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
        CGColorSpaceRelease(colors);
        [tex getBytes:CGBitmapContextGetData(image)
            bytesPerRow:n * 4
             fromRegion:MTLRegionMake2D(0, 0, n, n)
            mipmapLevel:0];
        CGImageRef pixels = CGBitmapContextCreateImage(image);
        CGContextDrawImage(context, display.frame, pixels);
        CGImageRelease(pixels);
        CGContextRelease(image);
    }
}
@end
@implementation OwlScene (SceneReadback)
- (void)saveRehearsal {
    NSView *page = self.window.contentView;
    NSRect rect = [field convertRect:field.bounds toView:page];
    if (page.isFlipped)
        rect.origin.y = NSHeight(page.bounds) - NSMaxY(rect);
    field.hidden = YES;
    [self.window layoutIfNeeded];
    [page displayIfNeeded];
    NSBitmapImageRep *bitmap = [page bitmapImageRepForCachingDisplayInRect:page.bounds];
    [page cacheDisplayInRect:page.bounds toBitmapImageRep:bitmap];
    field.hidden = NO;
    NSUInteger w = bitmap.pixelsWide, h = bitmap.pixelsHigh;
    CGColorSpaceRef colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(NULL, w, h, 8, w * 4, colors,
                                             kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    CGColorSpaceRelease(colors);
    CGContextDrawImage(ctx, CGRectMake(0, 0, w, h), bitmap.CGImage);
    CGContextScaleCTM(ctx, w / NSWidth(page.bounds), h / NSHeight(page.bounds));
    CGContextTranslateCTM(ctx, rect.origin.x, rect.origin.y);
    CGContextClipToRect(ctx, field.bounds);
    if (gpu)
        [gpu drawSceneTextures:ctx];
    else
        [field.layer renderInContext:ctx];
    CGImageRef snapshot = CGBitmapContextCreateImage(ctx);
    NSBitmapImageRep *proof = [[NSBitmapImageRep alloc] initWithCGImage:snapshot];
    NSString *path = gpu ? @"work/mac-play.png" : @"work/mac-play-atlas.png";
    checkWindow([[proof representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:path
                                                                                          atomically:YES],
                @"Missing rehearsal readback");
    CGImageRelease(snapshot);
    CGContextRelease(ctx);
}
@end

static NSEvent *pointer(NSWindow *w, NSEventType type, NSPoint local) {
    return [NSEvent mouseEventWithType:type
                              location:local
                         modifierFlags:0
                             timestamp:NSProcessInfo.processInfo.systemUptime
                          windowNumber:w.windowNumber
                               context:nil
                           eventNumber:100
                            clickCount:1
                              pressure:1.0];
}

@interface Owl (SettingsFixture)
- (void)checkSettings;
@end

@implementation Owl (SettingsFixture)
- (void)sendTest:(NSEventType)type point:(NSPoint)point {
    NSWindow *w = settings.window;
    int before = inputs;
    replayClock += .045;
    NSEvent *e = pointer(w, type, point);
    [NSApp postEvent:e atStart:YES];
    NSEvent *next = [NSApp nextEventMatchingMask:NSEventMaskFromType(type)
                                       untilDate:[NSDate dateWithTimeIntervalSinceNow:.25]
                                          inMode:NSDefaultRunLoopMode
                                         dequeue:YES];
    checkWindow(next && next.window == w, @"Missing settings event");
    [NSApp sendEvent:next];
    checkWindow(inputs == before + 1, @"Settings event lost or counted twice");
    checkWindow(NSEqualPoints(lastPointer, [w convertPointToScreen:point]), @"Local hotspot is offset");
    checkWindow(!arrowArmed && !arrow.held && !arrow.background, @"Settings captured the arrow");
    checkWindow(!writing && !haveClick && !pressHint && !leftDown, @"Settings triggered text avoidance");
    [self present];
}
- (void)checkSettings {
    checking = YES;
    avoidWriting = YES;
    liveInput = YES;
    size = 113;
    ballSize = 19;
    deadline = animation = -1;
    timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_resume(timer);
    panel = overlay(NSStatusWindowLevel + 1);
    pin = overlay(NSStatusWindowLevel + 2);
    if (!getenv("OWL_ATLAS")) {
        renderer = [Renderer new];
        checkWindow(renderer != nil, @"Metal unavailable");
    }
    sprite = renderer ? renderer.layer : [CALayer layer];
    [panel.contentView.layer addSublayer:sprite];
    decor = [[Decorations alloc] initIn:panel.contentView.layer hotspot:pin.contentView.layer];
    plainBall = decor.marker.contents;
    decor.realBall = renderer != nil;
    if (renderer)
        decor.marker.contents = nil;
    decor.showDot = decor.showEffects = YES;
    replayClock = CACurrentMediaTime();
    [self reset];
    [self buildSettings];
    checkWindow(behavior.stories && behavior.reactions && !behavior.fullScreen && !behavior.presentation,
                @"New features changed the default visibility");
    behavior.lastID = @"local.test.player";
    behavior.lastName = @"Video Player";
    [behavior display:settings];
    settings.exception.state = YES;
    [settings edited:settings.exception];
    checkWindow([behavior shouldPause:@"local.test.player" full:NO mirrored:NO] &&
                    ![behavior shouldPause:@"local.test.other" full:NO mirrored:NO],
                @"App rule escaped its scope");
    settings.fullScreen.state = YES;
    settings.presentation.state = YES;
    settings.reactions.state = NO;
    [settings edited:settings.fullScreen];
    checkWindow([behavior shouldPause:nil full:YES mirrored:NO] &&
                    [behavior shouldPause:nil full:NO mirrored:YES] && !settings.scene.reactions,
                @"Missing behavior rules");
    [behavior change:OwlClearApps from:settings];
    checkWindow(!behavior.blocked.count, @"Could not clear app rule");
    [behavior change:OwlDefaults from:settings];
    checkWindow(settings.scene.reactions && !behavior.presentation && !behavior.fullScreen,
                @"Incorrect defaults");
    [self installLocalPointerMonitor];
    NSWindow *w = settings.window;
    w.alphaValue = 0;
    w.ignoresMouseEvents = YES;
    [w orderFrontRegardless];
    [w.contentView layoutSubtreeIfNeeded];
    checkWindow(w.acceptsMouseMovedEvents && !w.keyWindow, @"Settings must receive passive movement");
    checkWindow([w.title isEqualToString:@"Settings"] &&
                    [settings.ballSlider.accessibilityLabel isEqualToString:@"Ball diameter"],
                @"Settings language changed with locale");
    [self sendTest:NSEventTypeMouseMoved point:NSMakePoint(38, 190)];
    for (int i = 0; i < 50; i++) {
        replayClock += .04;
        [self present];
    }
    double x = lastOrigin.x;
    [self sendTest:NSEventTypeMouseMoved point:NSMakePoint(630, 190)];
    for (int i = 0; i < 16; i++) {
        replayClock += .04;
        [self present];
    }
    checkWindow(lastOrigin.x > x + 65, @"The character froze inside Settings");
    checkWindow(NSEqualPoints(destination(), lastPointer), @"Local movement lost the destination");
    NSPoint center = decor.marker.superlayer.position;
    checkWindow(hypot(pin.frame.origin.x + center.x - lastPointer.x,
                      pin.frame.origin.y + center.y - lastPointer.y) < .001,
                @"The active marker stopped at the window edge");

    // Let the same app sleep under Settings, then wake it with a real
    // switch. Hiding the ball must not disconnect the character.
    for (int i = 0; i < 3; i++) {
        replayClock += i == 0 ? 21 : 3;
        [self present];
    }
    checkWindow(deadline < 0 && lastClip == 9, @"Expected a settled nap in Settings");
    NSSwitch *dot = settings.dot;
    NSPoint toggle = [dot convertPoint:NSMakePoint(NSMidX(dot.bounds), NSMidY(dot.bounds)) toView:nil];
    [self sendTest:NSEventTypeLeftMouseDown point:toggle];
    [self sendTest:NSEventTypeLeftMouseUp point:toggle];
    checkWindow(!settingsPress && !decor.showDot && deadline > 0 && lastClip != 9,
                @"Switch did not wake the companion or lost its own action");
    [self sendTest:NSEventTypeMouseMoved point:NSMakePoint(265, 300)];
    checkWindow(NSEqualPoints(destination(), lastPointer), @"Hiding the ball stopped pursuit");
    [self sendTest:NSEventTypeLeftMouseDown point:toggle];
    [self sendTest:NSEventTypeLeftMouseUp point:toggle];
    checkWindow(decor.showDot && !settingsPress, @"Second switch click was lost");

    // Exercise a native slider. The mouse controller must never swallow the
    // events that AppKit needs to edit the diameter and end tracking.
    NSSlider *slider = settings.ballSlider;
    NSPoint from = [slider convertPoint:NSMakePoint(55, NSMidY(slider.bounds)) toView:nil];
    NSPoint end = [slider convertPoint:NSMakePoint(266, NSMidY(slider.bounds)) toView:nil];
    [self sendTest:NSEventTypeLeftMouseDown point:from];
    checkWindow(settingsPress, @"Missing local press");
    [self sendTest:NSEventTypeLeftMouseDragged point:end];
    checkWindow(settingsPress && slider.doubleValue > 37 && ballSize == 19,
                @"Missing preview or premature resize");
    [self sendTest:NSEventTypeLeftMouseUp point:end];
    checkWindow(!settingsPress && ballSize == slider.integerValue && size == 113,
                @"Slider failed to commit the independent ball size");
    [self sendTest:NSEventTypeMouseMoved point:NSMakePoint(230, 290)];
    checkWindow(!settingsPress && lastClip != 7, @"Stuck holding the ball after release");

    // A settings control can consume its own up event. Test both a mouse
    // departure and the case where the window closes under the pointer.
    [self pointerEvent:pointer(w, NSEventTypeLeftMouseDown, from) local:YES];
    [self pointerEvent:pointer(w, NSEventTypeMouseMoved, NSMakePoint(-26, 245)) local:NO];
    checkWindow(!settingsPress && NSEqualPoints(destination(), lastPointer), @"Lost global handoff");
    int count = inputs;
    paused = YES;
    [self pointerEvent:pointer(w, NSEventTypeMouseMoved, from) local:YES];
    paused = NO;
    inMenu = YES;
    [self pointerEvent:pointer(w, NSEventTypeLeftMouseDown, from) local:YES];
    inMenu = NO;
    [self pointerEvent:pointer(pin, NSEventTypeLeftMouseDown, from) local:YES];
    checkWindow(inputs == count, @"Menus, other panels or pause generated input");
    OwlScene *scene = settings.scene;
    size = 139;
    ballSize = 24;
    [self refreshSettings];
    w.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
    [w makeFirstResponder:nil];
    [w invalidateCursorRectsForView:scene];
    // Let AppKit finish its own slider release before capturing the
    // rehearsal. The fixture's independent animation clock remains fixed.
    [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.45]];
    NSButton *start = (NSButton *)[scene viewWithTag:1], *next = (NSButton *)[scene viewWithTag:2];
    NSButton *speed = (NSButton *)[scene viewWithTag:3];
    checkWindow(start && next && [speed.title isEqualToString:@"0.5×"], @"Missing preview controls");
    [scene preview:start];
    checkWindow(scene.playing && paused && !panel.visible && !pin.visible, @"Second desktop actor");
    for (int i = 0; i < 6; i++) {
        [scene preview:next];
        replayClock += i == 5 ? 2.92 : .92;
        PlayFrame f = play_frame(replayClock, size, ballSize, 0, 1);
        checkWindow(f.output.frame >= 180 && f.output.frame < 324, @"Preview skipped an expression");
        [scene paintScene];
    }
    [scene saveRehearsal];
    NSPoint testPoint = [scene convertPoint:NSMakePoint(136, 386) toView:nil];
    [self pointerEvent:pointer(w, NSEventTypeLeftMouseDown, testPoint) local:YES];
    replayClock += .28;
    PlayFrame kick = play_frame(replayClock, size, ballSize, 0, 1);
    checkWindow(kick.output.frame < 180 && inputs == count, @"Manual play did not override the demo");
    [scene preview:speed];
    checkWindow([speed.title isEqualToString:@"1×"], @"Speed toggle lost");
    [self pointerEvent:pointer(w, NSEventTypeLeftMouseUp, testPoint) local:YES];
    [scene preview:start];
    checkWindow(!scene.playing && !paused && !previewPause, @"Preview stranded the desktop");
    manualPause = YES;
    [self syncPause];
    [scene preview:start];
    [scene stop];
    checkWindow(paused && manualPause, @"Preview overrode a deliberate pause");
    manualPause = NO;
    [self syncPause];
    commands = YES;
    command_mode(1);
    NSPoint old = destination();
    [self sendTest:NSEventTypeMouseMoved point:NSMakePoint(150, 210)];
    checkWindow(NSEqualPoints(destination(), old), @"Local hover issued a command");
    [self pointerEvent:pointer(w, NSEventTypeLeftMouseDown, from) local:YES];
    checkWindow(settingsPress && NSEqualPoints(destination(), lastPointer), @"Order lost");
    [w close];
    checkWindow(!settingsPress && !w.visible, @"Closing Settings stranded a hold");
    [NSEvent removeMonitor:localPointer];
    dispatch_source_cancel(timer);
    printf("PASS: %s English Settings, behavior, app rules, playfield, six acts, speed, movement, wake, "
           "switches, slider, release, pause, orders and close.\n",
           renderer ? "Metal" : "Atlas");
}
@end

int main(void) {
    @autoreleasepool {
        alarm(12);
        setenv("OWL_SMOKE", "1", 1);
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        [[Owl new] checkSettings];
    }
    return 0;
}

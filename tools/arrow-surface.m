// Manual companion to arrow-check.m. Exercise the shipping small surface
// without synthesizing events, moving the pointer or showing a second owl.
#import "../apps/macos/src/mac.m"

// The count is returned immediately. Report the first observed frame at
// which the WindowServer status also reflects that change. Test-only waits.
static BOOL verifyRelease(OwlArrowControl *a, const char *label) {
    BOOL onReturn = a->visible();
    if (a->held || a->background || a->verifyAt > 0 || a->unavailable) {
        fprintf(stderr, "%s: unbalanced release, held=%d property=%d pending=%d failure=%d\n", label, a->held,
                a->background, a->verifyAt > 0, (int)a->fault);
        return NO;
    }
    usleep(12000);
    BOOL first = a->visible();
    if (!first)
        usleep(28000);
    BOOL result = a->visible();
    printf("%s: balanced, visible at return %d, after 12ms %d, final %d\n", label, onReturn, first, result);
    fflush(stdout);
    return result;
}

@interface Owl (ArrowFixture)
- (int)checkSurface:(BOOL)orders;
@end

@implementation Owl (ArrowFixture)
- (int)checkSurface:(BOOL)orders {
    preparePointers();
    if (!resolveArrow(&arrow))
        return 78;
    size = 113;
    ballSize = 19;
    deadline = animation = -1;
    commands = orders;
    arrowEnabled = YES;
    timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_resume(timer);
    panel = overlay(NSStatusWindowLevel + 1);
    panel.alphaValue = 0;
    pin = overlay(NSStatusWindowLevel + 2);
    [self trackBallWindow:pin];
    if (!getenv("OWL_ATLAS")) {
        renderer = [Renderer new];
        if (!renderer)
            return 2;
    }
    sprite = renderer ? renderer.layer : [CALayer layer];
    [panel.contentView.layer addSublayer:sprite];
    decor = [[Decorations alloc] initIn:panel.contentView.layer hotspot:pin.contentView.layer];
    plainBall = decor.marker.contents;
    decor.realBall = renderer != nil;
    if (renderer)
        decor.marker.contents = nil;
    decor.showDot = YES;
    __block BOOL moved = NO, waiting = NO, queued = NO;
    monitor = [NSEvent
        addGlobalMonitorForEventsMatchingMask:NSEventMaskMouseMoved
                                      handler:^(NSEvent *e) {
                                          moved = YES;
                                          if (!waiting || queued)
                                              return;
                                          queued = YES;
                                          dispatch_after(
                                              dispatch_time(DISPATCH_TIME_NOW, 160 * NSEC_PER_MSEC),
                                              dispatch_get_main_queue(), ^{
                                                  queued = NO;
                                                  if (waiting && ordinaryArrow(NSCursor.currentSystemCursor))
                                                      CFRunLoopStop(CFRunLoopGetMain());
                                              });
                                      }];
    @try {
        if (monitor && (!ordinaryArrow(NSCursor.currentSystemCursor) || !arrow.visible())) {
            waiting = YES;
            puts("Waiting for the next ordinary arrow.");
            fflush(stdout);
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 50, false);
            waiting = NO;
            moved = NO;
        }
        if (!monitor || !ordinaryArrow(NSCursor.currentSystemCursor) || !arrow.visible()) {
            fprintf(stderr, "Not ready, monitor=%d exact=%d visible=%d\n", monitor != nil,
                    ordinaryArrow(NSCursor.currentSystemCursor), arrow.visible());
            return 75;
        }
        [self reset];
        [CATransaction flush];
        // A bare CFRunLoop does not dispatch AppKit's internal occlusion
        // notifications. Let the application's own event queue settle.
        NSWindow *ball = orders ? cursorPanel : pin;
        NSDate *limit = [NSDate dateWithTimeIntervalSinceNow:.2];
        while (!(ball.occlusionState & NSWindowOcclusionStateVisible) && limit.timeIntervalSinceNow > 0) {
            NSEvent *event = [NSApp nextEventMatchingMask:NSEventMaskAny
                                                untilDate:limit
                                                   inMode:NSDefaultRunLoopMode
                                                  dequeue:YES];
            if (!event)
                break;
            [NSApp sendEvent:event];
            [NSApp updateWindows];
        }
        NSPoint hot = NSEvent.mouseLocation;
        if (moved || !NSEqualPoints(lastPointer, hot) || !ordinaryArrow(NSCursor.currentSystemCursor)) {
            fprintf(stderr, "Pointer changed, moved=%d same=%d exact=%d\n", moved,
                    NSEqualPoints(lastPointer, hot), ordinaryArrow(NSCursor.currentSystemCursor));
            return 75;
        }
        CALayer *host = orders ? cursorDot : decor.marker;
        if (!ball.ignoresMouseEvents || ball.canBecomeKeyWindow || host.hidden || frame < 0 || arrow.held)
            return 3;
        liveInput = YES;
        [self sampleCurrentPointer];
        if (!arrowArmed)
            return 75;
        [self present];
        if (arrow.verifyAt > 0) {
            usleep(30000);
            [self present];
        }
        if (!arrow.held || arrow.visible() || arrow.verifyAt > 0) {
            fprintf(stderr,
                    "Not covered, visible=%d active=%d occluded=%d frame=%d armed=%d unavailable=%d "
                    "standard=%d\n",
                    ball.visible, ball.isOnActiveSpace,
                    !(ball.occlusionState & NSWindowOcclusionStateVisible), frame, arrowArmed,
                    arrow.unavailable, ordinaryArrow(NSCursor.currentSystemCursor));
            return 4;
        }
        usleep(12000);
        if (arrow.visible())
            return 5;
        Output p = {.hot_x = hot.x, .hot_y = hot.y};
        [self syncArrow:NSCursor.IBeamCursor visible:YES output:p];
        if (!verifyRelease(&arrow, "text"))
            return 6;
        if (!NSEqualPoints(hot, NSEvent.mouseLocation) || !ordinaryArrow(NSCursor.currentSystemCursor))
            return 75;
        [self syncArrow:NSCursor.currentSystemCursor visible:YES output:p];
        if (arrow.verifyAt > 0) {
            usleep(30000);
            [self syncArrow:NSCursor.currentSystemCursor visible:YES output:p];
        }
        if (!arrow.held || arrow.visible() || arrow.verifyAt > 0)
            return 7;
        decor.showDot = NO;
        show_marble(0);
        [self present];
        if (!verifyRelease(&arrow, "disabled") || !host.hidden)
            return 8;
        decor.showDot = YES;
        show_marble(1);
        [self physicalPointer];
        frame = -1;
        [self syncArrow:NSCursor.currentSystemCursor visible:YES output:p];
        if (arrow.held || !arrow.visible())
            return 9;
        [self standDownArrow];
        if (arrowArmed || arrow.held || arrow.background || !arrow.visible())
            return 10;
        printf("PASS: %s %s, live ball, text, disabled ball, stale frame, visible on exit.\n",
               renderer ? "Metal" : "Atlas", orders ? "orders" : "follow");
    } @finally {
        [self standDownArrow];
        [pin orderOut:nil];
        [cursorPanel orderOut:nil];
        [panel orderOut:nil];
        if (monitor)
            [NSEvent removeMonitor:monitor];
        dispatch_source_cancel(timer);
        [NSNotificationCenter.defaultCenter removeObserver:self];
    }
    return 0;
}
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2 || (strcmp(argv[1], "--follow") && strcmp(argv[1], "--orders")))
            return 64;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        [NSApp finishLaunching];
        return [[Owl new] checkSurface:!strcmp(argv[1], "--orders")];
    }
}

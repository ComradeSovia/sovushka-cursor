#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import "gpu.h"
#import "decorations.h"
#import "writing.h"
#import "codex.h"
#import "cursor.h"
#import "arrow.h"
#import <mach/mach.h>
#import <mach/mach_vm.h>
#import <sys/resource.h>
#import <sys/file.h>
#import <unistd.h>
typedef struct {
    double x, y, next;
    int frame, clip;
    double hot_x, hot_y;
    int effect, actor, advance;
    float guide, pulse, trail;
    double goal_x, goal_y;
    int hidden;
    float ball_x, ball_y, squash, spin[4], radius, opacity, echo_x, echo_y, echo, echo_yaw, form[4];
} Output;
_Static_assert(sizeof(Output) == 160, "Output must match Rust");
extern void reserve_text(double, double, double, double);
extern void text_press(void);
extern void obstacle_event(int, double, double, double, double, double);
extern int popup_active(double);
extern void focus_text(double, double, double, double, double, double, double);
extern void typing_activity(double);
extern void reset_motion(void);
extern void command_mode(int);
extern void show_marble(int);
extern void anchor_marble(int);
extern void ball_diameter(double);
extern void cursor_shape(unsigned char, double);
extern NSPoint destination(void);
extern Output sample_frame(double, double, double, double, double, double);
extern int input_event(int, double, double, double);
extern int pixels(double, double);
// AppKit can absorb exceptions raised in launch callbacks. A diagnostic
// failure must exit the invisible fixture so no event loop is left behind.
static void checkWindow(BOOL ok, NSString *message) {
    if (!ok) {
        fprintf(stderr, "Sovushka check failed: %s\n", message.UTF8String);
        exit(3);
    }
}
// The NSEvent owns the borrowed Quartz event for this callback. Both paths
// return global AppKit points, including fractional and negative coordinates.
// Reading the current mouse here can turn an older queued press into a later move.
static NSPoint mouseEventPoint(NSEvent *event) {
    CGEventRef raw = event.CGEvent;
    if (raw)
        return CGEventGetUnflippedLocation(raw);
    NSPoint location = event.locationInWindow;
    return event.window ? [event.window convertPointToScreen:location] : location;
}

static double now(void) { return CACurrentMediaTime(); }
static double cpu(void) {
    struct rusage r;
    getrusage(RUSAGE_SELF, &r);
    return r.ru_utime.tv_sec + r.ru_stime.tv_sec + (r.ru_utime.tv_usec + r.ru_stime.tv_usec) * 1e-6;
}
static double begin, cold, baseCpu, delay[65536], cost[65536], peak, internal;
static int samples, submits, pins, draws, wakes, inputs, mode, hz;
static double privatePeak, slowestSubmit, slowestAcquisition, waitAtSlowestSubmit;
static int slides, blinks, kicks, taps;
static uint64_t initialWakeups;
static uint64_t interrupts(void) {
    task_power_info_data_t p = {};
    mach_msg_type_number_t n = TASK_POWER_INFO_COUNT;
    task_info(mach_task_self(), TASK_POWER_INFO, (task_info_t)&p, &n);
    return p.task_interrupt_wakeups;
}
// Diagnostics only. The steady application never walks VM regions. Region
// queries may return a Mach send right. Release it before reading the next one.
static void memory(void) {
    mach_vm_address_t a = 0;
    uint64_t pages = 0;
    for (;;) {
        mach_vm_size_t length = 0;
        vm_region_top_info_data_t info = {};
        mach_msg_type_number_t count = VM_REGION_TOP_INFO_COUNT;
        mach_port_t object = MACH_PORT_NULL;
        kern_return_t result = mach_vm_region(mach_task_self(), &a, &length, VM_REGION_TOP_INFO,
                                              (vm_region_info_t)&info, &count, &object);
        if (MACH_PORT_VALID(object))
            mach_port_deallocate(mach_task_self(), object);
        if (result != KERN_SUCCESS || length == 0 || a + length <= a)
            break;
        pages += info.private_pages_resident;
        a += length;
    }
    privatePeak = fmax(privatePeak, pages * vm_page_size / 1048576.);
    task_vm_info_data_t vm = {};
    mach_msg_type_number_t n = TASK_VM_INFO_COUNT;
    if (!task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&vm, &n)) {
        peak = fmax(peak, vm.phys_footprint / 1048576.);
        internal = fmax(internal, vm.internal / 1048576.);
    }
}
static int compare(const void *a, const void *b) {
    double x = *(double *)a, y = *(double *)b;
    return (x > y) - (x < y);
}
static void finish(void) {
    double elapsed = now() - begin, percent = (cpu() - baseCpu) * 100 / elapsed;
    memory();
    qsort(delay, samples, sizeof(double), compare);
    qsort(cost, samples, sizeof(double), compare);
    printf("mode,seconds,hz,scale,cold_ms,inputs,cpu_percent,footprint_MiB,internal_MiB,positions,frames,"
           "timer_callbacks,samples,p50_ms,p95_ms,p99_ms,submit_p95_ms,private_resident_MiB,interrupt_"
           "wakeups,submit_p50_ms,submit_p99_ms,hotspot_positions,max_submit_ms,max_acquire_ms,acquire_at_"
           "max_submit_ms,slides,warps,kicks,taps\n");
    printf("%d,%.4f,%d,%.1f,%.2f,%d,%.4f,%.3f,%.3f,%d,%d,%d,%d,%.4f,%.4f,%.4f,%.4f,%.3f,%llu,%.4f,%.4f,%d,%."
           "4f,%.4f,%.4f,%d,%d,%d,%d\n",
           mode, elapsed, hz, NSScreen.mainScreen.backingScaleFactor, cold, inputs, percent, peak, internal,
           submits, draws, wakes, samples, delay[samples / 2], delay[samples * 95 / 100],
           delay[samples * 99 / 100], cost[samples * 95 / 100], privatePeak,
           (unsigned long long)(interrupts() - initialWakeups), cost[samples / 2], cost[samples * 99 / 100],
           pins, slowestSubmit, slowestAcquisition, waitAtSlowestSubmit, slides, blinks, kicks, taps);
    fflush(stdout);
    [NSApp terminate:nil];
}
// All Cocoa objects and callbacks live on the main queue. ARC retains the panel,
// menu and monitors. The atlas owns a decoded premultiplied backing store.
// AppKit owns both passive surfaces through the main-thread delegate. They
// are intentionally independent, so moving a distant aim point cannot move
// the courier and an animation tick cannot drag the red marker with it.
@interface OwlPanel : NSPanel
@end
@implementation OwlPanel
- (BOOL)canBecomeKeyWindow {
    return NO;
}
- (BOOL)canBecomeMainWindow {
    return NO;
}
@end

static NSWindow *overlay(NSInteger level) {
    OwlPanel *window = [[OwlPanel alloc]
        initWithContentRect:NSMakeRect(0, 0, 72, 72)
                  styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
                    backing:NSBackingStoreBuffered
                      defer:NO];
    if ((mode && mode != 5) || getenv("OWL_SMOKE"))
        window.alphaValue = 0.;
    window.hidesOnDeactivate = NO;
    window.canHide = NO;
    window.excludedFromWindowsMenu = YES;
    window.animationBehavior = NSWindowAnimationBehaviorNone;
    window.movable = NO;
    window.opaque = NO;
    window.backgroundColor = NSColor.clearColor;
    window.hasShadow = NO;
    window.ignoresMouseEvents = YES;
    window.level = level;
    window.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                                NSWindowCollectionBehaviorFullScreenAuxiliary |
                                NSWindowCollectionBehaviorStationary | NSWindowCollectionBehaviorIgnoresCycle;
    window.contentView.wantsLayer = YES;
    if (@available(macOS 13.0, *))
        window.collectionBehavior |= NSWindowCollectionBehaviorCanJoinAllApplications;
    return window;
}
#import "settings.h"
#import "menu.h"
#import "behavior.h"
@interface Owl : NSObject <NSApplicationDelegate, NSMenuDelegate>
- (void)selectionActivity:(AXObserverRef)source;
- (void)popup:(BOOL)open element:(AXUIElementRef)menu observer:(AXObserverRef)source;
@end
static void selectionChanged(AXObserverRef observer, AXUIElementRef element, CFStringRef name, void *owner) {
    Owl *owl = (__bridge Owl *)owner;
    if (CFEqual(name, kAXMenuOpenedNotification) || CFEqual(name, kAXMenuClosedNotification))
        [owl popup:CFEqual(name, kAXMenuOpenedNotification) element:element observer:observer];
    else
        [owl selectionActivity:observer];
}
@implementation Owl {
    Renderer *renderer;
    Decorations *decor;
    CGFloat margin;
    int lastEffect;
    int lastSwipe;
    double lastGesture;
    NSWindow *echoPanel;
    CALayer *echoLayer;
    NSRect lastEcho;
    OwlSettings *settings;
    OwlBehavior *behavior;
    OwlArrowControl arrow;
    BOOL arrowEnabled, arrowArmed, inMenu, pendingPointerSnapshot, settingsPress;
    BOOL replacementObserved, restoreObserved, unavailableObserved, switchesObserved;
    OwlCodexAccess *codex;
    BOOL codexEnabled, codexFieldSeen, codexCaretSeen;
    NSWindow *panel, *pin, *cursorPanel;
    CALayer *cursorDot;
    BOOL commands, cursorPlaced, refreshOrder, panelCovered;
    BOOL avoidWriting, trusted, probing, writing, exactCaret, haveClick, pressHint;
    BOOL leftDown, selecting, liveInput, trackingWritingPointer;
    BOOL appearanceObserver, menuVisible;
    NSUInteger popupGeneration;
    NSUInteger writingGeneration, observerGeneration;
    AXObserverRef selectionSource;
    pid_t observedPID;
    double lastDeparture, tentativeUntil, shapeUntil, shapeRead;
    double probeAt, nextProbe, insertionAt, hintAt;
    NSPoint insertionPoint, textPoint, lastPointer, writingOrigin;
    CGRect textZone, rememberedLine;
    NSScreen *textScreen;
    NSPoint cursorOrigin, maskedPoint;
    id plainBall;
    BOOL maskedBall;
    CGFloat radius;
    NSStatusItem *status;
    OwlMenu *services;
    CALayer *sprite;
    id baseAtlas, actingAtlas;
    id monitor, localPointer, keys;
    NSArray<NSScreen *> *screens;
    NSScreen *screen;
    dispatch_source_t timer, driver;
    double size, ballSize, inputFrame, deadline, received, animation, renderScale;
    NSPoint lastOrigin, lastPin;
    int resolution, frame, lastClip;
    BOOL paused, locked, pending, checking, placed, pinned;
    BOOL manualPause, previewPause, automaticPause;
    unsigned suspension;
}
// Diagnostic builds report one capability transition per launch. No
// positions, application identities, timing or input events are recorded.
- (void)checkArrowStatus {
    if (arrow.held && !arrow.verifyAt && !arrow.unavailable && !replacementObserved) {
        replacementObserved = YES;
        if (getenv("OWL_ARROW_STATUS")) {
            puts("Visible ball with standard arrow hidden");
            fflush(stdout);
        }
    } else if (replacementObserved && !restoreObserved && !arrow.held && !arrow.background && arrow.visible &&
               arrow.visible()) {
        restoreObserved = YES;
        if (getenv("OWL_ARROW_STATUS")) {
            puts("Standard arrow released and pointer visible");
            fflush(stdout);
        }
    }
    if (arrow.verified >= 5 && !switchesObserved) {
        switchesObserved = YES;
        if (getenv("OWL_ARROW_STATUS")) {
            puts("Five standard arrow replacements confirmed");
            fflush(stdout);
        }
    }
    if (arrow.unavailable && !unavailableObserved) {
        unavailableObserved = YES;
        if (getenv("OWL_ARROW_STATUS")) {
            printf("Arrow replacement unavailable (%u)\n", (unsigned)arrow.fault);
            fflush(stdout);
        }
    }
}
- (void)standDownArrow {
    arrowArmed = NO;
    uncoverArrow(&arrow);
    [self checkArrowStatus];
}
// The pointer belongs to the provider of the live ball, not the goal.
// A move to another Space, typing, dismissal, or a failed draw revokes
// coverage. Reacquisition requires a current pointer event or snapshot.
- (void)syncArrow:(NSCursor *)cursor visible:(BOOL)showBall output:(Output)p {
    if (!arrowEnabled || !arrowArmed || !liveInput || !monitor || !showBall || paused || locked || writing ||
        inMenu || menuVisible || frame < 0 || refreshOrder || arrow.unavailable) {
        uncoverArrow(&arrow);
        [self checkArrowStatus];
        return;
    }
    NSWindow *window = commands ? cursorPanel : pin;
    CALayer *host = commands ? cursorDot : decor.marker;
    NSPoint location = NSMakePoint(p.hot_x, p.hot_y);
    BOOL showing =
        window.isVisible && window.isOnActiveSpace && window.alphaValue > 0 &&
        (window.occlusionState & NSWindowOcclusionStateVisible) && window.contentView.layer.opacity > 0 &&
        !host.hidden && host.opacity > 0 &&
        (host.contents || (renderer.lightBall && renderer.orb.superlayer == host && !renderer.orb.hidden)) &&
        NSPointInRect(location, window.frame) &&
        !(settings.window.isVisible && NSPointInRect(location, settings.window.frame));
    BOOL canCover = showing && ordinaryArrow(cursor);
    if (canCover && !arrow.held)
        [CATransaction flush];
    BOOL owned = arrow.held;
    commitArrowAt(&arrow, canCover, now());
    if (owned && canCover && !arrow.held)
        arrowArmed = NO;
    [self checkArrowStatus];
    if (arrow.unavailable) {
        [settings refreshArrow:NO available:NO];
        anchor_marble(0);
    }
}
- (void)ballOcclusion:(NSNotification *)note {
    NSWindow *window = note.object;
    if (window != (commands ? cursorPanel : pin))
        return;
    if (!(window.occlusionState & NSWindowOcclusionStateVisible))
        [self standDownArrow];
    else
        [self requestPointerSnapshot];
}
- (void)trackBallWindow:(NSWindow *)window {
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(ballOcclusion:)
                                               name:NSWindowDidChangeOcclusionStateNotification
                                             object:window];
}
- (void)physicalPointer {
    if (!paused && !locked && !inMenu && !menuVisible && decor.showDot && arrowEnabled && !arrow.unavailable)
        arrowArmed = YES;
}
// Startup and visibility changes need not involve any mouse movement. Read
// the real current position once, after AppKit has applied window ordering.
// This never posts an event or alters the cursor position.
- (void)sampleCurrentPointer {
    if (!liveInput || !monitor || paused || locked || inMenu || writing || leftDown || settingsPress ||
        NSEvent.pressedMouseButtons)
        return;
    NSPoint location = NSEvent.mouseLocation;
    if (settings.window.isVisible && NSPointInRect(location, settings.window.frame))
        [self standDownArrow];
    else
        [self physicalPointer];
    shapeRead = 0;
    shapeUntil = now() + .21;
    if (!NSEqualPoints(location, lastPointer))
        [self event:0 point:location];
    if (arrowArmed)
        [self arm:now()];
}
- (void)requestPointerSnapshot {
    if (pendingPointerSnapshot || !liveInput)
        return;
    pendingPointerSnapshot = YES;
    __weak Owl *weak = self;
    dispatch_async(dispatch_get_main_queue(), ^{
        Owl *owner = weak;
        if (!owner)
            return;
        owner->pendingPointerSnapshot = NO;
        [owner sampleCurrentPointer];
    });
}
- (void)fitAtlas:(int)n {
    // Restore the transparent margins cropped at bake time. The frame is
    // recomputed for both backing scale and size changes, independently.
    if (n <= 0)
        return;
    CGFloat x = (n == 32 ? 3 : n == 64 ? 8 : round(n * .15) - 1) / n;
    CGFloat y = (n == 32 ? 2 : round(n * .112) - 1) / n;
    CGRect canvas = CGRectMake(margin, margin, 1.5 * size, 1.5 * size);
    sprite.frame = CGRectInset(canvas, size * x, size * y);
}
- (void)loadAtlas {
    int n = pixels(size, (textScreen ?: screen).backingScaleFactor);
    if (n == resolution)
        return;
    NSString *file = [NSString stringWithFormat:@"%d.png", n];
    NSString *path = [NSBundle.mainBundle.resourcePath stringByAppendingPathComponent:file];
    if (![NSFileManager.defaultManager fileExistsAtPath:path]) {
        NSString *bin = NSProcessInfo.processInfo.arguments.firstObject.stringByDeletingLastPathComponent;
        path = [[bin stringByAppendingPathComponent:@"../../art/runtime/assets"] stringByAppendingPathComponent:file];
    }
    CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)[NSURL fileURLWithPath:path], NULL);
    NSDictionary *options = @{(__bridge NSString *)kCGImageSourceShouldCacheImmediately : @YES};
    CGImageRef img = src ? CGImageSourceCreateImageAtIndex(src, 0, (__bridge CFDictionaryRef)options) : NULL;
    if (!img) {
        NSLog(@"Missing atlas %@", path);
        exit(1);
    }
    // ImageIO decodes once into native storage. Retain the immutable image in CA.
    CGImageAlphaInfo alpha = CGImageGetAlphaInfo(img);
    if (alpha == kCGImageAlphaPremultipliedFirst || alpha == kCGImageAlphaPremultipliedLast) {
        sprite.contents = (__bridge id)img;
    } else {
        size_t w = CGImageGetWidth(img), h = CGImageGetHeight(img);
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(
            NULL, w, h, 8, w * 4, cs, kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
        CGContextDrawImage(ctx, CGRectMake(0, 0, w, h), img);
        CGImageRef surface = CGBitmapContextCreateImage(ctx);
        sprite.contents = (__bridge id)surface;
        CGImageRelease(surface);
        CGContextRelease(ctx);
        CGColorSpaceRelease(cs);
    }
    CGImageRelease(img);
    CFRelease(src);
    baseAtlas = sprite.contents;
    if (!actingAtlas)
        actingAtlas = loadArtwork(@"acting.png");
    [self fitAtlas:n];
    resolution = n;
    frame = -1;
}
- (void)selectCell:(int)index {
    if (index >= 180 && actingAtlas) {
        int cell = index - 180;
        if (sprite.contents != actingAtlas) {
            sprite.contents = actingAtlas;
        }
        sprite.frame = CGRectMake(margin, margin, 1.5 * size, 1.5 * size);
        sprite.contentsRect = CGRectMake((cell % 12) / 12., (11 - cell / 12) / 12., 1. / 12., 1. / 12.);
    } else {
        if (sprite.contents != baseAtlas) {
            sprite.contents = baseAtlas;
            [self fitAtlas:resolution];
        }
        int cell = index < 180 ? index : 0;
        sprite.contentsRect = CGRectMake((cell % 12) / 12., (14 - cell / 12) / 15., 1. / 12., 1. / 15.);
    }
}
- (void)arm:(double)when {
    if (deadline == when)
        return;
    deadline = when;
    dispatch_source_set_timer(timer,
                              when < 0
                                  ? DISPATCH_TIME_FOREVER
                                  : dispatch_time(DISPATCH_TIME_NOW, (int64_t)(fmax(0, when - now()) * 1e9)),
                              DISPATCH_TIME_FOREVER, 0);
}
// Movement releases the seat immediately, but the same editor may still
// own focus. Keep only the last rectangle, never any text or AX reference.
// All state is main-queue owned. Expire every pending query on departure.
- (void)leaveWriting {
    ++writingGeneration;
    insertionAt = probeAt = nextProbe = hintAt = 0;
    lastDeparture = now();
    haveClick = pressHint = trackingWritingPointer = NO;
    if (writing) {
        writing = NO;
        exactCaret = NO;
        textScreen = nil;
        textZone = CGRectNull;
        reserve_text(0, 0, 0, 0);
        animation = -1;
    }
}
- (void)clearWriting {
    [self leaveWriting];
    rememberedLine = CGRectNull;
    tentativeUntil = 0;
    textPoint = insertionPoint = NSZeroPoint;
}
// Anchor at the pointer, not the caret. Keystrokes and asynchronous layout
// updates must never reset the distance accumulated by a slow mouse move.
- (void)trackWritingPointer:(NSPoint)point {
    if (!trackingWritingPointer) {
        writingOrigin = point;
        trackingWritingPointer = YES;
    }
}
- (void)protectCaret:(CGRect)box exact:(BOOL)exact {
    if (!validCaret(box))
        return;
    CGPoint p = CGPointMake(CGRectGetMidX(box), CGRectGetMidY(box));
    for (NSScreen *display in screens) {
        if (!NSPointInRect(p, display.frame))
            continue;
        CGRect z = candidateZone(box, display.frame);
        if (!writing) {
            [self trackWritingPointer:lastPointer];
            animation = -1;
            writing = YES;
        }
        textScreen = display;
        rememberedLine = box;
        tentativeUntil = 0;
        textZone = z;
        textPoint = p;
        exactCaret = exact;
        focus_text(CGRectGetMinX(z), CGRectGetMinY(z), CGRectGetMaxX(z), CGRectGetMaxY(z), p.x, p.y, now());
        return;
    }
}
- (void)protectCaret:(CGRect)box {
    [self protectCaret:box exact:YES];
}
// One pending trailing read. Rapid keys, including repeats, cannot create a
// work queue. The short delay lets the editor update its selection first.
- (void)requestCaret:(double)t {
    if (!trusted || paused || locked || !avoidWriting)
        return;
    [self trackWritingPointer:lastPointer];
    double due = fmax(t + .026, nextProbe);
    if (!probeAt || due < probeAt)
        probeAt = due;
    if (!probing && (deadline < 0 || deadline > probeAt))
        [self arm:probeAt];
}
- (void)applyTextInfo:(TextInfo)info {
    if (info.excluded) {
        [self clearWriting];
        return;
    }
    CGFloat top = NSMaxY(screens.firstObject.frame);
    if (validCaret(info.caret)) {
        [self protectCaret:appCaret(info.caret, top)];
    } else if (info.editor && !exactCaret) {
        CGRect field = CGRectIsNull(info.field) ? CGRectNull : appCaret(info.field, top);
        CGPoint point = writing || validCaret(rememberedLine) ? textPoint
                        : haveClick                           ? insertionPoint
                                                              : lastPointer;
        [self protectCaret:estimatedLine(point, field) exact:NO];
    }
}
- (void)locateCaret:(double)t {
    probeAt = 0;
    if (!trusted || !avoidWriting || paused || locked || probing)
        return;
    pid_t pid = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
    if (pid <= 0 || pid == getpid())
        return;
    NSUInteger generation = writingGeneration;
    nextProbe = t + .075;
    probing = YES;
    __weak Owl *weak = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
        TextInfo info = insertionBounds(pid);
        dispatch_async(dispatch_get_main_queue(), ^{
            Owl *o = weak;
            if (!o)
                return;
            o->probing = NO;
            if (o->locked || o->paused || !o->avoidWriting || !o->trusted)
                return;
            if (generation == o->writingGeneration &&
                NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == pid) {
                BOOL before = o->writing;
                if ((!o->codexFieldSeen || (!o->codexCaretSeen && validCaret(info.caret))) &&
                    getenv("OWL_ACCESS_STATUS") && info.editor &&
                    codexApplication(NSWorkspace.sharedWorkspace.frontmostApplication)) {
                    // Report capabilities only once. No timing, data, geometry,
                    // identifiers or input events are written to the log.
                    if (!o->codexFieldSeen) {
                        o->codexFieldSeen = YES;
                        puts("Codex editor available");
                    }
                    if (!o->codexCaretSeen && validCaret(info.caret)) {
                        o->codexCaretSeen = YES;
                        puts("Codex insertion point available");
                    }
                    fflush(stdout);
                }
                [o applyTextInfo:info];
                if (before != o->writing || (o->writing && o->deadline < 0))
                    [o arm:now()];
            }
            // If another key arrived during a slow AX call it owns exactly
            // one trailing deadline, even when the previous generation expired.
            if (o->probeAt > 0 && (o->deadline < 0 || o->deadline > o->probeAt))
                [o arm:fmax(o->probeAt, now())];
        });
    });
}
- (void)sourceChanged:(NSNotification *)note {
    // Switching between a keyboard layout and an IME does not end an edit.
    if (writing)
        [self requestCaret:now()];
}
- (void)pointerContextChanged {
    if (newArrowContext(&arrow)) {
        anchor_marble(arrowEnabled);
        [settings refreshArrow:arrowEnabled available:YES];
    }
}
- (void)frontChanged:(NSNotification *)note {
    [self standDownArrow];
    BOOL active = writing || menuVisible;
    [self discardObstacles];
    [self clearWriting];
    if (liveInput && note) {
        [self updateAutomaticPause];
        [self pointerContextChanged];
        if (!(NSEvent.pressedMouseButtons & 1)) {
            [self finishSettingsPress];
            leftDown = selecting = NO;
        }
        [self updateAccess];
        [self requestPointerSnapshot];
    }
    if (active && !paused && !locked)
        [self arm:now()];
}
- (void)keyActivity {
    [self standDownArrow];
    if (menuVisible && !popup_active(now()))
        [self discardObstacles];
    if (paused || locked || menuVisible)
        return;
    double t = now();
    typing_activity(t);
    if (avoidWriting && !leftDown) {
        if (tentativeUntil > 0 && t > tentativeUntil)
            [self clearWriting];
        hintAt = t;
        if (!writing && validCaret(rememberedLine))
            [self protectCaret:rememberedLine exact:NO];
        [self requestCaret:t];
    }
    if (deadline < 0 || deadline > t + .04 || lastClip == 9)
        [self arm:t];
}
- (void)considerInsertion:(NSPoint)p {
    if (!avoidWriting || paused || locked)
        return;
    // A single hint slot is also available on Macs without AX access.
    // Probe again after focus delivery, before the next physical character.
    [self trackWritingPointer:p];
    haveClick = YES;
    insertionPoint = p;
    hintAt = now();
    // The cursor may still be an arrow and the asynchronous AX read
    // may lose its race with the next mouse move. Retain a *dormant*
    // click in this app only. A fresh key is required to activate it.
    if (!writing) {
        rememberedLine = estimatedLine(p, CGRectNull);
        textPoint = p;
        tentativeUntil = hintAt + 20.;
    }
    insertionAt = hintAt + .055;
    if (deadline < 0 || deadline > insertionAt)
        [self arm:insertionAt];
}
- (void)inspectInsertionCursor:(NSCursor *)cursor {
    BOOL pressing = pressHint;
    pressHint = NO;
    if (!pressing)
        insertionAt = 0;
    if (!avoidWriting || !haveClick)
        return;
    if (isTextCursor(cursor) && !exactCaret) {
        [self protectCaret:estimatedLine(insertionPoint, CGRectNull) exact:NO];
    }
    if (pressing && leftDown && (isTextCursor(cursor) || exactCaret))
        text_press();
    if (!pressing)
        [self requestCaret:now()];
}
// The fallback uses only the age of the most recent key during an existing
// pose update. A movement barrier rejects stale key activity. No input values,
// polling timer or per-event history are needed.
- (BOOL)activityHint:(double)age time:(double)t {
    if (tentativeUntil > 0 && t > tentativeUntil) {
        [self clearWriting];
        return NO;
    }
    BOOL remembered = validCaret(rememberedLine);
    if (!avoidWriting || paused || locked || leftDown || (!remembered && !haveClick) || hintAt <= 0 ||
        !isfinite(age) || age < 0 || age > 20. || t - age <= hintAt + .001 ||
        (!remembered && t - hintAt > 20.))
        return NO;
    hintAt = t - age;
    typing_activity(hintAt);
    if (!writing)
        [self protectCaret:remembered ? rememberedLine : estimatedLine(insertionPoint, CGRectNull) exact:NO];
    if (trusted)
        [self requestCaret:t];
    return YES;
}
// The source is installed and invalidated on the main run loop. It only
// carries selection notifications. The app delegate owns it until removal.
// Register on the worker since a foreground editor may be slow to answer.
- (void)removeSelectionSource {
    ++observerGeneration;
    observedPID = 0;
    if (selectionSource) {
        CFRunLoopRemoveSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(selectionSource),
                              kCFRunLoopCommonModes);
        CFRelease(selectionSource);
        selectionSource = NULL;
    }
}
- (void)observeSelection {
    if (!liveInput || checking)
        return;
    BOOL available = trusted && avoidWriting && !paused && !locked;
    NSRunningApplication *front = available ? NSWorkspace.sharedWorkspace.frontmostApplication : nil;
    __weak Owl *reader = self;
    [codex select:front
          enabled:available && codexEnabled
            ready:^{
                Owl *o = reader;
                if (o && o->trackingWritingPointer && !o->leftDown && o->codexEnabled)
                    [o requestCaret:now()];
            }];
    pid_t pid = front.processIdentifier;
    if (pid == getpid())
        pid = 0;
    if (pid == observedPID)
        return;
    [self removeSelectionSource];
    if (pid <= 0)
        return;
    observedPID = pid;
    NSUInteger generation = observerGeneration;
    __weak Owl *weak = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
        AXObserverRef source = NULL;
        AXUIElementRef app = AXUIElementCreateApplication(pid);
        if (!app)
            return;
        AXUIElementSetMessagingTimeout(app, 0.06f);
        if (AXObserverCreate(pid, selectionChanged, &source) == kAXErrorSuccess) {
            // Callback is delivered only after attachment on the main thread.
            Owl *owner = weak;
            BOOL selection =
                owner && AXObserverAddNotification(source, app, kAXSelectedTextChangedNotification,
                                                   (__bridge void *)owner) == kAXErrorSuccess;
            BOOL menu = owner &&
                        AXObserverAddNotification(source, app, kAXMenuClosedNotification,
                                                  (__bridge void *)owner) == kAXErrorSuccess &&
                        AXObserverAddNotification(source, app, kAXMenuOpenedNotification,
                                                  (__bridge void *)owner) == kAXErrorSuccess;
            if (!selection && !menu) {
                CFRelease(source);
                source = NULL;
            }
        }
        CFRelease(app);
        dispatch_async(dispatch_get_main_queue(), ^{
            Owl *o = weak;
            if (!o || generation != o->observerGeneration || pid != o->observedPID) {
                if (source)
                    CFRelease(source);
                return;
            }
            if (!source) {
                o->observedPID = 0;
                return;
            }
            o->selectionSource = source;
            CFRunLoopAddSource(CFRunLoopGetMain(), AXObserverGetRunLoopSource(source), kCFRunLoopCommonModes);
        });
    });
}
- (void)discardObstacles {
    ++popupGeneration;
    menuVisible = NO;
    obstacle_event(-1, 0, 0, 0, 0, now());
}
- (void)popup:(BOOL)open element:(AXUIElementRef)menu observer:(AXObserverRef)source {
    if (source != selectionSource || !trusted || !avoidWriting || paused || locked)
        return;
    NSUInteger generation = ++popupGeneration;
    menuVisible = open;
    [self standDownArrow];
    if (open)
        [self clearWriting];
    obstacle_event(open, 0, 0, 0, 0, now());
    animation = -1;
    [self arm:now()];
    if (!open || !menu)
        return;
    // Retain the callback's borrowed element only for these two timed
    // geometry queries. Neither the menu title nor its contents are read.
    CFRetain(menu);
    __weak Owl *weak = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
        CGPoint pos = CGPointZero;
        CGSize extent = CGSizeZero;
        AXUIElementSetMessagingTimeout(menu, .055f);
        BOOL ok = copyGeometry(menu, kAXPositionAttribute, kAXValueCGPointType, &pos) &&
                  copyGeometry(menu, kAXSizeAttribute, kAXValueCGSizeType, &extent);
        CFRelease(menu);
        if (!ok || extent.width < 8 || extent.height < 8)
            return;
        dispatch_async(dispatch_get_main_queue(), ^{
            Owl *o = weak;
            if (!o || generation != o->popupGeneration || !o->menuVisible || o->locked || o->paused)
                return;
            CGFloat top = NSMaxY(o->screens.firstObject.frame) - pos.y;
            obstacle_event(1, pos.x, top - extent.height, pos.x + extent.width, top, now());
            [o arm:now()];
        });
    });
}
- (void)selectionActivity:(AXObserverRef)source {
    if (menuVisible && !popup_active(now()))
        [self discardObstacles];
    if (menuVisible)
        return;
    if (source != selectionSource || !trusted || !avoidWriting || paused || locked || leftDown ||
        NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier != observedPID)
        return;
    double t = now();
    // Never let a delayed selection notification undo a pointer departure.
    // An IME can consume the key before AppKit sends a global keyDown.
    if (!writing) {
        double age =
            CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState, kCGEventKeyDown);
        if (!isfinite(age) || age < 0 || age > 1.0 || t - age <= lastDeparture + .001)
            return;
        [self keyActivity];
    } else {
        [self requestCaret:t];
    }
}
- (void)updateAccess {
    BOOL allowed = AXIsProcessTrusted();
    if (trusted != allowed && getenv("OWL_ACCESS_STATUS")) {
        puts(allowed ? "Caret geometry available" : "Text-click fallback");
        fflush(stdout);
    }
    if (trusted && !allowed) {
        ++writingGeneration;
        probeAt = 0;
        exactCaret = NO;
        if (keys)
            [NSEvent removeMonitor:keys];
        keys = nil;
    }
    trusted = allowed;
    if (trusted && !keys) {
        __weak Owl *weak = self;
        keys = [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskKeyDown
                                                      handler:^(NSEvent *event) {
                                                          [weak keyActivity];
                                                      }];
    }
    [self observeSelection];
    [settings refreshAccess:trusted];
}
- (void)menuDidClose:(NSMenu *)menu {
    inMenu = NO;
    [self requestPointerSnapshot];
}
- (void)menuWillOpen:(NSMenu *)menu {
    inMenu = YES;
    [services refresh];
    [self finishSettingsPress];
    [self standDownArrow];
    [self updateAccess];
}
- (void)enableAccess:(NSMenuItem *)item {
    if (trusted)
        return;
    // Only an explicit settings action or a one-time, user-requested launch
    // option is allowed to present the system dialog. The OS owns consent.
    NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt : @YES};
    AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    [self updateAccess];
}
- (void)prepareBall:(Output)p {
    if (!renderer)
        return;
    CGFloat r = p.radius;
    // Depth is useful when a boot or a wing intentionally touches the
    // marble. An ordinary crossing must never hide the live pointer.
    BOOL contact = p.clip == 5 || p.clip == 7 || p.clip == 14 || p.clip == 22 || p.clip == 9 ||
                   (p.frame >= 228 && p.frame < 252);
    BOOL mask = !(arrowEnabled && !arrow.unavailable) && contact && p.hot_x == p.goal_x &&
                p.hot_y == p.goal_y && !(p.hidden & 1);
    Ball u = {
        {p.spin[0], p.spin[1], p.spin[2], p.spin[3]},
        {(p.hot_x + p.ball_x - p.x) / size - .75, .75 - (p.hot_y - p.ball_y - p.y) / size, r / size, 5.4},
        {5.4 / renderer.orb.drawableSize.width,
         decor.showEffects && !commands && !(p.hidden & 2) ? p.guide : 0, p.squash, mask && p.opacity >= .42},
        {p.form[0], p.form[1], p.form[2], p.form[3]}};
    renderer.lightBall = decor.showDot && !(p.hidden & 4);
    renderer.ball = u;
}

// The echo is independent of the two destination windows. It uses one
// immutable directional sheet and is ordered out at the end of the move.
- (void)afterimage:(Output)p {
    if (p.echo <= .001 || !decor.showEffects || (p.hidden & 1) || (writing && p.clip != 25)) {
        if (echoPanel.isVisible)
            [echoPanel orderOut:nil];
        return;
    }
    if (!echoPanel) {
        echoPanel = overlay(NSStatusWindowLevel);
        echoLayer = [CALayer layer];
        echoLayer.contents = loadArtwork(@"echo.png");
        [echoPanel.contentView.layer addSublayer:echoLayer];
    }
    double side = size * 1.5;
    NSRect rect = NSMakeRect(p.echo_x - side * .5, p.echo_y - side * .5, side, side);
    if (!NSEqualRects(rect, lastEcho)) {
        [echoPanel setFrame:rect display:NO];
        echoLayer.frame = NSMakeRect(0, 0, side, side);
        lastEcho = rect;
    }
    int direction = ((int)round(p.echo_yaw * 4 / M_PI) + 8) % 8;
    echoLayer.contentsRect = CGRectMake((direction % 4) * .25, (1 - direction / 4) * .5, .25, .5);
    echoLayer.opacity = .56 * p.echo;
    if (!checking && (!echoPanel.isVisible || refreshOrder))
        [echoPanel orderFrontRegardless];
}
- (void)present {
    if (paused || locked)
        return;
    double t = now();
    BOOL checkText = pressHint || (insertionAt > 0 && t >= insertionAt);
    // AppKit sometimes changes the cursor just after mouseMoved. Check
    // during the next few existing animation frames only, never on a timer
    // of our own and never in a raw mouse callback.
    BOOL checkForm = liveInput && decor.showDot && shapeUntil > t && t >= shapeRead;
    BOOL cover = liveInput && arrowEnabled && arrowArmed && decor.showDot && !arrow.unavailable;
    NSCursor *cursor = nil;
    if (checkText || checkForm || cover) {
        cursor = NSCursor.currentSystemCursor;
        if (checkText)
            [self inspectInsertionCursor:cursor];
        if (checkForm || (cover && t >= shapeRead)) {
            OwlPointer hint = pointerKind(cursor);
            // A gripping hand itself can compress the marble during a drag.
            if (leftDown && hint == OwlOpen)
                hint = OwlClosed;
            cursor_shape(hint, t);
            shapeRead = t + .035;
        }
    }
    if (!probing && probeAt > 0 && t >= probeAt)
        [self locateCaret:t];
    NSRect r = (textScreen ?: screen).frame;
    Output p = sample_frame(t, size, NSMinX(r), NSMinY(r), NSMaxX(r), NSMaxY(r));
    if (menuVisible && !popup_active(t))
        [self discardObstacles];
    if (liveInput && avoidWriting && !leftDown && (!trusted || !writing) &&
        (haveClick || validCaret(rememberedLine)) && (animation <= t + .0001 || lastClip != p.clip)) {
        double age =
            CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState, kCGEventKeyDown);
        if ([self activityHint:age time:t]) {
            r = (textScreen ?: screen).frame;
            p = sample_frame(t, size, NSMinX(r), NSMinY(r), NSMaxX(r), NSMaxY(r));
        }
    }
    // A stationary mouse must not obscure the word that started the edit
    // when the caret has moved on to the other end of the line.
    if (writing && haveClick && hypot(p.hot_x - insertionPoint.x, p.hot_y - insertionPoint.y) < 18.)
        p.hidden |= 4;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    if (panel.contentView.layer.opacity != !(p.hidden & 1))
        panel.contentView.layer.opacity = !(p.hidden & 1);
    // A wide exclusion is needed for sparks, a much narrower one for
    // the cursor. Sharing a window must not merge those two hit regions.
    BOOL showBall = decor.showDot && !(p.hidden & 4);
    BOOL showPin = !commands && showBall;
    decor.concealGoal = (p.hidden & 2) != 0;
    decor.readingEntrance = writing && p.clip == 25 && p.echo > 0 &&
                            hypot(p.x + size * .75 - p.echo_x, p.y + size * .75 - p.echo_y) > .05 * size;
    BOOL pinVisible = !decor.concealGoal || showPin;
    if (pin.contentView.layer.opacity != pinVisible)
        pin.contentView.layer.opacity = pinVisible;
    if (decor.marker.hidden == showPin)
        decor.marker.hidden = !showPin;
    if (sprite.opacity != p.opacity)
        sprite.opacity = p.opacity;
    [self afterimage:p];
    if (mode && begin > 0 && lastClip != p.clip) {
        slides += p.clip == 24;
        blinks += p.clip == 25;
        kicks += p.clip == 14;
        taps += p.clip == 5;
    }
    if (lastClip != p.clip || (renderer && showBall != renderer.lightBall))
        animation = -1;
    double acquire = 0.;
    lastClip = p.clip;
    if (frame < 0 || animation <= t + .0001)
        lastEffect = p.effect;
    if (renderer) {
        if (renderScale != (textScreen ?: screen).backingScaleFactor) {
            renderScale = (textScreen ?: screen).backingScaleFactor;
            [renderer resize:size * 1.5 scale:renderScale];
            frame = -1;
        }
        if (frame < 0 || animation <= t + .0001) {
            Pose pose = pose_for(t);
            [self prepareBall:p];
            if ([renderer draw:pose]) {
                maskedBall = renderer.lightBall && renderer.ball.state[3] > 0;
                maskedPoint = NSMakePoint(p.hot_x, p.hot_y);
                if (mode)
                    acquire = renderer.acquisition * 1000.;
                draws++;
                frame = p.frame;
            } else {
                frame = -1;
                animation = -1;
                p.next = .04;
            }
        }
    } else {
        [self loadAtlas];
        if (frame != p.frame) {
            frame = p.frame;
            [self selectCell:frame];
            draws++;
        }
    }
    double scale = MAX(1., (textScreen ?: screen).backingScaleFactor);
    NSPoint origin =
        NSMakePoint(round((p.x - margin) * scale) / scale, round((p.y - margin) * scale) / scale);
    CGPoint center = CGPointMake(margin + size * .75, margin + size * .75);

    // AppKit can round the frame it reports back. Remember our own last request
    // so an animation-only tick never repeats an identical position update.
    if (!placed || !NSEqualPoints(lastOrigin, origin)) {
        [panel setFrameOrigin:origin];
        lastOrigin = origin;
        placed = YES;
        submits++;
    }
    NSPoint pinPosition =
        NSMakePoint(round((p.goal_x - radius) * scale) / scale, round((p.goal_y - radius) * scale) / scale);
    if (!pinned || !NSEqualPoints(pinPosition, lastPin)) {
        [pin setFrameOrigin:pinPosition];
        lastPin = pinPosition;
        pinned = YES;
        pins++;
    }
    NSPoint actual = pin.frame.origin;
    CGPoint hotspot = CGPointMake(p.goal_x - actual.x, p.goal_y - actual.y);
    [decor update:lastEffect
             size:size
           center:center
          pointer:hotspot
            guide:(renderer && !commands ? 0 : p.guide)
            pulse:p.pulse
            trail:p.trail];
    [decor moveBallX:p.ball_x y:p.ball_y squash:p.squash liquid:p.form];
    if (commands) {
        // Only command mode needs a third bounded surface. Keep the
        // live dot separate from the destination and its impact sparks.
        if (!cursorPanel) {
            cursorPanel = overlay(NSStatusWindowLevel + 3);
            [self trackBallWindow:cursorPanel];

            cursorDot = [CALayer layer];
            cursorDot.contents = renderer ? nil : plainBall;
            [cursorPanel.contentView.layer addSublayer:cursorDot];
        }
        CGFloat extent = ceil(MAX(56., 2.7 * p.radius + 8.));
        if (NSWidth(cursorPanel.frame) != 2 * extent) {
            [cursorPanel setContentSize:NSMakeSize(extent * 2, extent * 2)];
            cursorPlaced = NO;
        }
        NSPoint point = NSMakePoint(floor(p.hot_x) - extent, floor(p.hot_y) - extent);
        if (!cursorPlaced || !NSEqualPoints(point, cursorOrigin)) {
            [cursorPanel setFrameOrigin:point];
            cursorOrigin = point;
            cursorPlaced = YES;
        }
        NSPoint raw = cursorPanel.frame.origin;
        cursorDot.position = CGPointMake(p.hot_x - raw.x + p.ball_x, p.hot_y - raw.y - p.ball_y);
        if (!CGAffineTransformEqualToTransform(cursorDot.affineTransform, decor.marker.affineTransform))
            cursorDot.affineTransform = decor.marker.affineTransform;
        if (!CGRectEqualToRect(cursorDot.bounds, decor.marker.bounds))
            cursorDot.bounds = decor.marker.bounds;
        cursorDot.hidden = !showBall;
    }
    if (renderer) {
        CALayer *host = commands ? cursorDot : decor.marker;
        // A mask belongs to one interaction point. Reuse an unoccluded
        // cached surface on an intervening move, without a new pose draw.
        BOOL stale = maskedBall && (p.hot_x != maskedPoint.x || p.hot_y != maskedPoint.y);
        id fallback = stale ? plainBall : nil;
        if (host.contents != fallback)
            host.contents = fallback;
        if (renderer.orb.hidden != stale)
            renderer.orb.hidden = stale;
        if (renderer.orb.superlayer != host)
            [host addSublayer:renderer.orb];
        if (!CGRectEqualToRect(renderer.orb.frame, host.bounds))
            renderer.orb.frame = host.bounds;
    }
    [CATransaction commit];
    if (!checking) {
        // AppKit may reattach the three surfaces separately during a Space
        // change. Never order them out or rebuild the rig just to rejoin.
        BOOL refresh = refreshOrder;
        refreshOrder = NO;
        if (refresh || !panel.isVisible)
            [panel orderFrontRegardless];
        if (refresh || !pin.isVisible)
            [pin orderFrontRegardless];
        if (commands && (refresh || !cursorPanel.isVisible))
            [cursorPanel orderFrontRegardless];
    }
    if (cover || arrow.held || arrow.background)
        [self syncArrow:cursor visible:showBall output:p];
    double end = now();
    if (mode && begin > 0 && pending && samples < 65535) {
        delay[samples] = (end - received) * 1000;
        double submission = (end - t) * 1000.;
        cost[samples++] = submission;
        slowestAcquisition = fmax(slowestAcquisition, acquire);
        if (submission > slowestSubmit) {
            slowestSubmit = submission;
            waitAtSlowestSubmit = acquire;
        }
    }
    // The autonomous character and the live marker have distinct clocks.
    // A pose-only wake must never take the next physical input's slot.
    if (pending)
        inputFrame = t;
    pending = NO;
    if (animation <= t + .0001 || p.next < 0 || animation < 0)
        animation = p.next < 0 ? -1 : t + p.next;
    // Continue moving after the last pointer event. The pose clock stays
    // at 25 Hz even if an autonomous run advances on a 120 Hz display.
    double next = animation;
    if (p.advance && animation >= 0) {
        double stride = t + 1. / MAX(1, hz);
        if (stride + .002 < animation)
            next = stride;
    }
    if (!probing && probeAt > 0 && (next < 0 || next > probeAt))
        next = probeAt;
    if (insertionAt > 0 && (next < 0 || next > insertionAt))
        next = insertionAt;
    // At most one extra confirmation after a new hide, never idle polling.
    if (arrow.verifyAt > 0 && (next < 0 || next > arrow.verifyAt))
        next = arrow.verifyAt;
    [self arm:next];
}
- (void)event:(int)k point:(NSPoint)p {
    if (paused || locked)
        return;
    double t = now();
    lastPointer = p;
    if (menuVisible && (k == 1 || k == 3 || k == 10))
        [self discardObstacles];
    shapeUntil = t + .21;
    BOOL resumed = NO;
    if (trackingWritingPointer && (k == 0 || (k == 2 && leftDown))) {
        // AppKit points, independent of character size and display scale.
        // Match the drag threshold even when the last move coalesces into up.
        CGFloat dx = p.x - writingOrigin.x, dy = p.y - writingOrigin.y;
        if (dx * dx + dy * dy >= 9.) {
            if (leftDown)
                selecting = YES;
            resumed = writing;
            if (leftDown)
                [self clearWriting];
            else
                [self leaveWriting];
        }
    }
    if (k == 0 && !writing) {
        lastDeparture = t;
        if (validCaret(rememberedLine))
            hintAt = t;
    }
    if (k == 1 && liveInput && avoidWriting && !settingsPress) {
        BOOL inside = writing && CGRectContainsPoint(CGRectInset(textZone, -18, -12), p);
        if (!inside)
            [self clearWriting];
        else {
            ++writingGeneration;
            insertionAt = probeAt = 0;
            rememberedLine = estimatedLine(p, CGRectNull);
            exactCaret = NO;
        }
        writingOrigin = p;
        trackingWritingPointer = leftDown = haveClick = pressHint = YES;
        selecting = NO;
        insertionPoint = p;
        hintAt = t;
    } else if (k == 2 && leftDown) {
        leftDown = NO;
        if (!selecting)
            [self considerInsertion:p];
        else if (writing)
            [self requestCaret:t];
    } else if (k == 1 || k == 3 || k == 10) {
        [self clearWriting];
    }
    received = t;
    inputs++;
    int emit = input_event(k, p.x, p.y, t);
    NSPoint goal = commands ? destination() : p;
    if (!screen || !NSPointInRect(goal, screen.frame)) {
        for (NSScreen *s in screens)
            if (NSPointInRect(goal, s.frame)) {
                screen = s;
                break;
            }
        if (!screen)
            screen = screens.firstObject;
        hz = screen.maximumFramesPerSecond ?: 60;
    }
    if (!emit && !resumed) {
        // A trackpad can send hundreds of deltas during one wobble. The
        // animation already owns its next deadline. Skip redundant wake-ups.
        if (k == 0 || !pending)
            return;
        k = 0;
    }
    pending = YES;
    if (k || resumed) {
        // An ordinary release does not restart the tap. A drag release
        // changes the clip in present and is still drawn immediately.
        if (k != 2 && k != 11)
            animation = -1;
        [self arm:t];
    } else {
        double step = 1. / MAX(1, hz);
        double due = fmax(t, inputFrame + step - fmin(.0012, step * .15));
        if (animation < 0 || animation > t + .04)
            animation = t + .04;
        if (deadline < 0 || deadline > due)
            [self arm:due];
    }
}
- (void)layoutOverlays {
    placed = pinned = cursorPlaced = NO;
    ball_diameter(ballSize);
    decor.marbleRadius = renderer.marbleRadius = ballSize * .5;
    radius = ceil(MAX(MAX(20., size * .585), ballSize * 1.35 + 8.));
    [pin setContentSize:NSMakeSize(radius * 2, radius * 2)];
    animation = -1;
    lastClip = frame = -1;
    margin = ceil(MAX(12., size * .14));
    CGFloat extent = size * 1.5 + margin * 2;
    [panel setContentSize:NSMakeSize(extent, extent)];
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    CGRect canvas = CGRectMake(margin, margin, 1.5 * size, 1.5 * size);
    // Match the exact, separately verified transparent atlas gutters.
    if (renderer)
        sprite.frame = canvas;
    else
        [self fitAtlas:resolution];
    if (renderer) {
        renderScale = 0;
    }
    [CATransaction commit];
}
- (void)reset {
    [self standDownArrow];
    [self discardObstacles];
    [self clearWriting];
    settingsPress = leftDown = selecting = NO;
    screens = NSScreen.screens;
    screen = nil;
    reset_motion();
    if (behavior)
        set_behavior(behavior.reactions, behavior.stories);
    command_mode(commands);
    show_marble(decor.showDot);
    anchor_marble(arrowEnabled && !arrow.unavailable);
    [self layoutOverlays];
    NSRect primary = screens.firstObject.frame;
    NSPoint cursor = (checking || mode || getenv("OWL_SMOKE")) ? NSMakePoint(NSMidX(primary), NSMidY(primary))
                                                               : NSEvent.mouseLocation;
    [self event:2 point:cursor];
    [self event:5 point:cursor];
    [self present];
    [self requestPointerSnapshot];
}
- (void)visibility {
    [self standDownArrow];
    [self observeSelection];
    if (paused || locked) {
        [self discardObstacles];
        [self clearWriting];
        [self arm:-1];
        [panel orderOut:nil];
        [echoPanel orderOut:nil];
        [pin orderOut:nil];
        [cursorPanel orderOut:nil];
    } else
        [self reset];
}
- (void)syncPause {
    BOOL blocked = manualPause || previewPause || automaticPause;
    if (paused == blocked)
        return;
    paused = blocked;
    [self visibility];
}
- (void)updateAutomaticPause {
    if (!liveInput || checking || !behavior)
        return;
    NSRunningApplication *app = NSWorkspace.sharedWorkspace.frontmostApplication;
    [behavior front:app];
    NSApplicationPresentationOptions flags = NSApp.currentSystemPresentationOptions;
    BOOL full =
        (flags & NSApplicationPresentationFullScreen) ||
        ((flags & NSApplicationPresentationHideDock) && (flags & NSApplicationPresentationHideMenuBar));
    BOOL mirror = NO;
    if (behavior.presentation)
        for (NSScreen *display in NSScreen.screens) {
            NSNumber *number = display.deviceDescription[@"NSScreenNumber"];
            if (number && CGDisplayIsInMirrorSet(number.unsignedIntValue)) {
                mirror = YES;
                break;
            }
        }
    automaticPause = [behavior shouldPause:app.bundleIdentifier full:full mirrored:mirror];
    [self syncPause];
    if (settings.window.visible)
        [behavior display:settings];
}
- (void)toggle:(NSMenuItem *)item {
    manualPause = !manualPause;
    item.title = manualPause ? @"Resume" : @"Pause";
    if (manualPause)
        [settings.scene stop];
    [self syncPause];
}
- (void)refreshSettings {
    [behavior display:settings];
    settings.codex.state = codexEnabled;
    [settings displayHeight:size
                       ball:ballSize
                     orders:commands
                        dot:decor.showDot
                    effects:decor.showEffects
                     typing:avoidWriting
                    trusted:trusted];
    [settings refreshArrow:arrowEnabled available:!arrow.unavailable];
}
- (void)preferenceChanged:(OwlPreference)key {
    if (key == OwlAccess) {
        [self enableAccess:nil];
        return;
    }
    [self standDownArrow];
    BOOL defaults = key == OwlDefaults;
    if (defaults || key >= OwlReactions) {
        [behavior change:key from:settings];
        [self updateAutomaticPause];
        if (!defaults) {
            animation = -1;
            [self present];
            return;
        }
    }
    if (defaults) {
        [settings displayHeight:96 ball:18 orders:NO dot:YES effects:YES typing:YES trusted:trusted];
    }
    NSUserDefaults *store = getenv("OWL_SMOKE") ? nil : NSUserDefaults.standardUserDefaults;
    if (defaults || key == OwlHeight || key == OwlDiameter) {
        double nextSize = settings.heightSlider.doubleValue, nextBall = settings.ballSlider.doubleValue;
        if (nextSize != size || nextBall != ballSize) {
            size = nextSize;
            ballSize = nextBall;
            // Keep the legacy diameter on first use, then persist both values
            // independently. Resizing does not reset a command or wake a nap.
            [store setDouble:size forKey:@"OwlSize"];
            [store setDouble:ballSize forKey:@"OwlBallDiameter"];
            [self layoutOverlays];
        }
    }
    if (defaults || key == OwlBall) {
        decor.showDot = settings.dot.state == NSControlStateValueOn;
        [store setBool:!decor.showDot forKey:@"OwlHideDot"];
        show_marble(decor.showDot);
    }
    if (defaults || key == OwlReplaceArrow) {
        arrowEnabled = !defaults && settings.arrow.state == NSControlStateValueOn;
        [store setBool:arrowEnabled forKey:@"OwlReplaceArrow"];
        anchor_marble(arrowEnabled && !arrow.unavailable);
    }
    if (defaults || key == OwlReplaceArrow || key == OwlBall)
        [settings refreshArrow:arrowEnabled available:!arrow.unavailable];
    if (defaults || key == OwlEffects) {
        decor.showEffects = settings.effects.state == NSControlStateValueOn;
        [store setBool:!decor.showEffects forKey:@"OwlHideEffects"];
    }
    if (defaults || key == OwlCodex) {
        if (defaults)
            settings.codex.state = NSControlStateValueOff;
        codexEnabled = settings.codex.state == NSControlStateValueOn;
        [store setBool:codexEnabled forKey:@"OwlCodexAccess"];
        [self observeSelection];
    }
    if (defaults || key == OwlTyping) {
        avoidWriting = settings.typing.state == NSControlStateValueOn;
        [store setBool:!avoidWriting forKey:@"OwlKeepWriting"];
        [self observeSelection];
        [self clearWriting];
        [self discardObstacles];
    }
    if (defaults || key == OwlMovement) {
        commands = settings.movement.selectedSegment == 1;
        [store setBool:commands forKey:@"OwlClickToMove"];
        command_mode(commands);
        if (!commands) {
            [cursorPanel orderOut:nil];
            cursorPlaced = NO;
            [self event:0 point:liveInput ? NSEvent.mouseLocation : lastPointer];
        }
    }
    animation = -1;
    [self present];
}
- (void)buildSettings {
    if (!behavior)
        behavior = [[OwlBehavior alloc] initWithStore:nil];
    if (!settings) {
        settings = [OwlSettings new];
        __weak Owl *weak = self;
        settings.scene.playChanged = ^(BOOL active) {
            Owl *owner = weak;
            if (!owner)
                return;
            owner->previewPause = active;
            [owner syncPause];
        };
        settings.changed = ^(OwlPreference key) {
            [weak preferenceChanged:key];
        };
        settings.closed = ^{
            [weak finishSettingsPress];
            dispatch_async(dispatch_get_main_queue(), ^{
                Owl *owner = weak;
                if (owner && !owner->settings.window.isVisible) {
                    owner->settings = nil;
                    [owner pointerContextChanged];
                    [owner requestPointerSnapshot];
                }
            });
        };
    }
    [self refreshSettings];
}
- (void)showSettings:(id)sender {
    [self standDownArrow];
    [self updateAutomaticPause];
    [self updateAccess];
    [self buildSettings];
    [settings show];
    [self requestPointerSnapshot];
}
// Display wake can arrive before unlock. Resume only after *all* outstanding
// reasons have cleared, regardless of notification order or duplicates.
- (unsigned)suspensionReason:(NSNotification *)note {
    NSString *name = note.name;
    if ([name isEqualToString:NSWorkspaceScreensDidSleepNotification] ||
        [name isEqualToString:NSWorkspaceScreensDidWakeNotification])
        return 2;
    if ([name isEqualToString:NSWorkspaceSessionDidResignActiveNotification] ||
        [name isEqualToString:NSWorkspaceSessionDidBecomeActiveNotification])
        return 4;
    return 1;
}
- (void)suspend:(NSNotification *)note {
    suspension |= [self suspensionReason:note];
    if (locked)
        return;
    locked = YES;
    [settings.scene stop];
    [self visibility];
}
- (void)resume:(NSNotification *)note {
    suspension &= ~[self suspensionReason:note];
    if (suspension || !locked)
        return;
    locked = NO;
    [self updateAutomaticPause];
    [self visibility];
}
- (void)lighting {
    NSString *name = [NSApp.effectiveAppearance
        bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]];
    BOOL evening = [name isEqualToString:NSAppearanceNameDarkAqua];
    if (renderer && renderer.evening != evening) {
        renderer.evening = evening;
        animation = -1;
        frame = -1;
        if (!paused && !locked)
            [self arm:now()];
    }
}
- (void)observeValueForKeyPath:(NSString *)path
                      ofObject:(id)object
                        change:(NSDictionary *)change
                       context:(void *)context {
    if (object == NSApp && [path isEqualToString:@"currentSystemPresentationOptions"]) {
        [self updateAutomaticPause];
        return;
    }
    if (object == NSApp && [path isEqualToString:@"effectiveAppearance"]) {
        [self lighting];
        return;
    }
    [super observeValueForKeyPath:path ofObject:object change:change context:context];
}
- (void)applicationDidChangeScreenParameters:(NSNotification *)note {
    [self updateAutomaticPause];
    if (panel && !paused && !locked)
        [self reset];
}
- (void)uncovered:(NSNotification *)note {
    // A changed visible region is an edge, not a reason to poll WindowServer.
    // Repaint even a sleeping Metal drawable once after true occlusion.
    if (paused || locked || checking || !panel || !panel.isVisible)
        return;
    BOOL covered = !(panel.occlusionState & NSWindowOcclusionStateVisible);
    if (panelCovered && !covered) {
        frame = -1;
        animation = -1;
        [self arm:now()];
    }
    panelCovered = covered;
}
- (void)spaceChanged:(NSNotification *)note {
    [self standDownArrow];
    [self updateAutomaticPause];
    if (paused || locked || checking)
        return;
    if (panel) {
        refreshOrder = YES;
        frame = -1;
        animation = -1;
        [self clearWriting];
        [self arm:now()];
    }
    // Spaces can consume the physical swipe. The workspace notification also
    // covers keyboard switching. No private Spaces APIs or touch capture.
    if (now() - lastGesture > 1.05)
        lastSwipe = lastSwipe == 8 ? 9 : 8;
    [self event:lastSwipe == 9 ? 9 : 8 point:NSEvent.mouseLocation];
    [self requestPointerSnapshot];
}
// A control may consume mouseUp in a tracking loop or close its window
// before delivery. Release only our virtual hold, never post a system event.
- (void)finishSettingsPress {
    if (settingsPress) {
        settingsPress = NO;
        [self event:2 point:lastPointer];
    }
}
- (void)pointerEvent:(NSEvent *)e local:(BOOL)local {
    // Menus and system sheets retain the real cursor. Only our settings
    // window contributes local input. Global monitors exclude this process.
    if (local) {
        [self standDownArrow];
        if (inMenu || !settings || e.window != settings.window)
            return;
        if (settings.scene.playing) {
            [settings.scene forward:e];
            return;
        }
    } else {
        [self physicalPointer];
    }
    if (paused || locked)
        return;
    int kind = 0;
    switch (e.type) {
    case NSEventTypeMouseMoved:
        [self finishSettingsPress];
        break;
    case NSEventTypeLeftMouseDown:
        [self finishSettingsPress];
        settingsPress = local;
        if (local)
            leftDown = selecting = NO;
        kind = 1;
        break;
    case NSEventTypeLeftMouseUp:
        settingsPress = NO;
        kind = 2;
        break;
    case NSEventTypeRightMouseDown:
        kind = 3;
        break;
    case NSEventTypeOtherMouseDown:
    case NSEventTypeOtherMouseUp:
        if (e.buttonNumber != 2)
            return;
        kind = e.type == NSEventTypeOtherMouseDown ? 10 : 11;
        break;
    case NSEventTypeScrollWheel:
    case NSEventTypeMagnify:
    case NSEventTypeRotate:
    case NSEventTypeSmartMagnify:
    case NSEventTypeSwipe:
        [self gesture:e];
        return;
    case NSEventTypeLeftMouseDragged:
    case NSEventTypeRightMouseDragged:
    case NSEventTypeOtherMouseDragged:
        break;
    default:
        return;
    }
    [self event:kind point:mouseEventPoint(e)];
}
- (NSEventMask)pointerMask {
    return NSEventMaskMouseMoved | NSEventMaskLeftMouseDragged | NSEventMaskOtherMouseDown |
           NSEventMaskOtherMouseUp | NSEventMaskOtherMouseDragged | NSEventMaskMagnify |
           NSEventMaskRotate | NSEventMaskSmartMagnify | NSEventMaskSwipe |
           NSEventMaskRightMouseDragged | NSEventMaskLeftMouseDown | NSEventMaskLeftMouseUp |
           NSEventMaskRightMouseDown | NSEventMaskScrollWheel;
}
- (void)installLocalPointerMonitor {
    __weak Owl *weak = self;
    // AppKit owns both monitors until applicationWillTerminate:. The
    // local callback always returns the original event to the native control.
    localPointer = [NSEvent addLocalMonitorForEventsMatchingMask:self.pointerMask
                                                         handler:^NSEvent *(NSEvent *e) {
                                                             [weak pointerEvent:e local:YES];
                                                             return e;
                                                         }];
}
- (void)installPointerMonitors {
    __weak Owl *weak = self;
    [self installLocalPointerMonitor];
    monitor = [NSEvent addGlobalMonitorForEventsMatchingMask:self.pointerMask
                                                    handler:^(NSEvent *e) {
                                                        [weak pointerEvent:e local:NO];
                                                    }];
}
- (void)gesture:(NSEvent *)e {
    if (e.phase & (NSEventPhaseEnded | NSEventPhaseCancelled))
        return;
    CGFloat d = 0;
    if (e.type == NSEventTypeScrollWheel) {
        if (e.momentumPhase != NSEventPhaseNone)
            return;
        BOOL horizontal = fabs(e.scrollingDeltaX) > fabs(e.scrollingDeltaY);
        d = horizontal ? e.scrollingDeltaX : -e.scrollingDeltaY;
        if (!d)
            return;
        if (!horizontal || !e.hasPreciseScrollingDeltas || e.phase == NSEventPhaseNone) {
            [self event:d > 0 ? 4 : 7 point:mouseEventPoint(e)];
            return;
        }
    } else if (e.type == NSEventTypeSwipe)
        d = e.deltaX;
    else if (e.type == NSEventTypeMagnify)
        d = e.magnification;
    else if (e.type == NSEventTypeRotate)
        d = e.rotation;
    if (!d && now() - lastGesture < .28)
        return;
    lastSwipe = d < 0 ? 9 : 8;
    lastGesture = now();
    [self event:lastSwipe point:mouseEventPoint(e)];
}
- (void)benchmark {
    NSRect r = screen.frame;
    NSPoint origin = NSMakePoint(NSMidX(r), NSMidY(r));
    cold = (now() - begin) * 1000;
    if (mode == 1 || mode == 6) {
        input_event(5, origin.x, origin.y, now() - 24);
        [self present];
    }
    if (mode == 4) {
        [self event:1 point:origin];
        [self present];
    }
    [CATransaction flush];
    memory();
    delay[0] = cost[0] = 0;
    samples = inputs = submits = pins = draws = wakes = 0;
    slides = blinks = kicks = taps = 0;
    slowestSubmit = slowestAcquisition = waitAtSlowestSubmit = 0.;
    renderer.measure = YES;
    begin = now();
    baseCpu = cpu();
    initialWakeups = interrupts();
    if ((mode >= 2 && mode <= 4) || mode == 7 || mode == 8) {
        driver = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
        int rate = mode == 3 ? 20 : mode == 8 ? 10 : 120;
        __block unsigned tick = 0;
        dispatch_source_set_timer(driver, dispatch_time(DISPATCH_TIME_NOW, 0), NSEC_PER_SEC / rate, 100000);
        __weak Owl *weak = self;
        dispatch_source_set_event_handler(driver, ^{
            double a = now() - begin;
            if (mode == 8) {
                // A new ground target at each second. Move first, then press
                // 100 ms into the chase. Both travel types use both buttons.
                static const double dx[] = {-1.08, -5.27, -4.18, 0.};
                static const double dy[] = {.06, .72, .56, 0.};
                unsigned second = tick / 10, phase = tick++ % 10, index = second % 4;
                BOOL left = second % 4 == 0 || second % 4 == 3;
                NSPoint target = NSMakePoint(origin.x + 48 * dx[index], origin.y + 48 * dy[index]);
                if (phase == 0)
                    [weak event:0 point:target];
                else if (phase == 1)
                    [weak event:left ? 1 : 3 point:target];
                else if (phase == 2 && left)
                    [weak event:2 point:target];
                else if (phase == 6)
                    memory();
                return;
            }
            if (mode == 7) {
                // Debounce stress: two rolls, a full recovery and a change
                // of direction every 3 s. No NSEvents leave the test process.
                if (fmod(a, 3.) >= 1.15)
                    return;
                [weak event:((int)(a / 3.) & 1) ? 7 : 4 point:origin];
            } else if (mode == 3)
                [weak event:1 + inputs % 2 point:origin];
            else
                [weak event:0
                      point:NSMakePoint(origin.x + 150 * sin(a * .524), origin.y + 66 * cos(a * .524))];
            if (inputs % rate == 0)
                memory();
        });
        dispatch_resume(driver);
    }
    dispatch_source_t stop =
        dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_timer(stop, dispatch_time(DISPATCH_TIME_NOW, 60LL * NSEC_PER_SEC),
                              DISPATCH_TIME_FOREVER, 0);
    dispatch_source_set_event_handler(stop, ^{
        dispatch_source_cancel(stop);
        finish();
    });
    dispatch_resume(stop);
}
// Diagnostic readback is restricted to this app's own, invisible content.
// Metal uses an offscreen drawable here. Put its readback inside the same CA
// hierarchy as the live marker and particles for a composited proof.
- (void)capture:(NSString *)name sample:(Output)p time:(double)t {
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    CALayer *copy = nil;
    if (renderer) {
        renderer.capture = @"work/pose-readback.png";
        Pose pose = pose_for(t);
        [self prepareBall:p];
        [renderer draw:pose];
        renderer.capture = nil;
        CGImageSourceRef src = CGImageSourceCreateWithURL(
            (__bridge CFURLRef)[NSURL fileURLWithPath:@"work/pose-readback.png"], NULL);
        CGImageRef image = CGImageSourceCreateImageAtIndex(src, 0, NULL);
        copy = [CALayer layer];
        copy.frame = sprite.frame;
        copy.opacity = p.opacity;
        renderer.orb.hidden = YES;
        decor.marker.contents = nil;
        copy.contents = (__bridge id)image;
        [panel.contentView.layer insertSublayer:copy above:sprite];
        CGImageRelease(image);
        CFRelease(src);
    } else {
        [self selectCell:p.frame];
    }
    CGPoint center = CGPointMake(margin + size * .75, margin + size * .75);
    CGPoint pointer = CGPointMake(p.hot_x - p.x + margin, p.hot_y - p.y + margin);
    CGPoint anchor = CGPointMake(radius, radius);
    if (renderer) {
        NSURL *ballURL = [NSURL fileURLWithPath:@"work/ball-readback.png"];
        CGImageSourceRef ballSrc = CGImageSourceCreateWithURL((__bridge CFURLRef)ballURL, NULL);
        checkWindow(ballSrc != NULL, @"Missing sphere readback");
        decor.marker.contents = CFBridgingRelease(CGImageSourceCreateImageAtIndex(ballSrc, 0, NULL));
        CFRelease(ballSrc);
    } else
        sprite.opacity = p.opacity;
    [decor update:p.effect
             size:size
           center:center
          pointer:anchor
            guide:(renderer ? 0 : p.guide)pulse:p.pulse
            trail:p.trail];
    [decor moveBallX:p.ball_x y:p.ball_y squash:p.squash liquid:p.form];
    checkWindow(CGPointEqualToPoint(decor.marker.superlayer.position, anchor), @"Shifted hotspot");
    int w = round(2 * panel.contentView.bounds.size.width);
    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGContextRef ctx =
        CGBitmapContextCreate(NULL, w, w, 8, w * 4, cs, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGContextScaleCTM(ctx, 2, 2);
    [panel.contentView.layer renderInContext:ctx];
    CGContextTranslateCTM(ctx, pointer.x - radius, pointer.y - radius);
    [pin.contentView.layer renderInContext:ctx];
    CGImageRef snap = CGBitmapContextCreateImage(ctx);
    NSString *path = [NSString stringWithFormat:@"work/%@-%@.png", renderer ? @"metal" : @"atlas", name];
    CGImageDestinationRef out = CGImageDestinationCreateWithURL(
        (__bridge CFURLRef)[NSURL fileURLWithPath:path], CFSTR("public.png"), 1, NULL);
    CGImageDestinationAddImage(out, snap, NULL);
    checkWindow(CGImageDestinationFinalize(out), @"Cannot save test image");
    CFRelease(out);
    CGImageRelease(snap);
    CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
    if (renderer) {
        renderer.orb.hidden = NO;
        decor.marker.contents = nil;
    }
    [copy removeFromSuperlayer];
    [CATransaction commit];
}
- (void)checkPointer {
    // All checks use the private offscreen renderer and our own windows.
    size = 139;
    [self reset];
    NSRect display = screen.frame;
    NSPoint middle = NSMakePoint(NSMidX(display), NSMidY(display));
    NSPoint points[] = {{NSMinX(display) + .25, NSMaxY(display) - .125},
                        {NSMaxX(display) - .25, NSMinY(display) + .125},
                        {-47.375, -141.875},
                        {middle.x, middle.y}};
    for (size_t i = 0; i < sizeof(points) / sizeof(points[0]); ++i) {
        NSPoint point = points[i];
        [self event:0 point:point];
        [self present];
        NSPoint p = pin.frame.origin;
        CGPoint local = decor.marker.superlayer.position;
        checkWindow(fabs(p.x + local.x - point.x) < .001 && fabs(p.y + local.y - point.y) < .001,
                    @"Cursor drift after fractional or offscreen move");
        checkWindow(!decor.marker.hidden && pin.contentView.layer.opacity == 1, @"Cursor lost at edge");
    }
    [self reset];
    [self event:3 point:middle];
    [self present];
    if (renderer) {
        checkWindow(maskedBall && !renderer.orb.hidden, @"Stationary contact lost its depth mask");
        animation = now() + .04;
        int count = draws;
        [self event:0 point:NSMakePoint(middle.x + .5, middle.y + .25)];
        [self present];
        checkWindow(count == draws && renderer.orb.hidden && decor.marker.contents == plainBall,
                    @"Carried a stale depth mask across a move");
        animation = -1;
        [self present];
        checkWindow(!renderer.orb.hidden && !decor.marker.contents, @"Cached ball did not retire");
        NSPoint head = NSMakePoint(NSMidX(panel.frame), NSMidY(panel.frame) + size * .2);
        [self event:0 point:head];
        [self present];
        checkWindow(!maskedBall && !decor.marker.hidden, @"Pointer occluded on body crossing");
    }
    [self reset];
    [self protectCaret:CGRectMake(middle.x + 113, middle.y - 10, 1, 20)];
    [self present];
    checkWindow(decor.concealGoal && !decor.marker.hidden && pin.contentView.layer.opacity == 1,
                @"Wide particle mask swallowed the cursor");
    [self protectCaret:CGRectMake(middle.x, middle.y - 10, 1, 20)];
    [self present];
    checkWindow(decor.marker.hidden && pin.contentView.layer.opacity == 0, @"Cursor covered composing text");
    NSPoint move = NSMakePoint(middle.x + 3., middle.y);
    [self event:0 point:move];
    [self present];
    checkWindow(!writing && NSEqualPoints(destination(), move) && !decor.marker.hidden &&
                    pin.contentView.layer.opacity == 1,
                @"A small move did not restore the pointer over text");
    size = 192;
    [self reset];
}
- (void)checkActions {
    double t = now() + 25.;
    for (int k = 0; k < 6; k++) {
        int ids[] = {1, 3, 10, 4, 7, 9};
        double times[] = {.14, .105, .16, .34, .34, .17};
        int clips[] = {14, 5, 8, 15, 15, 13};
        NSArray *names = @[ @"left", @"right", @"middle", @"roll", @"reverse", @"stumble" ];
        reset_motion();
        input_event(ids[k], 641.5, 351., t);
        Output first = sample_frame(t, size, 0, 0, 1440, 900);
        checkWindow(first.clip == clips[k], @"Wrong clip");
        if (k < 2)
            checkWindow(first.actor == -1, @"Wrong near limb");
        pose_for(t);
        if (k == 0)
            input_event(2, 641.5, 351., t + .01);
        Output pose = sample_frame(t + times[k], size, 0, 0, 1440, 900);
        [self capture:names[k] sample:pose time:t + times[k]];
        t += 2.;
    }
    reset_motion();
    input_event(5, 520, 325, t);
    for (int i = 0; i <= 565; i++) {
        double clock = t + i / 25.;
        Output p = sample_frame(clock, size, 0, 0, 1440, 900);
        Pose skinned = pose_for(clock);
        if (i == 86) {
            checkWindow(p.clip == 22 && hypot(p.ball_x, p.ball_y) > 2 && p.hot_x == 520 && p.hot_y == 325,
                        @"Ball failed");
            [self capture:@"tug" sample:p time:clock];
        }
        if (i == 565) {
            checkWindow(p.clip == 9 && p.next < 0 && skinned.state[2] > .99, @"Sleep failed");
            [self capture:@"nap" sample:p time:clock];
        }
    }
    t += 23.;
    input_event(7, 520, 325, t);
    Output first = sample_frame(t, size, 0, 0, 1440, 900);
    checkWindow(first.clip == 12 && first.ball_x == 0 && first.ball_y == 0, @"Sleeping roll failed");
    t += 4.;
    reset_motion();
    input_event(5, 520, 170, t);
    BOOL backing = NO, glance = NO;
    for (int i = 0; i <= 128; i++) {
        double clock = t + i / 25.;
        if (i == 5)
            input_event(0, 520 + size * .318, 640, clock);
        Output p = sample_frame(clock, size, 0, 0, 1440, 900);
        Pose skinned = pose_for(clock);
        if (!backing && p.clip == 11 && skinned.camera[0] < -.995 && skinned.camera[3] > .56) {
            [self capture:@"north" sample:p time:clock];
            backing = YES;
        }
        if (p.clip == 4)
            checkWindow(skinned.camera[0] < -.985, @"Turned early");
        if (!glance && p.clip == 21 && skinned.camera[0] > .69) {
            [self capture:@"glance" sample:p time:clock];
            glance = YES;
        }
    }
    checkWindow(backing && glance, @"Missing rear approach or return");
    t += 6.;
    reset_motion();
    input_event(5, 470, 410, t);
    sample_frame(t, size, 0, 0, 1440, 900);
    pose_for(t);
    input_event(1, 326, 410, t + .1);
    input_event(2, 326, 410, t + .11);
    Output skid = sample_frame(t + .18, size, 0, 0, 1440, 900);
    checkWindow(skid.clip == 24 && skid.echo == 0 && skid.opacity == 1, @"No slide");
    [self capture:@"slide" sample:skid time:t + .18];
    Output kick = sample_frame(t + .47, size, 0, 0, 1440, 900);
    checkWindow(kick.clip == 14 && fabs(kick.x + .75 * size - 326) < .31 * size, @"Lost slide contact");
    [self capture:@"slide-hit" sample:kick time:t + .47];
    input_event(3, 1200, 530, t + 1.);
    Output jump = sample_frame(t + 1.062, size, 0, 0, 1440, 900);
    checkWindow(jump.clip == 25 && jump.echo > .90 && jump.opacity < .45, @"Missing blink echo");
    [self afterimage:jump];
    checkWindow(echoPanel.ignoresMouseEvents && !echoPanel.canBecomeKeyWindow &&
                    fabs(NSMidX(echoPanel.frame) - jump.echo_x) < 1.1,
                @"Incorrect echo surface");
    [self capture:@"departure" sample:jump time:t + 1.062];
    Output land = sample_frame(t + 1.174, size, 0, 0, 1440, 900);
    checkWindow(land.clip == 25 && land.x - jump.x > 550 && land.opacity > .9, @"No arrival");
    [self capture:@"blink" sample:land time:t + 1.174];
    Output tap = sample_frame(t + 1.338, size, 0, 0, 1440, 900);
    [self afterimage:tap];
    checkWindow(tap.clip == 5 && tap.echo == 0 && !echoPanel.isVisible, @"Lost blink tap");
    [self capture:@"blink-hit" sample:tap time:t + 1.338];
}

// Run the real display scheduler through a complete editing session. The
// three-point move is the last event. All later frames must be autonomous.
- (void)checkTypingReturn {
    size = 139;
    [self reset];
    NSPoint start = lastPointer;
    [self protectCaret:CGRectMake(start.x, start.y - 10., 1., 20.)];
    [self present];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 2300 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
        NSPoint goal = NSMakePoint(start.x + 3., start.y);
        NSRect parked = self->panel.frame;
        checkWindow(self->writing && self->decor.marker.hidden && CGRectContainsPoint(self->textZone, goal),
                    @"Reader was not parked over an active text region");
        checkWindow(hypot(NSMidX(parked) - goal.x, NSMidY(parked) - self->size * .40824829046 - goal.y) >
                        .55 * self->size,
                    @"Did not give the editor room");
        int before = submits;
        [self event:0 point:goal];
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 2200 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
            NSRect arrived = self->panel.frame;
            NSPoint pinPosition = self->pin.frame.origin;
            NSPoint local = self->decor.marker.superlayer.position;
            checkWindow(!self->writing && !self->decor.marker.hidden && submits > before + 2,
                        @"Reader failed to pursue after a single small move");
            checkWindow(hypot(pinPosition.x + local.x - goal.x, pinPosition.y + local.y - goal.y) < .001,
                        @"Returned to the old pointer");
            checkWindow(hypot(NSMidX(arrived) - goal.x,
                              NSMidY(arrived) - self->size * .40824829046 - goal.y) < .34 * self->size,
                        @"Reader stopped before reaching the ball");
            // A new key with the mouse away must reclaim the editing line.
            // There is no global monitor, AX query or posted key in this test.
            [self keyActivity];
            checkWindow(self->writing && NSEqualPoints(destination(), goal) &&
                            fabs(self->textPoint.x - start.x) <= .51,
                        @"New key lost its original editing position");
            dispatch_after(
                dispatch_time(DISPATCH_TIME_NOW, 1600 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                    checkWindow(self->writing && self->decor.marker.hidden &&
                                    hypot(NSMidX(self->panel.frame) - start.x,
                                          NSMidY(self->panel.frame) - self->size * .40824829046 - start.y) >
                                        .55 * self->size,
                                @"Did not yield a second time after keyboard activity");
                    puts("pursuit passed, typing return passed, typing re-entry passed");
                    fflush(stdout);
                    [NSApp terminate:nil];
                });
        });
    });
}

// Run the actual display scheduler with one synthetic order, then provide
// no further input. Assertions touch only our own hidden layers and frames.
- (void)checkPursuit {
    NSRect rect = screen.frame;
    CGFloat distance = MIN(530., .34 * NSWidth(rect));
    NSPoint goal = NSMakePoint(NSMidX(rect) + distance, NSMidY(rect));
    CGFloat before = panel.frame.origin.x;
    checkWindow(NSWidth(panel.frame) < size * 2.1 && NSWidth(pin.frame) < size * 1.35, @"Unbounded overlay");
    [self event:0 point:goal];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 80 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
        NSPoint p = self->pin.frame.origin;
        NSPoint local = self->decor.marker.superlayer.position;
        checkWindow(hypot(p.x + local.x - goal.x, p.y + local.y - goal.y) < .001, @"Misplaced red dot");
        checkWindow(fabs(self->panel.frame.origin.x - before) < distance * .4, @"Agent warped on input");
        checkWindow(self->lastClip == 11 && self->deadline > 0, @"Autonomous run did not start");
        int marks = pins, steps = submits;
        double submitted = self->inputFrame;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 610 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
            checkWindow(self->panel.frame.origin.x > before + distance * .21,
                        @"No pursuit after events stopped");
            checkWindow(marks == pins && submits > steps + 5, @"Marker moved with the agent");
            checkWindow(submitted == self->inputFrame, @"Animation consumed the input slot");
            checkWindow(NSEqualPoints(p, self->pin.frame.origin), @"Endpoint drift");
            dispatch_after(
                dispatch_time(DISPATCH_TIME_NOW, 2600 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                    CGFloat x = NSMidX(self->panel.frame),
                            y = NSMidY(self->panel.frame) - self->size * .40824829046;
                    checkWindow(hypot(x - goal.x, y - goal.y) < self->size * .34, @"Did not arrive");
                    checkWindow(self->lastClip == 1 || self->lastClip == 0 || self->lastClip == 6 ||
                                    (self->lastClip >= 17 && self->lastClip <= 22),
                                @"Did not settle");
                    checkWindow(marks == pins, @"Marker was resubmitted");
                    [self checkTypingReturn];
                });
        });
    });
}

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    checking = getenv("OWL_CHECK") != NULL;
    // Hidden test processes share the bundle ID with the live app. Never
    // seed their rendering or assertions from the user's saved preferences.
    BOOL smoke = getenv("OWL_SMOKE") != NULL;
    NSUserDefaults *preferences = mode || checking || smoke ? nil : NSUserDefaults.standardUserDefaults;
    behavior = [[OwlBehavior alloc] initWithStore:preferences];
    commands = [preferences boolForKey:@"OwlClickToMove"];
    if (preferences && [NSProcessInfo.processInfo.arguments containsObject:@"--enable-arrow-replacement"])
        [preferences setBool:YES forKey:@"OwlReplaceArrow"];
    arrowEnabled = [preferences boolForKey:@"OwlReplaceArrow"];
    size = getenv("OWL_CHASE") ? 96
           : checking          ? 192
           : mode == 6         ? 96
           : mode              ? 48
                               : ([preferences doubleForKey:@"OwlSize"] ?: 96);
    size = MIN(320., MAX(32., round(size)));
    if (preferences) {
        double stored = [preferences doubleForKey:@"OwlBallDiameter"];
        ballSize = stored > 0. ? fmin(64., fmax(8., round(stored)))
                               : round(fmin(41., fmax(11.2, 6.3 + .126 * size)));
    }
    deadline = animation = -1;
    panel = overlay(NSStatusWindowLevel + 1);
    pin = overlay(NSStatusWindowLevel + 2);
    [self trackBallWindow:pin];
    if (!getenv("OWL_ATLAS"))
        renderer = [Renderer new];
    if (renderer) {
        sprite = renderer.layer;
    } else
        sprite = [CALayer layer];
    if (checking || mode)
        NSLog(@"Renderer: %@", renderer ? @"Metal" : @"Atlas");
    if (checking && renderer)
        renderer.capture = @"work/metal.png";
    [panel.contentView.layer addSublayer:sprite];
    decor = [[Decorations alloc] initIn:panel.contentView.layer hotspot:pin.contentView.layer];
    plainBall = decor.marker.contents;
    decor.realBall = renderer != nil;
    if (renderer)
        decor.marker.contents = nil;
    decor.showDot = ![preferences boolForKey:@"OwlHideDot"];
    decor.showEffects = ![preferences boolForKey:@"OwlHideEffects"];
    frame = -1;
    __weak Owl *weak = self;
    timer = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(timer, ^{
        Owl *o = weak;
        if (o) {
            o->deadline = -1;
            wakes++;
            [o present];
        }
    });
    dispatch_resume(timer);
    avoidWriting = smoke || (preferences && ![preferences boolForKey:@"OwlKeepWriting"]);
    [self reset];
    if (smoke && getenv("OWL_CHASE")) {
        NSPoint p = pin.frame.origin;
        NSPoint local = decor.marker.superlayer.position;
        NSRect primary = screens.firstObject.frame;
        checkWindow(hypot(p.x + local.x - NSMidX(primary), p.y + local.y - NSMidY(primary)) < .001,
                    @"Misplaced initial red dot");
        // Start the timed gesture once AppKit can service the display timer.
        dispatch_async(dispatch_get_main_queue(), ^{
            [self checkPursuit];
        });
        return;
    }
    if (checking) {
        // Queue fixtures locally. Nothing is posted to the user's desktop.
        CGEventType types[] = {kCGEventLeftMouseDown, kCGEventLeftMouseDragged, kCGEventLeftMouseUp,
                               kCGEventRightMouseDown, kCGEventMouseMoved};
        CGPoint samples[] = {
            {-1980.375, 834.125}, {380.5, -250.5}, {1412.25, 1210.25}, {0, 0}, {401.125, 0.125}};
        CGFloat top = NSMaxY(screens.firstObject.frame);
        for (size_t i = 0; i < sizeof(types) / sizeof(types[0]); ++i) {
            CGEventRef raw = CGEventCreateMouseEvent(NULL, types[i], samples[i],
                                                     i == 3 ? kCGMouseButtonRight : kCGMouseButtonLeft);
            checkWindow(raw != NULL, @"No test mouse event");
            NSEvent *event = [NSEvent eventWithCGEvent:raw];
            CFRelease(raw);
            NSPoint got = mouseEventPoint(event);
            checkWindow(got.x == samples[i].x && got.y == top - samples[i].y,
                        @"Event time coordinates lost in transit");
        }
        checkWindow(panel.ignoresMouseEvents && !panel.canBecomeKeyWindow && pin.ignoresMouseEvents &&
                        !pin.canBecomeKeyWindow,
                    @"Panel must be passive");
        [CATransaction flush];
        if (renderer) {
            double t = now();
            reset_motion();
            input_event(3, 360, 360, t);
            Output p = sample_frame(t + .09, size, 0, 0, 1440, 900);
            checkWindow(p.clip == 5, @"Tap not dispatched");
            renderer.capture = @"work/metal-tap.png";
            [renderer draw:pose_for(t + .09)];
            p = sample_frame(t + 20, size, 0, 0, 1440, 900);
            p = sample_frame(t + 20.1, size, 0, 0, 1440, 900);
            pose_for(t + 20.1);
            p = sample_frame(t + 24, size, 0, 0, 1440, 900);
            checkWindow(p.next < 0 && p.clip == 9, @"No sleep deadline");
            renderer.capture = @"work/metal-sleep.png";
            [renderer draw:pose_for(t + 24)];
            renderer.capture = nil;
        } else {
            int w = round(size * 3);
            CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
            CGContextRef ctx =
                CGBitmapContextCreate(NULL, w, w, 8, w * 4, cs, (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
            CGContextScaleCTM(ctx, 2, 2);
            [sprite renderInContext:ctx];
            CGImageRef snap = CGBitmapContextCreateImage(ctx);
            CGImageDestinationRef out = CGImageDestinationCreateWithURL(
                (__bridge CFURLRef)[NSURL fileURLWithPath:@"work/native.png"], CFSTR("public.png"), 1, NULL);
            CGImageDestinationAddImage(out, snap, NULL);
            CGImageDestinationFinalize(out);
            CFRelease(out);
            CGImageRelease(snap);
            CGContextRelease(ctx);
            CGColorSpaceRelease(cs);
        }
        [self checkActions];
        [self checkPointer];
        [self suspend:nil];
        checkWindow(locked && deadline < 0 && !panel.isVisible && !pin.isVisible, @"Sleep failed");
        [self resume:nil];
        checkWindow(!locked && deadline >= 0, @"Wake failed");
        [NSApp terminate:nil];
        return;
    }
    if (mode) {
        [CATransaction flush];
        [self benchmark];
        if (mode != 5)
            return;
    }
    if (!getenv("OWL_SMOKE")) {
        status = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        status.button.image = owlStatusImage();
        status.button.toolTip = @"Sovushka Cursor";
    }

    NSMenu *menu = [NSMenu new];
    menu.delegate = self;
    [menu addItemWithTitle:@"Settings…" action:@selector(showSettings:) keyEquivalent:@","].target = self;
    NSMenuItem *pauseItem = [menu addItemWithTitle:@"Pause" action:@selector(toggle:) keyEquivalent:@""];
    pauseItem.target = self;
    services = [[OwlMenu alloc] initWithMenu:menu status:status];
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"Quit" action:@selector(terminate:) keyEquivalent:@"q"];
    status.menu = menu;
    if (getenv("OWL_SMOKE")) {
        checkWindow(menu.numberOfItems == 9 && !settings && owlStatusImage().isTemplate &&
                        NSApp.activationPolicy == NSApplicationActivationPolicyAccessory &&
                        [menu itemAtIndex:0].action == @selector(showSettings:),
                    @"Settings controls leaked into menu");
        checkWindow([[menu itemAtIndex:0].title isEqualToString:@"Settings…"] &&
                        [pauseItem.title isEqualToString:@"Pause"] &&
                        [[menu itemAtIndex:3].title isEqualToString:@"Open at Login"] &&
                        [[menu itemAtIndex:5].title isEqualToString:@"Check for Updates…"] &&
                        [[menu itemAtIndex:6].title isEqualToString:@"Notify Me About Updates"] &&
                        [[menu itemAtIndex:8].title isEqualToString:@"Quit"],
                    @"Unexpected menu language");
        [self toggle:pauseItem];
        checkWindow([pauseItem.title isEqualToString:@"Resume"], @"Missing Resume title");
        checkWindow(paused && !panel.isVisible && !pin.isVisible, @"Pause did not hide the panel");
        [self spaceChanged:nil];
        checkWindow(deadline < 0 && !panel.isVisible && !pin.isVisible, @"Rejoined while paused");
        [self toggle:pauseItem];
        checkWindow(!paused && panel.isVisible && pin.isVisible, @"Resume did not restore the panel");
        size = 139;
        ballSize = 24;
        [self buildSettings];
        settings.arrow.state = NSControlStateValueOn;
        [self preferenceChanged:OwlReplaceArrow];
        checkWindow(arrowEnabled && !arrow.resolved && !arrow.held, @"No real cursor in automated tests");
        [settings verify];
        checkWindow(size == 32 && ballSize == 64 && pin.frame.size.width >= 174 &&
                        fabs(decor.marker.bounds.size.width - 172.8) < .001,
                    @"Large ball clipped");
        settings.ballSlider.integerValue = 24;
        [self preferenceChanged:OwlDiameter];
        settings.heightSlider.integerValue = 137;
        [self preferenceChanged:OwlHeight];
        checkWindow(size == 137 && ballSize == 24 && panel.ignoresMouseEvents, @"Independent sizing failed");
        settings.dot.state = NSControlStateValueOff;
        [self preferenceChanged:OwlBall];
        checkWindow(decor.marker.hidden && !decor.showDot && !settings.arrow.enabled && !arrow.held,
                    @"Marker toggle failed");
        settings.dot.state = NSControlStateValueOn;
        [self preferenceChanged:OwlBall];
        checkWindow(settings.arrow.enabled && settings.arrow.state == NSControlStateValueOn && !arrow.held,
                    @"Replacement preference lost");
        [settings refreshArrow:YES available:NO];
        checkWindow(!settings.arrow.enabled && !settings.arrow.state,
                    @"Missing capability did not fall back");
        settings.arrow.state = NSControlStateValueOff;
        [self preferenceChanged:OwlReplaceArrow];
        checkWindow(!arrowEnabled && !arrow.resolved && !arrow.held, @"Fixture touched the system cursor");
        settings.movement.selectedSegment = 1;
        [self preferenceChanged:OwlMovement];
        NSPoint aim = NSMakePoint(NSMidX(screen.frame) + 274., NSMidY(screen.frame) + .25);
        [self event:3 point:aim];
        [self present];
        NSPoint untouched = pin.frame.origin;
        NSPoint raw = NSMakePoint(aim.x - 449.25, aim.y + 46.50);
        [self event:0 point:raw];
        [self present];
        checkWindow(commands && NSEqualPoints(destination(), aim) &&
                        NSEqualPoints(pin.frame.origin, untouched),
                    @"Order lost on hover");
        checkWindow(cursorPanel.isVisible && cursorPanel.ignoresMouseEvents &&
                        !cursorPanel.canBecomeKeyWindow,
                    @"Command dot must be passive");
        NSPoint cursor = cursorPanel.frame.origin;
        checkWindow(hypot(cursor.x + cursorDot.position.x - raw.x, cursor.y + cursorDot.position.y - raw.y) <
                        .001,
                    @"Command dot lost");
        // All these panels are transparent smoke fixtures. Simulate the
        // order of callbacks when only one surface returns from fullscreen.
        for (NSWindow *w in @[ panel, pin, cursorPanel ]) {
            NSWindowCollectionBehavior required = NSWindowCollectionBehaviorCanJoinAllSpaces |
                                                  NSWindowCollectionBehaviorStationary |
                                                  NSWindowCollectionBehaviorFullScreenAuxiliary;
            if (@available(macOS 13.0, *))
                required |= NSWindowCollectionBehaviorCanJoinAllApplications;
            checkWindow((w.collectionBehavior & required) == required && !w.hidesOnDeactivate && !w.canHide &&
                            !w.canBecomeKeyWindow && !w.canBecomeMainWindow && w.ignoresMouseEvents &&
                            (w.styleMask & NSWindowStyleMaskNonactivatingPanel),
                        @"A passive panel is missing its Space policy");
        }
        [pin orderOut:nil];
        [cursorPanel orderOut:nil];
        [self spaceChanged:nil];
        checkWindow(refreshOrder && frame < 0 && deadline >= 0, @"Missing Space refresh");
        [self present];
        checkWindow(panel.isVisible && pin.isVisible && cursorPanel.isVisible && !refreshOrder &&
                        NSEqualPoints(destination(), aim),
                    @"Surface or command lost during rejoin");
        [panel orderOut:nil];
        [self spaceChanged:nil];
        [self present];
        checkWindow(panel.isVisible && pin.isVisible && cursorPanel.isVisible, @"Character still hidden");
        [self suspend:nil];
        [self spaceChanged:nil];
        checkWindow(!panel.isVisible && !pin.isVisible && !cursorPanel.isVisible && deadline < 0,
                    @"Visible while locked");
        [self resume:nil];
        [self event:3 point:aim];
        [self present];
        [self event:0 point:raw];
        [self present];
        for (int i = 0; i < 2000; i++)
            [self considerInsertion:NSMakePoint(raw.x + i * .001, raw.y)];
        checkWindow(insertionAt > now() && fabs(insertionPoint.x - raw.x - 1.999) < .00001,
                    @"Insertion was not coalesced");
        [self clearWriting];
        checkWindow(insertionAt == 0, @"Stale insertion remained");
        [self protectCaret:CGRectMake(raw.x, raw.y - 10, 1, 20)];
        [self present];
        checkWindow(cursorDot.hidden && NSEqualPoints(destination(), aim), @"Text exclusion failed");
        [self protectCaret:CGRectMake(aim.x, aim.y - 10, 1, 20)];
        [self present];
        checkWindow(pin.contentView.layer.opacity == 0 && !cursorDot.hidden,
                    @"Independent goal exclusion failed");
        settings.typing.state = NSControlStateValueOff;
        [self preferenceChanged:OwlTyping];
        checkWindow(pin.contentView.layer.opacity == 1 && !avoidWriting, @"Exclusion did not clear");
        settings.typing.state = NSControlStateValueOn;
        [self preferenceChanged:OwlTyping];
        settings.movement.selectedSegment = 0;
        [self preferenceChanged:OwlMovement];
        checkWindow(!commands && !cursorPanel.isVisible, @"Command dot not removed");
        [self spaceChanged:nil];
        [self present];
        checkWindow(lastClip == 13, @"Space change not recognized");
        [self suspend:nil];
        [self suspend:[NSNotification notificationWithName:NSWorkspaceScreensDidSleepNotification
                                                    object:nil]];
        [self suspend:[NSNotification notificationWithName:NSWorkspaceSessionDidResignActiveNotification
                                                    object:nil]];
        [self resume:[NSNotification notificationWithName:NSWorkspaceScreensDidWakeNotification object:nil]];
        [self resume:[NSNotification notificationWithName:NSWorkspaceSessionDidBecomeActiveNotification
                                                   object:nil]];
        checkWindow(locked && !pin.visible && !arrow.held && deadline < 0, @"Display wake bypassed lock");
        [self resume:nil];
        checkWindow(!locked && pin.visible && !arrow.held, @"Unlock did not restore companion mode");
        puts("ready");
        fflush(stdout);
        return;
    }
    preparePointers();
    liveInput = YES;
    [NSApp addObserver:self forKeyPath:@"effectiveAppearance" options:0 context:nil];
    [NSApp addObserver:self forKeyPath:@"currentSystemPresentationOptions" options:0 context:nil];
    appearanceObserver = YES;
    [self lighting];
    codex = [OwlCodexAccess new];
    if ([NSProcessInfo.processInfo.arguments containsObject:@"--enable-codex-caret"])
        [NSUserDefaults.standardUserDefaults setBool:YES forKey:@"OwlCodexAccess"];
    codexEnabled = [NSUserDefaults.standardUserDefaults boolForKey:@"OwlCodexAccess"];
    [self updateAccess];
    if (getenv("OWL_ACCESS_STATUS") && !trusted) {
        puts("Text-click fallback");
        fflush(stdout);
    }
    if (!trusted && [NSProcessInfo.processInfo.arguments containsObject:@"--request-caret-access"])
        [self enableAccess:nil];
    [NSDistributedNotificationCenter.defaultCenter
        addObserver:self
           selector:@selector(sourceChanged:)
               name:(__bridge NSString *)kTISNotifySelectedKeyboardInputSourceChanged
             object:nil];
    NSNotificationCenter *ws = NSWorkspace.sharedWorkspace.notificationCenter;
    [ws addObserver:self
           selector:@selector(frontChanged:)
               name:NSWorkspaceDidActivateApplicationNotification
             object:nil];
    [ws addObserver:self
           selector:@selector(suspend:)
               name:NSWorkspaceSessionDidResignActiveNotification
             object:nil];
    [ws addObserver:self
           selector:@selector(resume:)
               name:NSWorkspaceSessionDidBecomeActiveNotification
             object:nil];
    [ws addObserver:self selector:@selector(suspend:) name:NSWorkspaceScreensDidSleepNotification object:nil];
    [ws addObserver:self selector:@selector(resume:) name:NSWorkspaceScreensDidWakeNotification object:nil];
    [NSDistributedNotificationCenter.defaultCenter addObserver:self
                                                      selector:@selector(suspend:)
                                                          name:@"com.apple.screenIsLocked"
                                                        object:nil];
    [NSDistributedNotificationCenter.defaultCenter addObserver:self
                                                      selector:@selector(resume:)
                                                          name:@"com.apple.screenIsUnlocked"
                                                        object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(uncovered:)
                                               name:NSWindowDidChangeOcclusionStateNotification
                                             object:panel];
    [ws addObserver:self
           selector:@selector(spaceChanged:)
               name:NSWorkspaceActiveSpaceDidChangeNotification
             object:nil];
    [self installPointerMonitors];
    if (!checking && !mode)
        [services start];
    [self updateAutomaticPause];
    [self requestPointerSnapshot];
    if ([NSProcessInfo.processInfo.arguments containsObject:@"--settings"])
        [self showSettings:nil];
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {
    [self showSettings:nil];
    return NO;
}
- (void)applicationWillTerminate:(NSNotification *)note {
    [services stop];
    liveInput = NO;
    if (appearanceObserver)
        [NSApp removeObserver:self forKeyPath:@"effectiveAppearance"];
    if (appearanceObserver)
        [NSApp removeObserver:self forKeyPath:@"currentSystemPresentationOptions"];
    [self discardObstacles];
    [self standDownArrow];
    [self removeSelectionSource];
    [codex finish];
    [self clearWriting];
    if (status)
        [NSStatusBar.systemStatusBar removeStatusItem:status];
    if (monitor)
        [NSEvent removeMonitor:monitor];
    if (localPointer)
        [NSEvent removeMonitor:localPointer];
    if (keys)
        [NSEvent removeMonitor:keys];
    dispatch_source_cancel(timer);
    if (driver)
        dispatch_source_cancel(driver);
    [NSNotificationCenter.defaultCenter removeObserver:self];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
}
@end
void desktop(void) {
    @autoreleasepool {
        begin = now();
        mode = atoi(getenv("OWL_BENCH") ?: "0");
        // The kernel releases this per-user lock on normal or abrupt termination.
        int instance = -1;
        if ((!mode || mode == 5) && !getenv("OWL_CHECK")) {
            NSString *path = [NSTemporaryDirectory()
                stringByAppendingPathComponent:getenv("OWL_SMOKE") ? @"local.sovia.sovushka.smoke.lock"
                                                                   : @"local.sovia.sovushka.lock"];
            instance = open(path.fileSystemRepresentation, O_CREAT | O_RDWR | O_CLOEXEC | O_NOFOLLOW, 0600);
            if (instance < 0) {
                perror("Sovushka lock");
                return;
            }
            if (flock(instance, LOCK_EX | LOCK_NB) != 0) {
                close(instance);
                return;
            }
        }
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) Owl *delegate = [Owl new];
        NSApp.delegate = delegate;
        @try {
            [NSApp run];
        } @finally {
            [delegate standDownArrow];
        }
        if (instance >= 0)
            close(instance);
    }
}

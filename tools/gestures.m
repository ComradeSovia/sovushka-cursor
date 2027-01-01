// Compile the shipping AppKit classifier into a test with no running app,
// event taps, real window, posted CGEvents or cross-application interaction.
#import "../apps/macos/src/mac.m"
#include <assert.h>

// These stubs must never be reached. The probe intercepts the translated
// event before it would enter the Rust bridge or present a frame.
void reset_motion(void) { abort(); }
void play_event(int k, double x, double y, double t) {
    abort();
}
PlayFrame play_frame(double t, double h, double b, int order, int dot) {
    abort();
}
const uint8_t *envelope_mesh(void) {
    abort();
}
size_t envelope_length(void) {
    abort();
}
void set_behavior(int reactions, int stories) {
    abort();
}
void text_press(void) {
    abort();
}
void obstacle_event(int k, double l, double b, double r, double u, double t) {
    abort();
}
int popup_active(double t) {
    abort();
}
void command_mode(int on) { abort(); }
void show_marble(int on) { abort(); }
void anchor_marble(int on) { abort(); }
void cursor_shape(unsigned char kind, double time) { abort(); }
void ball_diameter(double value) { abort(); }
void reserve_text(double l, double b, double r, double t) { abort(); }
void focus_text(double l, double b, double r, double u, double x, double y, double t) { abort(); }
void typing_activity(double t) { abort(); }
NSPoint destination(void) { abort(); }
Pose pose_for(double t) { abort(); }
Output sample_frame(double t, double s, double l, double b, double r, double u) { abort(); }
int input_event(int k, double x, double y, double t) { abort(); }
int pixels(double size, double scale) { abort(); }
const Spark *sparks(int index) { abort(); }

@interface GestureFixture : NSObject
@property NSEventType type;
@property(readonly) CGEventRef CGEvent;
@property(readonly) NSWindow *window;
@property(readonly) NSPoint locationInWindow;
@property NSEventPhase phase, momentumPhase;
@property BOOL hasPreciseScrollingDeltas;
@property CGFloat scrollingDeltaX, scrollingDeltaY, deltaX, magnification;
@property float rotation;
@end
@implementation GestureFixture
- (CGEventRef)CGEvent {
    return NULL;
}
- (NSWindow *)window {
    return nil;
}
- (NSPoint)locationInWindow {
    return NSMakePoint(-38.75, 952.125);
}
@end

@interface Probe : Owl
@property int lastKind;
@property NSPoint lastPoint;
@property int delivered;
@end
@implementation Probe
- (void)event:(int)kind point:(NSPoint)where {
    self.lastPoint = where;
    self.lastKind = kind;
    self.delivered++;
}
@end

static void expect(Probe *probe, id gesture, int kind) {
    int before = probe.delivered;
    probe.lastKind = 0;
    [probe gesture:gesture];
    if (probe.lastKind != kind) {
        fprintf(stderr, "Event %lu after %d deliveries: expected %d, received %d\n",
                (unsigned long)[(NSEvent *)gesture type], before, kind, probe.lastKind);
    }
    assert(probe.delivered == before + (kind != 0));
    assert(probe.lastKind == kind);
    if (kind)
        assert(NSEqualPoints(probe.lastPoint, NSMakePoint(-38.75, 952.125)));
}
int main(void) {
    @autoreleasepool {
        CGRect display = CGRectMake(-1512, -100, 1512, 982);
        CGRect caret = appCaret(CGRectMake(-1243, 342, 0, 20), 982);
        assert(caret.origin.x == -1243 && caret.origin.y == 620 && caret.size.width == 1);
        CGRect below = candidateZone(caret, display);
        assert(CGRectGetMinY(below) == 476 && CGRectContainsRect(display, below));
        CGRect edge = CGRectMake(-17, -86, 2, 20);
        CGRect above = candidateZone(edge, display);
        assert(CGRectGetMaxY(above) == 78 && CGRectGetMaxX(above) == 0);
        assert(CGRectContainsRect(above, edge));
        Probe *probe = [Probe new];
        GestureFixture *e = [GestureFixture new];
        e.type = NSEventTypeScrollWheel;
        e.scrollingDeltaY = -4;
        expect(probe, e, 4);
        e.scrollingDeltaY = 3;
        expect(probe, e, 7);
        e.hasPreciseScrollingDeltas = YES;
        expect(probe, e, 7);
        e.phase = NSEventPhaseBegan;
        expect(probe, e, 7);
        e.phase = NSEventPhaseChanged;
        e.scrollingDeltaY = -8;
        expect(probe, e, 4);
        e.phase = NSEventPhaseNone;
        e.scrollingDeltaX = 12;
        expect(probe, e, 4);
        e.phase = NSEventPhaseBegan;
        expect(probe, e, 8);
        e.scrollingDeltaX = -15;
        e.phase = NSEventPhaseChanged;
        expect(probe, e, 9);
        e.momentumPhase = NSEventPhaseChanged;
        expect(probe, e, 0);
        e.momentumPhase = NSEventPhaseNone;
        e.phase = NSEventPhaseEnded;
        expect(probe, e, 0);
        e.phase = NSEventPhaseCancelled;
        expect(probe, e, 0);
        e.phase = NSEventPhaseChanged;
        e.type = NSEventTypeRotate;
        e.rotation = -13;
        expect(probe, e, 9);
        e.type = NSEventTypeMagnify;
        e.magnification = 0.13;
        expect(probe, e, 8);
        e.type = NSEventTypeSwipe;
        e.deltaX = -1.;
        expect(probe, e, 9);
        [probe spaceChanged:nil];
        assert(probe.lastKind == 9);
        Probe *space = [Probe new];
        [space spaceChanged:nil];
        assert(space.lastKind == 8);
        [space spaceChanged:nil];
        assert(space.lastKind == 9);
        printf("PASS: wheel direction, precise scroll, momentum, rotate, pinch, swipe and Space callback.\n");
    }
    return 0;
}

// Deterministic transport test. All visibility and display calls in this
// translation unit are local fakes. This test never hides a real pointer.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#include <assert.h>

static int acquireCount, releaseCount;
static BOOL visible = YES, background, delayed, denyShow, denyHide, denyBackground;
static boolean_t testVisibility(void) { return visible; }
static CGError testSet(int32_t owner, int32_t target, CFStringRef key, CFTypeRef value) {
    assert(owner == 7 && owner == target && CFEqual(key, CFSTR("SetsCursorInBackground")));
    if (denyBackground)
        return kCGErrorFailure;
    assert(background != (value == kCFBooleanTrue));
    background = value == kCFBooleanTrue;
    return kCGErrorSuccess;
}
static CGError testHide(CGDirectDisplayID display) {
    assert(background && visible && acquireCount == releaseCount);
    if (denyHide)
        return kCGErrorFailure;
    ++acquireCount;
    if (!delayed)
        visible = NO;
    return kCGErrorSuccess;
}
static CGError testShow(CGDirectDisplayID display) {
    assert(background && acquireCount == releaseCount + 1);
    if (denyShow)
        return kCGErrorFailure;
    ++releaseCount;
    visible = YES;
    return kCGErrorSuccess;
}
#define CGDisplayHideCursor testHide
#define CGDisplayShowCursor testShow
#import "../apps/macos/src/arrow.h"
#undef CGDisplayHideCursor
#undef CGDisplayShowCursor

static OwlArrowControl fresh(void) {
    assert(!background && visible && acquireCount == releaseCount);
    return (OwlArrowControl){.property = testSet, .visible = testVisibility, .own = 7, .resolved = YES};
}

int main(void) {
    OwlArrowControl a = fresh();
    visible = NO;
    assert(!commitArrowAt(&a, YES, 0));
    uncoverArrow(&a);
    assert(!visible && !a.held && !background && !releaseCount);
    visible = YES;
    for (int i = 1; i <= 2000; ++i) {
        double t = i;
        delayed = (i % 2 == 0);
        BOOL entered = commitArrowAt(&a, YES, t);
        assert(a.held && background && entered == !delayed);
        if (delayed) {
            assert(!commitArrowAt(&a, YES, t + .004));
            assert(a.held && a.verifyAt > 0);
            if (i % 10 == 0) {
                uncoverArrow(&a);
                assert(!a.verifyAt && !a.held && visible && !background);
                continue;
            }
            visible = NO;
        }
        assert(commitArrowAt(&a, YES, t + .028));
        assert(a.held && !visible && !a.unavailable && !a.verifyAt);
        if (i % 3 == 0) {
            // A foreground app has independently restored the pointer.
            visible = YES;
            assert(!commitArrowAt(&a, YES, t + .040));
            assert(!a.held && !background && !a.unavailable);
        }
        uncoverArrow(&a);
        uncoverArrow(&a);
        assert(acquireCount == releaseCount && visible && !background);
    }
    assert(a.verified == 1800 && !a.unavailable);
    delayed = YES;
    for (int i = 0; i < 3; i++) {
        assert(!commitArrowAt(&a, YES, 2100 + i));
        assert(a.held && a.verifyAt);
        assert(!commitArrowAt(&a, YES, 2100.030 + i));
        assert(!a.held && !background && visible);
        assert(a.unavailable == (i == 2));
    }
    assert(a.fault == OwlNoTransition);
    assert(!commitArrowAt(&a, YES, 2150) && !a.held);
    visible = NO;
    assert(!newArrowContext(&a) && a.unavailable);
    visible = YES;
    assert(newArrowContext(&a) && !a.unavailable && !a.misses && !a.held);
    delayed = NO;
    assert(commitArrowAt(&a, YES, 2201));
    assert(!newArrowContext(&a) && a.held);
    uncoverArrow(&a);
    a = fresh();
    delayed = YES;
    for (int i = 0; i < 3; i++) {
        assert(!commitArrowAt(&a, YES, 2240 + i));
        assert(!commitArrowAt(&a, YES, 2240.03 + i));
    }
    assert(a.unavailable && !a.verified && !newArrowContext(&a));
    a = fresh();
    delayed = NO;
    denyHide = YES;
    assert(!commitArrowAt(&a, YES, 2300) && a.fault == OwlHideRejected && !background);
    denyHide = NO;
    a = fresh();
    denyBackground = YES;
    assert(!commitArrowAt(&a, YES, 2300) && a.fault == OwlPropertyRejected && !background);
    denyBackground = NO;
    a = fresh();
    assert(commitArrowAt(&a, YES, 2400));
    denyShow = YES;
    uncoverArrow(&a);
    assert(a.unavailable && a.held && a.fault == OwlShowRejected);
    assert(!newArrowContext(&a));
    denyShow = NO;
    uncoverArrow(&a);
    assert(!a.held && !background && visible && acquireCount == releaseCount);
    assert(a.unavailable && !newArrowContext(&a));
    puts("PASS: 2000 transitions, delayed status, external reveals, pending cancellation, balanced recovery "
         "and fail-closed paths.");
    return 0;
}

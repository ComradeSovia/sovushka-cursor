// Optional, process-local arrow replacement. AppKit thread only. No cursor
// resources or preferences are installed. Never address a foreign connection.
#import "cursor.h"
#import <CoreGraphics/CoreGraphics.h>
#include <dlfcn.h>

typedef int32_t (*OwlConnectionID)(void);
typedef CGError (*OwlSetProperty)(int32_t, int32_t, CFStringRef, CFTypeRef);
typedef boolean_t (*OwlCursorVisible)(void);

typedef NS_ENUM(unsigned char, OwlArrowFault) {
    OwlNoFailure,
    OwlUnsupported,
    OwlPropertyRejected,
    OwlHideRejected,
    OwlNoTransition,
    OwlShowRejected,
    OwlRevokeRejected
};
typedef struct {
    OwlSetProperty property;
    OwlCursorVisible visible;
    int32_t own;
    BOOL resolved, background, held, unavailable;
    double verifyAt;
    unsigned misses, verified;
    OwlArrowFault fault;
} OwlArrowControl;

// pointerKind deliberately treats unknown shapes as a round liquid ball.
// Covering an OS pointer requires a stricter, positive identity check.
static inline BOOL ordinaryArrow(NSCursor *cursor) {
    if (!cursor)
        return NO;
    preparePointers();
    const OwlStamp *arrow = &pointerLibrary.stock[0];
    return arrow->valid && NSEqualSizes(cursor.image.size, arrow->size) &&
           NSEqualPoints(cursor.hotSpot, arrow->hot) &&
           (cursor == pointerLibrary.objects[0] ||
            (stampCursor(cursor) && !memcmp(pointerLibrary.pixels, arrow->rgba, OwlStampBytes)));
}

// Availability is never assumed across OS releases. Resolution has no effect
// on the cursor. Only enter the optional path on explicit opt-in.
static inline BOOL resolveArrow(OwlArrowControl *a) {
    if (!a->resolved) {
        a->resolved = YES;
        OwlConnectionID connection = (OwlConnectionID)dlsym(RTLD_DEFAULT, "CGSMainConnectionID");
        if (!connection)
            connection = (OwlConnectionID)dlsym(RTLD_DEFAULT, "_CGSDefaultConnection");
        a->property = (OwlSetProperty)dlsym(RTLD_DEFAULT, "CGSSetConnectionProperty");
        a->visible = (OwlCursorVisible)dlsym(RTLD_DEFAULT, "CGCursorIsVisible");
        a->own = connection ? connection() : 0;
        a->unavailable = (!a->visible || !a->property || a->own <= 0);
        if (a->unavailable)
            a->fault = OwlUnsupported;
    }
    return !a->unavailable;
}

// One successful hide owns exactly one matching show. Other apps also own
// hide counts. Do not try to force a show if we don't have an outstanding one.
static inline void uncoverArrow(OwlArrowControl *a) {
    a->verifyAt = 0;
    if (a->held) {
        if (CGDisplayShowCursor(kCGDirectMainDisplay) != kCGErrorSuccess) {
            a->fault = OwlShowRejected;
            a->unavailable = YES;
            return;
        }
        a->held = NO;
    }
    if (a->background) {
        if (a->property(a->own, a->own, CFSTR("SetsCursorInBackground"), kCFBooleanFalse) !=
            kCGErrorSuccess) {
            a->fault = OwlRevokeRejected;
            a->unavailable = YES;
        } else
            a->background = NO;
    }
}

// Misses during one foreground app's cursor ownership must not disable
// another. Only forget a delayed confirmation at a real context boundary
// after this process has both verified a hide and fully released it. A
// missing API, rejected call or unbalanced claim remains a hard failure.
static inline BOOL newArrowContext(OwlArrowControl *a) {
    if (a->held || a->background || a->verifyAt || !a->verified)
        return NO;
    if (!a->unavailable) {
        a->misses = 0;
        return NO;
    }
    if (a->fault != OwlNoTransition || !a->visible || !a->visible())
        return NO;
    a->misses = 0;
    a->fault = OwlNoFailure;
    a->unavailable = NO;
    return YES;
}

// An immediate visibility read can race the WindowServer transaction.
// Keep the matching show owed even in the pending state. We will either
// observe the hide on the next display submission or release it in full.
static inline BOOL commitArrowAt(OwlArrowControl *a, BOOL allowed, double t) {
    if (!allowed || !resolveArrow(a)) {
        uncoverArrow(a);
        return NO;
    }
    if (a->held) {
        if (!a->visible()) {
            if (a->verifyAt > 0)
                a->verified++;
            a->verifyAt = 0;
            a->misses = 0;
            return YES;
        }
        if (a->verifyAt > t)
            return NO;
        // A foreground app can reveal the cursor after we already verified
        // a hide. Respect its decision and wait for fresh physical input.
        BOOL unconfirmed = a->verifyAt > 0;
        uncoverArrow(a);
        if (unconfirmed && ++a->misses >= 3) {
            a->fault = OwlNoTransition;
            a->unavailable = YES;
        }
        return NO;
    }
    if (!a->visible())
        return NO;
    if (a->property(a->own, a->own, CFSTR("SetsCursorInBackground"), kCFBooleanTrue) != kCGErrorSuccess) {
        a->fault = OwlPropertyRejected;
        a->unavailable = YES;
        return NO;
    }
    a->background = YES;
    a->held = CGDisplayHideCursor(kCGDirectMainDisplay) == kCGErrorSuccess;
    if (!a->held) {
        a->fault = OwlHideRejected;
        a->unavailable = YES;
        uncoverArrow(a);
        return NO;
    }
    if (a->visible()) {
        a->verifyAt = t + .025;
        return NO;
    }
    a->verified++;
    a->misses = 0;
    return YES;
}

static inline BOOL updateArrow(OwlArrowControl *a, BOOL allowed, NSCursor *current) {
    return commitArrowAt(a, allowed && ordinaryArrow(current), NSProcessInfo.processInfo.systemUptime);
}

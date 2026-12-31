#import <Carbon/Carbon.h>
#import "cursor.h"

// Only geometry and classification leave the worker. No AXValueAttribute,
// selected strings, key codes, window titles, or document contents are read.
typedef struct {
    CGRect caret;
    CGRect field;
    BOOL editor, excluded;
} TextInfo;

static BOOL validCaret(CGRect box) {
    return isfinite(box.origin.x) && isfinite(box.origin.y) && box.size.height >= 1 &&
           box.size.height <= 220 && box.size.width >= 0 && box.size.width <= 220;
}

static BOOL copyGeometry(AXUIElementRef field, CFStringRef name, AXValueType type, void *result) {
    CFTypeRef value = NULL;
    BOOL ok = AXUIElementCopyAttributeValue(field, name, &value) == kAXErrorSuccess && value &&
              CFGetTypeID(value) == AXValueGetTypeID() && AXValueGetType((AXValueRef)value) == type &&
              AXValueGetValue((AXValueRef)value, type, result);
    if (value)
        CFRelease(value);
    return ok;
}

// Prefer a true zero-width insertion rectangle. Several browser and native
// editors return no geometry for an empty range. Ask for the adjoining
// glyph's bounds in that case, never for the glyph itself.
static CGRect rangeGeometry(AXUIElementRef field, CFRange position) {
    AXValueRef range = AXValueCreate(kAXValueCFRangeType, &position);
    if (!range)
        return CGRectNull;
    CFTypeRef value = NULL;
    CGRect rect = CGRectNull;
    if (AXUIElementCopyParameterizedAttributeValue(field, kAXBoundsForRangeParameterizedAttribute, range,
                                                   &value) == kAXErrorSuccess &&
        value && CFGetTypeID(value) == AXValueGetTypeID() &&
        AXValueGetType((AXValueRef)value) == kAXValueCGRectType)
        AXValueGetValue((AXValueRef)value, kAXValueCGRectType, &rect);
    CFRelease(range);
    if (value)
        CFRelease(value);
    return validCaret(rect) ? rect : CGRectNull;
}

// Chromium contenteditable regions may expose numeric ranges but provide
// caret bounds only for their own opaque AX text markers. Pass them back
// unchanged. Never deserialize a marker or request the string it references.
static CGRect markerGeometry(AXUIElementRef field) {
    CFTypeRef markers = NULL, value = NULL;
    CGRect rect = CGRectNull;
    if (AXUIElementCopyAttributeValue(field, CFSTR("AXSelectedTextMarkerRange"), &markers) ==
            kAXErrorSuccess &&
        markers &&
        AXUIElementCopyParameterizedAttributeValue(field, CFSTR("AXBoundsForTextMarkerRange"), markers,
                                                   &value) == kAXErrorSuccess &&
        value && CFGetTypeID(value) == AXValueGetTypeID() &&
        AXValueGetType((AXValueRef)value) == kAXValueCGRectType)
        AXValueGetValue((AXValueRef)value, kAXValueCGRectType, &rect);
    if (value)
        CFRelease(value);
    if (markers)
        CFRelease(markers);
    return validCaret(rect) ? rect : CGRectNull;
}

static CGRect focusBounds(AXUIElementRef field, CFIndex location) {
    CGRect rect = rangeGeometry(field, CFRangeMake(location, 0));
    // On some TextKit views a zero-length range has the correct x, but
    // starts one complete line above its glyph. Correct only this precise
    // signature. A real line break or a bidi transition keeps its own box.
    if (!CGRectIsNull(rect) && rect.size.width <= 1.) {
        CGRect glyph = rangeGeometry(field, location > 0 ? CFRangeMake(location - 1, 1) : CFRangeMake(0, 1));
        CGFloat edge = location > 0 ? CGRectGetMaxX(glyph) : CGRectGetMinX(glyph);
        if (!CGRectIsNull(glyph) && fabs(edge - CGRectGetMinX(rect)) < 1.5 &&
            fabs(CGRectGetHeight(glyph) - CGRectGetHeight(rect)) < 1.5 &&
            fabs(CGRectGetMinY(glyph) - CGRectGetMaxY(rect)) < 1.5)
            rect.origin.y = glyph.origin.y;
    }
    if (CGRectIsNull(rect) && location < LONG_MAX) {
        rect = rangeGeometry(field, CFRangeMake(location, 1));
        if (!CGRectIsNull(rect))
            rect.size.width = 1;
    }
    if (CGRectIsNull(rect) && location > 0) {
        rect = rangeGeometry(field, CFRangeMake(location - 1, 1));
        if (!CGRectIsNull(rect)) {
            rect.origin.x = CGRectGetMaxX(rect);
            rect.size.width = 1;
        }
    }
    return rect;
}

// Called only with existing Accessibility access. The worker owns each
// created/copied CF object and releases it before returning to AppKit.
static TextInfo insertionBounds(pid_t pid) {
    TextInfo result = {CGRectNull, CGRectNull, NO, NO};
    if (pid <= 0)
        return result;
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app)
        return result;
    AXUIElementSetMessagingTimeout(app, 0.06f);
    CFTypeRef focus = NULL, role = NULL, subrole = NULL;
    if (AXUIElementCopyAttributeValue(app, kAXFocusedUIElementAttribute, &focus) == kAXErrorSuccess &&
        focus && CFGetTypeID(focus) == AXUIElementGetTypeID()) {
        AXUIElementRef field = (AXUIElementRef)focus;
        AXUIElementSetMessagingTimeout(field, 0.06f);
        AXUIElementCopyAttributeValue(field, kAXSubroleAttribute, &subrole);
        if (subrole && CFEqual(subrole, kAXSecureTextFieldSubrole)) {
            result.excluded = YES;
        } else {
            AXUIElementCopyAttributeValue(field, kAXRoleAttribute, &role);
            result.editor = role && (CFEqual(role, kAXTextAreaRole) || CFEqual(role, kAXTextFieldRole) ||
                                     CFEqual(role, kAXComboBoxRole));
            CFRange pos = {0, 0};
            if (copyGeometry(field, kAXSelectedTextRangeAttribute, kAXValueCFRangeType, &pos) &&
                pos.location >= 0 && pos.length >= 0 && pos.location < LONG_MAX - pos.length) {
                result.caret = focusBounds(field, pos.location + pos.length);
                if (!CGRectIsNull(result.caret))
                    result.editor = YES;
            }
            if (result.editor && CGRectIsNull(result.caret))
                result.caret = markerGeometry(field);
            if (result.editor && CGRectIsNull(result.caret)) {
                CGRect rect = CGRectZero;
                if (copyGeometry(field, kAXPositionAttribute, kAXValueCGPointType, &rect.origin) &&
                    copyGeometry(field, kAXSizeAttribute, kAXValueCGSizeType, &rect.size) &&
                    isfinite(rect.origin.x) && isfinite(rect.origin.y) && isfinite(rect.size.width) &&
                    isfinite(rect.size.height) && !CGRectIsEmpty(rect))
                    result.field = rect;
            }
            result.excluded = role && (CFEqual(role, kAXButtonRole) || CFEqual(role, kAXMenuItemRole) ||
                                       CFEqual(role, kAXCheckBoxRole) || CFEqual(role, kAXSliderRole));
        }
    }
    if (subrole)
        CFRelease(subrole);
    if (role)
        CFRelease(role);
    if (focus)
        CFRelease(focus);
    CFRelease(app);
    return result;
}

// Some cross-process cursors have no AppKit representation. A missing
// cursor is inconclusive, never a reason to clear an established edit.
static BOOL isTextCursor(NSCursor *cursor) {
    OwlPointer kind = pointerKind(cursor);
    return kind == OwlText || kind == OwlVerticalText;
}

static CGRect estimatedLine(CGPoint p, CGRect field) {
    if (!CGRectIsNull(field) && !CGRectContainsPoint(field, p)) {
        p.x = CGRectGetMinX(field) + MIN(12., CGRectGetWidth(field) * .5);
        p.y = CGRectGetMaxY(field) - MIN(16., CGRectGetHeight(field) * .5);
    }
    return CGRectMake(p.x - .5, p.y - 10, 1, 20);
}

// Accessibility uses a top-left origin on the primary display. AppKit uses
// the bottom-left. Never multiply these logical coordinates by backing scale.
static CGRect appCaret(CGRect box, CGFloat primaryTop) {
    return CGRectMake(box.origin.x, primaryTop - CGRectGetMaxY(box), MAX(1, box.size.width), box.size.height);
}

// Predict a candidate strip below the caret. Near the bottom reserve it
// above instead. Include the marked line and room for a wrapped second row.
static CGRect candidateZone(CGRect caret, CGRect display) {
    CGFloat width = MIN(CGRectGetWidth(display), MAX(436., CGRectGetWidth(caret) + 124.));
    CGFloat x = MIN(MAX(CGRectGetMinX(display), CGRectGetMinX(caret) - 82.), CGRectGetMaxX(display) - width);
    CGFloat above = 27., below = 144.;
    if (CGRectGetMinY(caret) - CGRectGetMinY(display) < 150 &&
        CGRectGetMaxY(display) - CGRectGetMaxY(caret) > 150) {
        above = 144.;
        below = 27.;
    }
    return CGRectIntersection(
        display, CGRectMake(x, CGRectGetMinY(caret) - below, width, above + below + CGRectGetHeight(caret)));
}

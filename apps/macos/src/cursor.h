#import <AppKit/AppKit.h>

// Read-only shape hints. Never set, push or hide the system cursor.
typedef NS_ENUM(unsigned char, OwlPointer) {
    OwlArrow = 0,
    OwlText = 1,
    OwlLink = 2,
    OwlHorizontal = 3,
    OwlVertical = 4,
    OwlDescending = 5,
    OwlAscending = 6,
    OwlOpen = 7,
    OwlClosed = 8,
    OwlFine = 9,
    OwlVerticalText = 10
};

// currentSystemCursor can return a fresh wrapper, even for an arrow.
// Match just the cursor's own AppKit artwork. Never sample window pixels.
// All calls, including the fixed-size scratch bitmap, are main-thread only.
enum { OwlStampEdge = 24, OwlStampBytes = OwlStampEdge * OwlStampEdge * 4 };
typedef struct {
    NSPoint hot;
    NSSize size;
    OwlPointer kind;
    BOOL valid;
    unsigned char rgba[OwlStampBytes];
} OwlStamp;
static struct {
    NSCursor *objects[48];
    OwlStamp stock[48];
    int count;
    CGContextRef context;
    unsigned char pixels[OwlStampBytes];
} pointerLibrary;

static BOOL stampCursor(NSCursor *cursor) {
    if (!pointerLibrary.context)
        return NO;
    CGImageRef image = [cursor.image CGImageForProposedRect:NULL context:nil hints:nil];
    if (!image)
        return NO;
    CGRect box = CGRectMake(0, 0, OwlStampEdge, OwlStampEdge);
    CGContextClearRect(pointerLibrary.context, box);
    CGContextDrawImage(pointerLibrary.context, box, image);
    return YES;
}
static void registerPointer(NSCursor *cursor, OwlPointer kind) {
    if (!cursor || pointerLibrary.count >= 48)
        return;
    int i = pointerLibrary.count++;
    pointerLibrary.objects[i] = cursor;
    OwlStamp *stamp = &pointerLibrary.stock[i];
    stamp->hot = cursor.hotSpot;
    stamp->size = cursor.image.size;
    stamp->kind = kind;
    stamp->valid = stampCursor(cursor);
    if (stamp->valid)
        memcpy(stamp->rgba, pointerLibrary.pixels, OwlStampBytes);
}
static void preparePointers(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        // Own one bitmap for the lifetime of the process. The table retains
        // only AppKit templates, never an application's custom cursor.
        CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
        pointerLibrary.context =
            CGBitmapContextCreate(pointerLibrary.pixels, OwlStampEdge, OwlStampEdge, 8, OwlStampEdge * 4,
                                  space, kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(space);
        registerPointer(NSCursor.arrowCursor, OwlArrow);
        registerPointer(NSCursor.IBeamCursor, OwlText);
        registerPointer(NSCursor.IBeamCursorForVerticalLayout, OwlVerticalText);
        registerPointer(NSCursor.pointingHandCursor, OwlLink);
        registerPointer(NSCursor.dragLinkCursor, OwlLink);
        registerPointer(NSCursor.openHandCursor, OwlOpen);
        registerPointer(NSCursor.closedHandCursor, OwlClosed);
        registerPointer(NSCursor.crosshairCursor, OwlFine);
        registerPointer(NSCursor.resizeLeftCursor, OwlHorizontal);
        registerPointer(NSCursor.resizeRightCursor, OwlHorizontal);
        registerPointer(NSCursor.resizeLeftRightCursor, OwlHorizontal);
        registerPointer(NSCursor.resizeUpCursor, OwlVertical);
        registerPointer(NSCursor.resizeDownCursor, OwlVertical);
        registerPointer(NSCursor.resizeUpDownCursor, OwlVertical);
        if (@available(macOS 15.0, *)) {
            registerPointer(NSCursor.columnResizeCursor, OwlHorizontal);
            registerPointer(NSCursor.rowResizeCursor, OwlVertical);
            NSCursorFrameResizePosition corners[] = {
                NSCursorFrameResizePositionTop,      NSCursorFrameResizePositionBottom,
                NSCursorFrameResizePositionLeft,     NSCursorFrameResizePositionRight,
                NSCursorFrameResizePositionTopLeft,  NSCursorFrameResizePositionBottomRight,
                NSCursorFrameResizePositionTopRight, NSCursorFrameResizePositionBottomLeft};
            const OwlPointer shapes[] = {OwlVertical, OwlHorizontal, OwlDescending, OwlAscending};
            for (int i = 0; i < 8; i++) {
                for (NSUInteger d = NSCursorFrameResizeDirectionsInward;
                     d <= NSCursorFrameResizeDirectionsAll; d++)
                    registerPointer([NSCursor frameResizeCursorFromPosition:corners[i] inDirections:d],
                                    shapes[i / 2]);
            }
        }
    });
}
static OwlPointer pointerKind(NSCursor *cursor) {
    if (!cursor)
        return OwlArrow;
    preparePointers();
    NSSize size = cursor.image.size;
    NSPoint hot = cursor.hotSpot;
    int best = 7 * OwlStampBytes;
    OwlPointer kind = OwlArrow;
    BOOL loaded = NO;
    for (int i = 0; i < pointerLibrary.count; i++) {
        const OwlStamp *stamp = &pointerLibrary.stock[i];
        if (pointerLibrary.objects[i] == cursor)
            return stamp->kind;
        if (!stamp->valid || fabs(size.width - stamp->size.width) > .75 ||
            fabs(size.height - stamp->size.height) > .75 || fabs(hot.x - stamp->hot.x) > .75 ||
            fabs(hot.y - stamp->hot.y) > .75)
            continue;
        // The default result also covers private cursors of arrow size.
        if (stamp->kind == OwlArrow)
            return OwlArrow;
        if (!loaded && !stampCursor(cursor))
            return OwlArrow;
        loaded = YES;
        int error = 0;
        for (int p = 0; p < OwlStampBytes; p++)
            error += abs((int)pointerLibrary.pixels[p] - stamp->rgba[p]);
        if (error == 0)
            return stamp->kind;
        if (error < best) {
            best = error;
            kind = stamp->kind;
        }
    }
    return kind;
}

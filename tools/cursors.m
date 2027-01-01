// No global input or permission required. AppKit sometimes returns a new
// NSCursor wrapper around a standard image. Exercise that specific path.
#import <Cocoa/Cocoa.h>
#import "../apps/macos/src/writing.h"
#import "../apps/macos/src/arrow.h"
#include <assert.h>

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        preparePointers();
        assert(pointerKind(nil) == OwlArrow);
        assert(!ordinaryArrow(nil));
        OwlArrowControl disabled = {0};
        assert(!updateArrow(&disabled, NO, NSCursor.arrowCursor));
        assert(!disabled.resolved && !disabled.held);
        int mask = 0;
        for (int i = 0; i < pointerLibrary.count; i++) {
            NSCursor *stock = pointerLibrary.objects[i];
            NSCursor *wrapper = [[NSCursor alloc] initWithImage:stock.image hotSpot:stock.hotSpot];
            OwlPointer expected = pointerLibrary.stock[i].kind;
            if (pointerKind(wrapper) != expected) {
                fprintf(stderr, "Stock %d = %d, wrapper = %d\n", i, expected, pointerKind(wrapper));
                return 1;
            }
            assert(isTextCursor(wrapper) == (expected == OwlText || expected == OwlVerticalText));
            assert(ordinaryArrow(wrapper) == (i == 0));
            assert(ordinaryArrow(stock) == (i == 0));
            mask |= 1 << expected;
        }
        if (@available(macOS 15.0, *))
            assert(mask == 2047);
        NSCursor *arrow = NSCursor.arrowCursor;
        NSImage *custom = [[NSImage alloc] initWithSize:arrow.image.size];
        NSCursor *impostor = [[NSCursor alloc] initWithImage:custom hotSpot:arrow.hotSpot];
        assert(!ordinaryArrow(impostor));
        assert(!updateArrow(&disabled, YES, impostor) && !disabled.resolved);
        NSPoint shifted = arrow.hotSpot;
        shifted.x += .125;
        assert(!ordinaryArrow([[NSCursor alloc] initWithImage:arrow.image hotSpot:shifted]));
        NSCursor *text = NSCursor.IBeamCursor;
        NSImage *blank = [[NSImage alloc] initWithSize:text.image.size];
        assert(pointerKind([[NSCursor alloc] initWithImage:blank hotSpot:text.hotSpot]) == OwlArrow);
        printf("PASS: %d cursor templates, wrapper copies, I-beams and unknown fallback\n",
               pointerLibrary.count);
    }
}

// A controlled native text provider and its client. Never observe the user's
// frontmost application, request trust, inject events or order a window on screen.
#import <Cocoa/Cocoa.h>
#import "../apps/macos/src/writing.h"

@interface OwlEditorApp : NSApplication
@property(nonatomic, strong) NSTextView *sample;
@end
@implementation OwlEditorApp
- (id)accessibilityFocusedUIElement {
    return self.sample;
}
@end

// A background process with no visible windows can be its own AX focus.
// In that case run a second, explicitly labelled provider. Only the two
// numeric AppKit queries are forwarded. The client and layout stay real.
@interface OwlRangeProvider : OwlEditorApp
@end
@implementation OwlRangeProvider
- (NSRange)accessibilitySelectedTextRange {
    return self.sample.accessibilitySelectedTextRange;
}
- (NSRect)accessibilityFrameForRange:(NSRange)range {
    return [self.sample accessibilityFrameForRange:range];
}
@end

static int editor(BOOL forward) {
    Class provider = forward ? OwlRangeProvider.class : OwlEditorApp.class;
    OwlEditorApp *app = (OwlEditorApp *)[provider sharedApplication];
    [app setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [app finishLaunching];
    NSRect rect = NSMakeRect(240, 320, 480, 180);
    NSWindow *win = [[NSWindow alloc] initWithContentRect:rect
                                                styleMask:NSWindowStyleMaskBorderless
                                                  backing:NSBackingStoreBuffered
                                                    defer:NO];
    win.ignoresMouseEvents = YES;
    win.alphaValue = 0;
    NSTextView *text = [[NSTextView alloc] initWithFrame:win.contentView.bounds];
    text.font = [NSFont systemFontOfSize:20];
    text.automaticSpellingCorrectionEnabled = NO;
    text.continuousSpellCheckingEnabled = NO;
    [win.contentView addSubview:text];
    app.sample = text;
    [win makeFirstResponder:text];
    // Fixed strings are created inside this test. Only geometric rectangles
    // are passed to the parent for numerical comparison.
    NSArray *samples = @[ @"A", @" short sentence", @"\nAnother line", @" here." ];
    for (NSString *sample in samples) {
        [text insertText:sample replacementRange:text.selectedRange];
        [text.layoutManager ensureLayoutForTextContainer:text.textContainer];
        NSRect line = [text firstRectForCharacterRange:text.selectedRange actualRange:NULL];
        if (win.isVisible || win.isKeyWindow || !validCaret(line))
            return 4;
        printf("%.4f %.4f\n", NSMinX(line), NSMidY(line));
        fflush(stdout);
        NSDate *end = [NSDate dateWithTimeIntervalSinceNow:.44];
        while (end.timeIntervalSinceNow > 0)
            [[NSRunLoop mainRunLoop] runUntilDate:end];
    }
    return 0;
}

enum { TestAppFocus = 79 };
static int verifyEditor(BOOL forward) {
    NSTask *child = [NSTask new];
    child.executableURL = NSBundle.mainBundle.executableURL;
    child.arguments = @[ forward ? @"--ranges" : @"--editor" ];
    NSPipe *pipe = [NSPipe pipe];
    child.standardOutput = pipe;
    if (![child launchAndReturnError:NULL])
        return 2;
    FILE *stream = fdopen(dup(pipe.fileHandleForReading.fileDescriptor), "r");
    if (!stream)
        return 3;
    pid_t editorPID = child.processIdentifier;
    int n = 0, matched = 0, root = 0;
    double x, y;
    CGFloat top = NSMaxY(NSScreen.screens.firstObject.frame);
    while (fscanf(stream, "%lf %lf", &x, &y) == 2 && child.running) {
        TextInfo bounds = insertionBounds(editorPID);
        AXUIElementRef own = AXUIElementCreateApplication(editorPID);
        CFTypeRef node = NULL;
        if (own &&
            AXUIElementCopyAttributeValue(own, kAXFocusedUIElementAttribute, &node) == kAXErrorSuccess &&
            node && CFEqual(node, own))
            ++root;
        if (node)
            CFRelease(node);
        if (own)
            CFRelease(own);
        if (validCaret(bounds.caret)) {
            CGRect line = appCaret(bounds.caret, top);
            if (fabs(CGRectGetMinX(line) - x) < 2. && fabs(CGRectGetMidY(line) - y) < 3.)
                ++matched;
        }
        ++n;
    }
    fclose(stream);
    [child waitUntilExit];
    printf("%s, %d/%d matching insertion rectangles, %d application-level focus results.\n",
           forward ? "Native child with range relay" : "Native child editor", matched, n, root);
    if (n != 4 || child.terminationStatus != 0)
        return 5;
    if (matched == n)
        return 0;
    return !forward && root == n && matched == 0 ? TestAppFocus : 5;
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc == 2 && !strcmp(argv[1], "--editor"))
            return editor(NO);
        if (argc == 2 && !strcmp(argv[1], "--ranges"))
            return editor(YES);
        if (!AXIsProcessTrusted()) {
            puts("SKIP: the separate test client has no Accessibility access.");
            return getenv("OWL_REQUIRE_CHILD_AX") ? 5 : 0;
        }
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        int result = verifyEditor(NO);
        if (result != TestAppFocus)
            return result;
        puts("INCONCLUSIVE: the hidden editor was never the focused AX element.");
        int geometry = verifyEditor(YES);
        return getenv("OWL_REQUIRE_CHILD_AX") ? TestAppFocus : geometry;
    }
}

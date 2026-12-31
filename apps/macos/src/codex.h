// Optional, explicitly enabled integration for the Codex chat editor.
// macOS builds based on Chromium can expose only a native window shell
// until an assistive client has requested the web accessibility subtree.
// This is an application-scoped request, never a system-wide preference.
#import <AppKit/AppKit.h>

static BOOL codexApplication(NSRunningApplication *app) {
    return app && !app.terminated && app.activationPolicy == NSApplicationActivationPolicyRegular &&
           [app.bundleIdentifier isEqualToString:@"com.openai.codex"];
}

@interface OwlCodexAccess : NSObject
- (void)select:(NSRunningApplication *)front enabled:(BOOL)enabled ready:(dispatch_block_t)refresh;
- (void)finish;
@end

@implementation OwlCodexAccess {
    // All selection state belongs to the AppKit thread. The queue is the
    // sole owner of the retained AX reference, including its final release.
    dispatch_queue_t worker;
    NSRunningApplication *selected;
    AXUIElementRef acquired;
    NSUInteger generation;
}
- (instancetype)init {
    if ((self = [super init]))
        worker = dispatch_queue_create("local.sovia.sovushka.codex", DISPATCH_QUEUE_SERIAL);
    return self;
}
- (void)releaseRequest {
    if (acquired) {
        AXUIElementSetAttributeValue(acquired, CFSTR("AXEnhancedUserInterface"), kCFBooleanFalse);
        CFRelease(acquired);
        acquired = NULL;
    }
}
- (void)select:(NSRunningApplication *)front enabled:(BOOL)enabled ready:(dispatch_block_t)refresh {
    NSRunningApplication *target = enabled && codexApplication(front) ? front : nil;
    if (selected == target || [selected isEqual:target])
        return;
    selected = target;
    NSUInteger ticket = ++generation;
    dispatch_async(worker, ^{
        [self releaseRequest];
        if (!codexApplication(target) || !AXIsProcessTrusted())
            return;
        AXUIElementRef app = AXUIElementCreateApplication(target.processIdentifier);
        if (!app)
            return;
        AXUIElementSetMessagingTimeout(app, 0.18f);
        CFTypeRef state = NULL;
        Boolean writable = false;
        CFStringRef attribute = CFSTR("AXEnhancedUserInterface");
        BOOL off = AXUIElementCopyAttributeValue(app, attribute, &state) == kAXErrorSuccess &&
                   state == kCFBooleanFalse;
        if (state)
            CFRelease(state);
        if (off && AXUIElementIsAttributeSettable(app, attribute, &writable) == kAXErrorSuccess && writable &&
            !target.terminated) {
            // Chromium acknowledges this asynchronously. Even an AppKit
            // kAXErrorNotImplemented can accompany a delivered enable. Pair
            // that request exactly once. Never disable a pre-existing client.
            AXError result = AXUIElementSetAttributeValue(app, attribute, kCFBooleanTrue);
            if (result == kAXErrorSuccess || result == kAXErrorNotImplemented ||
                result == kAXErrorCannotComplete)
                self->acquired = app;
        }
        if (self->acquired != app)
            CFRelease(app);
        // Initial materialization can take several seconds. There is one
        // deferred refresh, and only the active edit may claim it.
        if (self->acquired)
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 3200 * NSEC_PER_MSEC), dispatch_get_main_queue(),
                           ^{
                               if (ticket == self->generation && [target isEqual:self->selected])
                                   refresh();
                           });
    });
}
- (void)finish {
    ++generation;
    selected = nil;
    dispatch_sync(worker, ^{
        [self releaseRequest];
    });
}
@end

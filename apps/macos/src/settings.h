// AppKit settings are created lazily and owned by the application delegate.
// The preview is a separate transparent render of the same rig and sphere.
// The window has a normal key loop. Passive desktop panels never receive focus.
#import <AppKit/AppKit.h>

#import "airmail.h"

#import "scene.h"

typedef NS_ENUM(NSInteger, OwlPreference) {
    OwlHeight = 1,
    OwlDiameter,
    OwlMovement,
    OwlBall,
    OwlReplaceArrow,
    OwlEffects,
    OwlTyping,
    OwlCodex,
    OwlAccess,
    OwlDefaults,
    OwlReactions,
    OwlStories,
    OwlFullScreen,
    OwlPresentation,
    OwlException,
    OwlClearApps
};

@interface OwlForm : NSView
@end
@implementation OwlForm
- (void)drawRect:(NSRect)dirty {
    NSString *match = [self.effectiveAppearance
        bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]];
    [inkColor([match isEqualToString:NSAppearanceNameDarkAqua] ? 0x242931 : 0xfbfaf7) setFill];
    NSRectFill(self.bounds);
}
- (BOOL)isFlipped {
    return YES;
}
@end

@interface OwlWindow : NSWindow
@end
@implementation OwlWindow
- (void)cancelOperation:(id)sender {
    [self performClose:sender];
}
- (BOOL)performKeyEquivalent:(NSEvent *)event {
    if ((event.modifierFlags & NSEventModifierFlagDeviceIndependentFlagsMask) == NSEventModifierFlagCommand &&
        [event.charactersIgnoringModifiers isEqualToString:@"w"]) {
        [self performClose:nil];
        return YES;
    }
    return [super performKeyEquivalent:event];
}
@end

@interface OwlSettings : NSObject <NSWindowDelegate, NSTextFieldDelegate>
@property(nonatomic, readonly) NSWindow *window;
@property(nonatomic, readonly) OwlScene *scene;
@property(nonatomic, readonly) NSSlider *heightSlider, *ballSlider;
@property(nonatomic, readonly) NSSegmentedControl *movement;
@property(nonatomic, readonly) NSSwitch *dot, *arrow, *effects, *typing, *codex;
@property(nonatomic, readonly) NSSwitch *reactions, *stories, *fullScreen, *presentation, *exception;
@property(nonatomic, copy) void (^changed)(OwlPreference);
@property(nonatomic, copy) void (^closed)(void);
- (void)displayHeight:(double)points
                 ball:(double)ball
               orders:(BOOL)orders
                  dot:(BOOL)dot
              effects:(BOOL)effects
               typing:(BOOL)typing
              trusted:(BOOL)trusted;
- (void)refreshAccess:(BOOL)trusted;
- (void)displayApp:(NSString *)name muted:(BOOL)muted count:(NSUInteger)count;
- (void)refreshArrow:(BOOL)enabled available:(BOOL)available;
- (void)show;
- (void)verify;
@end

@implementation OwlSettings {
    OwlScene *scene;
    NSView *body;
    NSView *behavior;
    NSTextField *appName, *appCount;
    NSButton *clearApps, *more, *back;
    NSTextField *values[2], *details, *arrowNotice;
    NSStepper *steps[2];
    NSButton *authorize;
    BOOL trustedAccess, arrowAvailable;
}
- (OwlScene *)scene {
    return scene;
}
- (NSTextField *)label:(NSString *)text frame:(NSRect)frame font:(CGFloat)points weight:(NSFontWeight)weight {
    NSTextField *label = [NSTextField labelWithString:text];
    label.frame = frame;
    label.font = [NSFont systemFontOfSize:points weight:weight];
    label.textColor = NSColor.labelColor;
    [body addSubview:label];
    return label;
}
- (NSSwitch *)toggle:(NSString *)title top:(CGFloat)y preference:(OwlPreference)pref {
    [self label:title frame:NSMakeRect(0, y + 3, 285, 23) font:14 weight:NSFontWeightRegular];
    NSSwitch *control = [[NSSwitch alloc] initWithFrame:NSMakeRect(319, y, 42, 26)];
    control.tag = pref;
    control.target = self;
    control.action = @selector(edited:);
    [control setAccessibilityLabel:title];
    [body addSubview:control];
    return control;
}
- (NSSlider *)slider:(NSString *)title index:(int)i top:(CGFloat)y low:(int)low high:(int)high {
    NSInteger tag = i == 0 ? OwlHeight : OwlDiameter;
    [self label:title frame:NSMakeRect(0, y + 2, 170, 24) font:14 weight:NSFontWeightMedium];
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(256, y - 2, 56, 26)];
    field.tag = tag;
    field.alignment = NSTextAlignmentCenter;
    field.bezelStyle = NSTextFieldRoundedBezel;
    field.font = [NSFont monospacedDigitSystemFontOfSize:14 weight:NSFontWeightMedium];
    field.delegate = self;
    field.target = self;
    field.action = @selector(edited:);
    field.maximumNumberOfLines = 1;
    [field setAccessibilityLabel:title];
    values[i] = field;
    [body addSubview:field];
    NSTextField *unit = [self label:@"pt"
                              frame:NSMakeRect(317, y + 3, 22, 22)
                               font:12
                             weight:NSFontWeightRegular];
    unit.textColor = NSColor.secondaryLabelColor;
    NSStepper *step = [[NSStepper alloc] initWithFrame:NSMakeRect(340, y - 2, 20, 28)];
    step.minValue = low;
    step.maxValue = high;
    step.valueWraps = NO;
    step.tag = tag;
    step.target = self;
    step.action = @selector(edited:);
    [step setAccessibilityLabel:title];
    steps[i] = step;
    [body addSubview:step];
    NSSlider *slider = [[NSSlider alloc] initWithFrame:NSZeroRect];
    slider.minValue = low;
    slider.maxValue = high;
    slider.doubleValue = low;
    slider.target = self;
    slider.action = @selector(edited:);
    slider.frame = NSMakeRect(-1, y + 30, 362, 22);
    slider.continuous = YES;
    slider.tag = tag;
    slider.trackFillColor = inkColor(0xd75748);
    [slider setAccessibilityLabel:title];
    [body addSubview:slider];
    return slider;
}
- (void)line:(CGFloat)y {
    NSBox *line = [[NSBox alloc] initWithFrame:NSMakeRect(0, y, 360, 1)];
    line.boxType = NSBoxSeparator;
    [body addSubview:line];
}
- (instancetype)init {
    if (!(self = [super init]))
        return nil;
    _window = [[OwlWindow alloc]
        initWithContentRect:NSMakeRect(0, 0, 690, 580)
                  styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                            NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskFullSizeContentView
                    backing:NSBackingStoreBuffered
                      defer:NO];
    _window.delegate = self;
    _window.acceptsMouseMovedEvents = YES;
    _window.releasedWhenClosed = NO;
    _window.title = @"Settings";
    _window.titlebarAppearsTransparent = YES;
    _window.titleVisibility = NSWindowTitleHidden;
    _window.movableByWindowBackground = YES;
    _window.backgroundColor = NSColor.windowBackgroundColor;
    _window.collectionBehavior = NSWindowCollectionBehaviorMoveToActiveSpace;
    if (@available(macOS 11.0, *))
        _window.titlebarSeparatorStyle = NSTitlebarSeparatorStyleNone;
    NSView *root = [[OwlForm alloc] initWithFrame:NSMakeRect(0, 0, 690, 580)];
    _window.contentView = root;
    scene = [[OwlScene alloc] initWithFrame:NSMakeRect(0, 0, 264, 580)];
    [root addSubview:scene];
    body = [[OwlForm alloc] initWithFrame:NSMakeRect(297, 0, 364, 580)];
    [root addSubview:body];
    [self label:@"Settings" frame:NSMakeRect(0, 23, 215, 32) font:23 weight:NSFontWeightBold];
    NSButton *restore = [NSButton buttonWithTitle:@"Restore defaults"
                                           target:self
                                           action:@selector(edited:)];
    restore.tag = OwlDefaults;
    restore.bordered = NO;
    restore.font = [NSFont systemFontOfSize:13 weight:NSFontWeightMedium];
    restore.contentTintColor = NSColor.secondaryLabelColor;
    restore.alignment = NSTextAlignmentRight;
    restore.frame = NSMakeRect(213, 26, 146, 25);
    [body addSubview:restore];
    _heightSlider = [self slider:@"Character height" index:0 top:67 low:32 high:320];
    _ballSlider = [self slider:@"Ball diameter" index:1 top:130 low:8 high:64];
    [self line:193];
    [self label:@"Movement" frame:NSMakeRect(0, 213, 139, 23) font:14 weight:NSFontWeightRegular];
    _movement = [NSSegmentedControl segmentedControlWithLabels:@[ @"Follow", @"Click to move" ]
                                                  trackingMode:NSSegmentSwitchTrackingSelectOne
                                                        target:self
                                                        action:@selector(edited:)];
    _movement.tag = OwlMovement;
    _movement.frame = NSMakeRect(141, 208, 220, 31);
    _movement.segmentDistribution = NSSegmentDistributionFillProportionally;
    [_movement setAccessibilityLabel:@"Movement"];
    [body addSubview:_movement];
    _dot = [self toggle:@"Show red ball" top:247 preference:OwlBall];
    _arrow = [self toggle:@"Use the ball instead of the arrow" top:284 preference:OwlReplaceArrow];
    _arrow.toolTip = @"Only hides the standard arrow while the ball is visible. Turn off to restore the arrow.";
    arrowNotice = [self label:@""
                        frame:NSMakeRect(0, 306, 352, 22)
                         font:12
                       weight:NSFontWeightRegular];
    arrowNotice.textColor = NSColor.secondaryLabelColor;
    _effects = [self toggle:@"Action effects" top:340 preference:OwlEffects];
    _typing = [self toggle:@"Make room for typing" top:377 preference:OwlTyping];
    _codex = [self toggle:@"Codex chat support" top:414 preference:OwlCodex];
    _codex.toolTip = @"Requests the caret position in Codex only while typing assistance is on.";
    [self label:@"Follow the text cursor" frame:NSMakeRect(0, 458, 217, 22) font:13 weight:NSFontWeightMedium];
    details = [self label:@""
                    frame:NSMakeRect(0, 480, 272, 22)
                     font:12
                   weight:NSFontWeightRegular];
    details.textColor = NSColor.secondaryLabelColor;
    authorize = [NSButton buttonWithTitle:@"Enable…" target:self action:@selector(edited:)];
    authorize.frame = NSMakeRect(278, 459, 84, 31);
    authorize.tag = OwlAccess;
    [body addSubview:authorize];
    [self line:513];
    more = [NSButton buttonWithTitle:@"Behavior…" target:self action:@selector(page:)];
    more.frame = NSMakeRect(-5, 527, 108, 34);
    [body addSubview:more];
    NSTextField *hint = [self label:@"Saved automatically"
                              frame:NSMakeRect(109, 535, 160, 20)
                               font:12
                             weight:NSFontWeightRegular];
    hint.textColor = NSColor.secondaryLabelColor;
    NSButton *finish = [NSButton buttonWithTitle:@"Done" target:_window action:@selector(performClose:)];
    finish.frame = NSMakeRect(277, 527, 86, 34);
    finish.keyEquivalent = @"\r";
    [body addSubview:finish];
    [self buildBehavior];
    [_window center];
    [_window recalculateKeyViewLoop];
    _window.initialFirstResponder = _heightSlider;
    return self;
}

- (void)caption:(NSString *)text top:(CGFloat)y {
    NSTextField *line = [self label:text frame:NSMakeRect(0, y, 364, 21) font:12 weight:NSFontWeightRegular];
    line.textColor = NSColor.secondaryLabelColor;
}
- (void)buildBehavior {
    NSView *main = body;
    behavior = body = [[OwlForm alloc] initWithFrame:main.frame];
    behavior.hidden = YES;
    [_window.contentView addSubview:behavior];
    [self label:@"Behavior" frame:NSMakeRect(0, 23, 215, 32) font:23 weight:NSFontWeightBold];
    _reactions = [self toggle:@"Playful reactions" top:68 preference:OwlReactions];
    _reactions.state = NSControlStateValueOn;
    [self caption:@"Try three kicks, a long drag or a sudden wake-up." top:96];
    _stories = [self toggle:@"Idle stories" top:130 preference:OwlStories];
    _stories.state = NSControlStateValueOn;
    [self caption:@"She waves, plays with the ball and catches her mail." top:158];
    [self line:194];
    [self label:@"Automatic pause" frame:NSMakeRect(0, 207, 310, 24) font:15 weight:NSFontWeightSemibold];
    _fullScreen = [self toggle:@"Full-screen apps" top:242 preference:OwlFullScreen];
    _presentation = [self toggle:@"Mirrored displays" top:281 preference:OwlPresentation];
    [self caption:@"For other screen shares, choose Pause in the menu." top:310];
    [self line:347];
    _exception = [self toggle:@"Pause in the last app" top:368 preference:OwlException];
    appName = [self label:@"" frame:NSMakeRect(0, 397, 356, 23) font:13 weight:NSFontWeightMedium];
    appName.lineBreakMode = NSLineBreakByTruncatingMiddle;
    appCount = [self label:@"" frame:NSMakeRect(0, 439, 214, 24) font:12 weight:NSFontWeightRegular];
    appCount.textColor = NSColor.secondaryLabelColor;
    clearApps = [NSButton buttonWithTitle:@"Clear list" target:self action:@selector(edited:)];
    clearApps.tag = OwlClearApps;
    clearApps.frame = NSMakeRect(251, 435, 111, 32);
    [body addSubview:clearApps];
    [self caption:@"Only selected app identifiers are saved on this Mac." top:476];
    [self line:513];
    back = [NSButton buttonWithTitle:@"Back" target:self action:@selector(page:)];
    back.frame = NSMakeRect(-5, 527, 108, 34);
    [body addSubview:back];
    NSTextField *hint = [self label:@"Saved automatically"
                              frame:NSMakeRect(109, 535, 160, 20)
                               font:12
                             weight:NSFontWeightRegular];
    hint.textColor = NSColor.secondaryLabelColor;
    NSButton *done = [NSButton buttonWithTitle:@"Done" target:_window action:@selector(performClose:)];
    done.frame = NSMakeRect(277, 527, 86, 34);
    [body addSubview:done];
    body = main;
    [self displayApp:nil muted:NO count:0];
}
- (void)displayApp:(NSString *)name muted:(BOOL)muted count:(NSUInteger)count {
    appName.stringValue = name.length ? name : @"Switch to an app, then open Settings again.";
    appName.toolTip = name;
    _exception.enabled = name.length > 0;
    _exception.state = muted;
    appCount.stringValue =
        count == 1 ? @"1 paused app" : [NSString stringWithFormat:@"%lu paused apps", (unsigned long)count];
    clearApps.enabled = count > 0;
}
- (void)page:(NSButton *)button {
    [_window makeFirstResponder:nil];
    body.hidden = button == more;
    behavior.hidden = !body.hidden;
    [_window recalculateKeyViewLoop];
    [_window makeFirstResponder:body.hidden ? (NSView *)_reactions : _heightSlider];
}

- (void)syncSize:(int)i value:(double)value {
    NSSlider *slider = i == 0 ? _heightSlider : _ballSlider;
    NSInteger number = (NSInteger)round(fmax(slider.minValue, fmin(value, slider.maxValue)));
    slider.integerValue = steps[i].integerValue = values[i].integerValue = number;
    scene.height = _heightSlider.integerValue;
    scene.diameter = _ballSlider.integerValue;
    [scene refresh];
}
- (void)displayHeight:(double)points
                 ball:(double)ball
               orders:(BOOL)orders
                  dot:(BOOL)dot
              effects:(BOOL)effects
               typing:(BOOL)typing
              trusted:(BOOL)trusted {
    [self syncSize:0 value:points];
    [self syncSize:1 value:ball];
    _movement.selectedSegment = orders ? 1 : 0;
    _dot.state = dot;
    _effects.state = effects;
    _typing.state = typing;
    scene.showBall = dot;
    scene.effects = effects;
    scene.orders = orders;
    [scene refresh];
    [self refreshAccess:trusted];
}
- (void)refreshArrow:(BOOL)enabled available:(BOOL)available {
    arrowAvailable = available;
    BOOL ball = _dot.state == NSControlStateValueOn;
    _arrow.enabled = available && ball;
    _arrow.state = enabled && available;
    arrowNotice.stringValue = !available ? @"Unavailable. The standard arrow stays visible."
                              : !ball    ? @"Turn on Show red ball to use this option."
                                         : @"Experimental · Keeps text, link and resize cursors";
}
- (void)refreshAccess:(BOOL)trusted {
    trustedAccess = trusted;
    BOOL on = _typing.state == NSControlStateValueOn;
    _codex.enabled = on && trusted;
    authorize.enabled = on && !trusted;
    authorize.title = !on ? @"Off" : trusted ? @"Enabled" : @"Enable…";
    details.stringValue = !on       ? @"Turn on Make room for typing first."
                          : trusted ? @"Tracks the caret in supported apps."
                                    : @"Uses the last place you clicked to type.";
}
- (void)edited:(NSControl *)control {
    OwlPreference key = (OwlPreference)control.tag;
    if (key == OwlHeight || key == OwlDiameter) {
        int i = key == OwlHeight ? 0 : 1;
        double next = control.doubleValue;
        if (control == values[i]) {
            NSScanner *number = [NSScanner scannerWithString:control.stringValue];
            if (![number scanDouble:&next] || !number.isAtEnd || !isfinite(next))
                next = steps[i].doubleValue;
        }
        [self syncSize:i value:next];
        // Keep AppKit's built-in nonblocking slider tracking. Only update
        // the size preview during a drag. A key, stepper or release commits.
        if ([control isKindOfClass:NSSlider.class]) {
            NSEvent *event = NSApp.currentEvent;
            if (event.window == _window && (event.type == NSEventTypeLeftMouseDown ||
                                           event.type == NSEventTypeLeftMouseDragged))
                return;
        }
    } else if (key == OwlTyping) {
        [self refreshAccess:trustedAccess];
    } else if (key == OwlBall) {
        scene.showBall = _dot.state == NSControlStateValueOn;
        [self refreshArrow:_arrow.state == NSControlStateValueOn available:arrowAvailable];
        [scene refresh];
    }
    scene.effects = _effects.state == NSControlStateValueOn;
    scene.orders = _movement.selectedSegment == 1;
    scene.reactions = _reactions.state == NSControlStateValueOn;
    scene.stories = _stories.state == NSControlStateValueOn;
    [scene refresh];
    if (_changed)
        _changed(key);
}
- (void)controlTextDidEndEditing:(NSNotification *)note {
    [self edited:note.object];
}
- (void)show {
    if (!behavior.hidden)
        [self page:back];
    if (@available(macOS 14.0, *))
        [NSApp activate];
    else
        [NSApp activateIgnoringOtherApps:YES];
    [_window makeKeyAndOrderFront:nil];
}
- (void)windowDidResignKey:(NSNotification *)note {
    [scene stop];
}
- (void)windowWillClose:(NSNotification *)note {
    [scene stop];
    if (_closed)
        _closed();
}
- (void)verify {
    [self page:more];
    checkWindow(!behavior.hidden && body.hidden, @"Behavior did not open");
    for (NSView *control in behavior.subviews) {
        if ([control isKindOfClass:NSTextField.class] && control != appName) {
            NSTextField *label = (NSTextField *)control;
            checkWindow(label.intrinsicContentSize.width <= NSWidth(label.frame) + 1,
                        [@"Clipped behavior label: " stringByAppendingString:label.stringValue]);
        }
    }
    NSView *form = _window.contentView;
    NSBitmapImageRep *proof = [form bitmapImageRepForCachingDisplayInRect:form.bounds];
    [form cacheDisplayInRect:form.bounds toBitmapImageRep:proof];
    checkWindow([[proof representationUsingType:NSBitmapImageFileTypePNG
                                     properties:@{}] writeToFile:@"work/behavior.png" atomically:YES],
                @"Behavior preview failed");
    [self page:back];
    checkWindow(!_window.isVisible && !_window.isKeyWindow, @"Settings stole focus on startup");
    checkWindow([_window.title isEqualToString:@"Settings"] &&
                    [_heightSlider.accessibilityLabel isEqualToString:@"Character height"] &&
                    [_ballSlider.accessibilityLabel isEqualToString:@"Ball diameter"] &&
                    [[_movement labelForSegment:1] isEqualToString:@"Click to move"] &&
                    [_arrow.accessibilityLabel isEqualToString:@"Use the ball instead of the arrow"],
                @"Unexpected settings language");
    for (NSView *control in body.subviews) {
        if ([control isKindOfClass:NSTextField.class] && ![(NSTextField *)control isEditable]) {
            NSTextField *label = (NSTextField *)control;
            checkWindow(label.intrinsicContentSize.width <= NSWidth(label.frame) + 1,
                        [@"Clipped label: " stringByAppendingString:label.stringValue]);
        }
    }
    checkWindow(scene.showBall && _dot.state == NSControlStateValueOn, @"Missing test ball in preview");
    NSView *page = _window.contentView;
    for (NSString *style in @[ NSAppearanceNameDarkAqua, NSAppearanceNameAqua ]) {
        _window.appearance = [NSAppearance appearanceNamed:style];
        [_window layoutIfNeeded];
        [page displayIfNeeded];
        NSBitmapImageRep *bitmap = [page bitmapImageRepForCachingDisplayInRect:page.bounds];
        [page cacheDisplayInRect:page.bounds toBitmapImageRep:bitmap];
        NSString *file =
            [style isEqualToString:NSAppearanceNameAqua] ? @"work/settings.png" : @"work/settings-dark.png";
        checkWindow([[bitmap representationUsingType:NSBitmapImageFileTypePNG
                                          properties:@{}] writeToFile:file atomically:YES],
                    @"Missing settings preview");
    }
    _window.appearance = nil;
    double prior = _ballSlider.doubleValue;
    values[0].stringValue = @"500";
    [self edited:values[0]];
    checkWindow(_heightSlider.integerValue == 320 && _ballSlider.doubleValue == prior,
                @"Height changed ball");
    values[1].stringValue = @"0";
    [self edited:values[1]];
    checkWindow(_heightSlider.integerValue == 320 && _ballSlider.integerValue == 8, @"Ball changed height");
    values[1].stringValue = @"123x";
    [self edited:values[1]];
    checkWindow(_ballSlider.integerValue == 8, @"Invalid diameter was accepted");
    steps[0].integerValue = 32;
    [self edited:steps[0]];
    _ballSlider.integerValue = 64;
    [self edited:_ballSlider];
    checkWindow(scene.height == 32 && scene.diameter == 64, @"Size preview did not update");
}
@end

// All policy changes run on the AppKit thread. Only explicitly chosen
// identifiers persist. No screen pixels, window titles or usage log.
extern void set_behavior(int, int);
@interface OwlBehavior : NSObject
@property(nonatomic) BOOL reactions, stories, fullScreen, presentation;
@property(nonatomic, copy) NSString *lastID, *lastName;
@property(nonatomic, strong) NSMutableSet<NSString *> *blocked;
- (instancetype)initWithStore:(NSUserDefaults *)store;
- (void)front:(NSRunningApplication *)app;
- (BOOL)shouldPause:(NSString *)identifier full:(BOOL)full mirrored:(BOOL)mirror;
- (void)display:(OwlSettings *)panel;
- (void)change:(OwlPreference)pref from:(OwlSettings *)panel;
@end
@implementation OwlBehavior {
    NSUserDefaults *preferences;
}
- (instancetype)initWithStore:(NSUserDefaults *)store {
    if ((self = [super init])) {
        preferences = store;
        _reactions = ![store boolForKey:@"OwlSkipReactions"];
        _stories = ![store boolForKey:@"OwlSkipStories"];
        _fullScreen = [store boolForKey:@"OwlPauseFullScreen"];
        _presentation = [store boolForKey:@"OwlPauseMirrored"];
        _blocked = [NSMutableSet setWithArray:[store stringArrayForKey:@"OwlQuietApps"] ?: @[]];
    }
    return self;
}
- (void)front:(NSRunningApplication *)app {
    if (app.processIdentifier == getpid() || !app.bundleIdentifier.length)
        return;
    self.lastID = app.bundleIdentifier;
    self.lastName = app.localizedName ?: app.bundleIdentifier;
}
- (BOOL)shouldPause:(NSString *)identifier full:(BOOL)full mirrored:(BOOL)mirror {
    return (_fullScreen && full) || (_presentation && mirror) ||
           (identifier.length && [_blocked containsObject:identifier]);
}
- (void)display:(OwlSettings *)panel {
    panel.reactions.state = panel.scene.reactions = _reactions;
    panel.stories.state = panel.scene.stories = _stories;
    panel.fullScreen.state = _fullScreen;
    panel.presentation.state = _presentation;
    [panel displayApp:_lastName muted:_lastID && [_blocked containsObject:_lastID] count:_blocked.count];
    [panel.scene refresh];
}
- (void)change:(OwlPreference)pref from:(OwlSettings *)panel {
    if (pref == OwlDefaults) {
        _reactions = _stories = YES;
        _fullScreen = _presentation = NO;
    } else if (pref == OwlClearApps) {
        [_blocked removeAllObjects];
    } else if (pref == OwlException && _lastID) {
        if (panel.exception.state)
            [_blocked addObject:_lastID];
        else
            [_blocked removeObject:_lastID];
    } else {
        _reactions = panel.reactions.state;
        _stories = panel.stories.state;
        _fullScreen = panel.fullScreen.state;
        _presentation = panel.presentation.state;
    }
    [preferences setBool:!_reactions forKey:@"OwlSkipReactions"];
    [preferences setBool:!_stories forKey:@"OwlSkipStories"];
    [preferences setBool:_fullScreen forKey:@"OwlPauseFullScreen"];
    [preferences setBool:_presentation forKey:@"OwlPauseMirrored"];
    if (pref == OwlClearApps || pref == OwlException)
        [preferences setObject:[_blocked.allObjects sortedArrayUsingSelector:@selector(compare:)]
                        forKey:@"OwlQuietApps"];
    set_behavior(_reactions, _stories);
    [self display:panel];
}
@end

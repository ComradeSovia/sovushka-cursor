// Visible, per-user desktop services. Nothing registers at install time.
#import <ServiceManagement/ServiceManagement.h>
#import <CoreServices/CoreServices.h>
#include "../../update.h"

extern const char *sovia_release_url(void);
extern int sovia_check_location(const char *location, char version[33]);
extern void sovia_owl_mask(size_t side, unsigned char *alpha);

static NSImage *owlStatusImage(void) {
    NSImage *image = [[NSImage alloc] initWithSize:NSMakeSize(18, 18)];
    for (NSInteger side = 18; side <= 54; side += 18) {
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
            pixelsWide:side pixelsHigh:side bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
            isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:side * 4 bitsPerPixel:32];
        unsigned char alpha[54 * 54];
        sovia_owl_mask(side, alpha);
        unsigned char *rgba = rep.bitmapData;
        for (NSInteger i = 0; i < side * side; ++i) {
            rgba[4 * i] = rgba[4 * i + 1] = rgba[4 * i + 2] = 0;
            rgba[4 * i + 3] = alpha[i];
        }
        rep.size = image.size;
        [image addRepresentation:rep];
    }
    image.template = YES;
    image.accessibilityDescription = @"Sovushka Cursor";
    return image;
}

// Monterey predates SMAppService. Use the user's visible Login Items list
// there, matching only this copy of the app, with no background helper.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
static BOOL montereyLogin(BOOL toggle) {
    LSSharedFileListRef list = LSSharedFileListCreate(NULL, kLSSharedFileListSessionLoginItems, NULL);
    if (!list)
        return NO;
    NSArray *items = CFBridgingRelease(LSSharedFileListCopySnapshot(list, NULL));
    NSURL *bundle = NSBundle.mainBundle.bundleURL.URLByResolvingSymlinksInPath;
    BOOL found = NO, changed = NO;
    for (id object in items) {
        LSSharedFileListItemRef item = (__bridge LSSharedFileListItemRef)object;
        NSURL *url = CFBridgingRelease(LSSharedFileListItemCopyResolvedURL(
            item, kLSSharedFileListNoUserInteraction | kLSSharedFileListDoNotMountVolumes, NULL));
        if (![url.URLByResolvingSymlinksInPath.path isEqualToString:bundle.path])
            continue;
        found = YES;
        if (toggle)
            changed = LSSharedFileListItemRemove(list, item) == noErr;
        break;
    }
    if (toggle && !found && items) {
        LSSharedFileListItemRef added = LSSharedFileListInsertItemURL(
            list, kLSSharedFileListItemLast, NULL, NULL, (__bridge CFURLRef)bundle, NULL, NULL);
        if (added) {
            CFRelease(added);
            changed = YES;
        }
    }
    CFRelease(list);
    return toggle ? changed : found;
}
#pragma clang diagnostic pop

// Reminder checks only inspect the release header. A separate verified
// download starts after the user explicitly selects Update Now.
@interface OwlMenu : NSObject <NSURLSessionTaskDelegate>
- (instancetype)initWithMenu:(NSMenu *)menu status:(NSStatusItem *)status;
- (void)refresh;
- (void)start;
- (void)stop;
@end

@implementation OwlMenu {
    NSMenuItem *login, *check, *reminders;
    NSStatusItem *bar;
    NSURLSession *session;
    NSURLSessionDataTask *request;
    NSTimer *timer;
    NSString *available;
    BOOL showResult;
    SoviaUpdate *download;
    NSTimer *downloadTimer;
    NSPanel *progressPanel;
    NSProgressIndicator *progress;
    NSTextField *progressLabel;
    NSButton *cancelButton;
}
- (instancetype)initWithMenu:(NSMenu *)menu status:(NSStatusItem *)status {
    if (!(self = [super init]))
        return nil;
    bar = status;
    [menu addItem:NSMenuItem.separatorItem];
    login = [menu addItemWithTitle:@"Open at Login" action:@selector(toggleLogin:) keyEquivalent:@""];
    login.target = self;
    [menu addItem:NSMenuItem.separatorItem];
    check = [menu addItemWithTitle:@"Check for Updates…" action:@selector(checkNow:) keyEquivalent:@""];
    check.target = self;
    reminders = [menu addItemWithTitle:@"Notify Me About Updates"
                                 action:@selector(toggleUpdates:) keyEquivalent:@""];
    reminders.toolTip = @"Check the public release page once a day. Downloads always require your choice.";
    reminders.target = self;
    return self;
}
- (void)refresh {
    if (@available(macOS 13.0, *)) {
        SMAppServiceStatus state = SMAppService.mainAppService.status;
        login.state = state == SMAppServiceStatusEnabled ? NSControlStateValueOn : NSControlStateValueOff;
        login.title = state == SMAppServiceStatusRequiresApproval ? @"Review Login Item…" : @"Open at Login";
    } else {
        login.state = montereyLogin(NO) ? NSControlStateValueOn : NSControlStateValueOff;
    }
    reminders.state = [NSUserDefaults.standardUserDefaults boolForKey:@"OwlUpdateReminders"]
                          ? NSControlStateValueOn : NSControlStateValueOff;
}
- (void)toggleLogin:(id)sender {
    NSError *error = nil;
    BOOL changed;
    if (@available(macOS 13.0, *)) {
        SMAppService *service = SMAppService.mainAppService;
        if (service.status == SMAppServiceStatusRequiresApproval) {
            [SMAppService openSystemSettingsLoginItems];
            return;
        }
        changed = service.status == SMAppServiceStatusEnabled ? [service unregisterAndReturnError:&error]
                                                            : [service registerAndReturnError:&error];
        if (service.status == SMAppServiceStatusRequiresApproval) {
            [SMAppService openSystemSettingsLoginItems];
            return;
        }
    } else {
        changed = montereyLogin(YES);
    }
    [self refresh];
    if (!changed) {
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"Couldn’t change Open at Login";
        alert.informativeText = error.localizedDescription ?:
            @"Install Sovushka in Applications, then review Login Items in System Preferences.";
        [alert runModal];
    }
}
- (void)URLSession:(NSURLSession *)s task:(NSURLSessionTask *)task
    willPerformHTTPRedirection:(NSHTTPURLResponse *)response newRequest:(NSURLRequest *)next
    completionHandler:(void (^)(NSURLRequest *))complete {
    complete(nil);
}
- (void)mark:(NSString *)version {
    if (download)
        return;
    available = version;
    check.title = version ? [NSString stringWithFormat:@"Version %@ Available…", version]
                          : request ? @"Checking for Updates…" : @"Check for Updates…";
    bar.button.imagePosition = version ? NSImageLeft : NSImageOnly;
    bar.button.title = version ? @"•" : @"";
    bar.button.toolTip = version ? [NSString stringWithFormat:@"Sovushka %@ is available", version]
                                  : @"Sovushka Cursor";
}
- (void)closeUpdate:(BOOL)keep {
    [downloadTimer invalidate];
    downloadTimer = nil;
    [progressPanel orderOut:nil];
    progressPanel = nil;
    progressLabel = nil;
    progress = nil;
    cancelButton = nil;
    sovia_update_finish(download, keep);
    download = NULL;
    [self mark:nil];
}
- (void)cancelUpdate:(id)sender {
    if (cancelButton.enabled)
        [self closeUpdate:NO];
}
- (void)updateFailure:(NSString *)reason {
    [self closeUpdate:NO];
    NSAlert *alert = [NSAlert new];
    alert.messageText = @"Sovushka wasn’t updated";
    alert.informativeText = [reason stringByAppendingString:@" Your current version is still running."];
    [alert addButtonWithTitle:@"Close"];
    [alert addButtonWithTitle:@"Open Release Page"];
    if ([alert runModal] == NSAlertSecondButtonReturn)
        [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@(sovia_release_url())]];
}
- (void)pollDownload {
    int value = sovia_update_poll(download);
    if (value < 0) {
        [self updateFailure:@(sovia_update_error(download))];
        return;
    }
    if (value < 100) {
        progress.indeterminate = value == 0;
        if (value) {
            progress.doubleValue = value;
            progressLabel.stringValue = value == 99 ? @"Verifying installer…"
                : [NSString stringWithFormat:@"Downloading update… %d%%", value];
        }
        return;
    }
    [downloadTimer invalidate];
    downloadTimer = nil;
    cancelButton.enabled = NO;
    progressLabel.stringValue = @"Opening macOS Installer…";
    progress.doubleValue = 100;
    const char *path = sovia_update_path(download);
    if (!path) {
        [self updateFailure:@"The verified installer is missing."];
        return;
    }
    NSURL *package = [NSURL fileURLWithPath:@(path)];
    NSDictionary *properties = @{
        (__bridge NSString *)kLSQuarantineTypeKey: (__bridge NSString *)kLSQuarantineTypeWebDownload,
        (__bridge NSString *)kLSQuarantineAgentNameKey: @"Sovushka Cursor",
        (__bridge NSString *)kLSQuarantineOriginURLKey: [NSURL URLWithString:@(sovia_release_url())]
    };
    NSError *error = nil;
    if (![package setResourceValue:properties forKey:NSURLQuarantinePropertiesKey error:&error]) {
        [self updateFailure:@"Couldn’t apply macOS download protections."];
        return;
    }
    NSURL *installer = [NSURL fileURLWithPath:@"/System/Library/CoreServices/Installer.app"];
    NSWorkspaceOpenConfiguration *config = NSWorkspaceOpenConfiguration.configuration;
    [NSWorkspace.sharedWorkspace openURLs:@[package] withApplicationAtURL:installer configuration:config
        completionHandler:^(NSRunningApplication *app, NSError *failure) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (!self->download)
                    return;
                if (failure || !app) {
                    [self updateFailure:@"Couldn’t open macOS Installer."];
                    return;
                }
                [self closeUpdate:YES];
                [NSApp terminate:nil];
            });
        }];
}
- (void)downloadVersion:(NSString *)version {
    if (download)
        return;
    download = sovia_update_start(version.UTF8String, SoviaMac);
    if (!download) {
        [self updateFailure:@"Couldn’t start a verified update."];
        return;
    }
    check.title = @"Update in Progress…";
    progressPanel = [[NSPanel alloc] initWithContentRect:NSMakeRect(0, 0, 366, 135)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    progressPanel.title = [NSString stringWithFormat:@"Sovushka %@", version];
    progressPanel.releasedWhenClosed = NO;
    progressPanel.hidesOnDeactivate = NO;
    progressLabel = [NSTextField labelWithString:@"Verifying release signature…"];
    progressLabel.frame = NSMakeRect(21, 94, 324, 21);
    progress = [[NSProgressIndicator alloc] initWithFrame:NSMakeRect(22, 65, 322, 20)];
    progress.minValue = 0;
    progress.maxValue = 100;
    progress.indeterminate = YES;
    [progress startAnimation:nil];
    cancelButton = [NSButton buttonWithTitle:@"Cancel" target:self action:@selector(cancelUpdate:)];
    cancelButton.frame = NSMakeRect(246, 14, 104, 32);
    cancelButton.keyEquivalent = @"\e";
    for (NSView *view in @[progressLabel, progress, cancelButton])
        [progressPanel.contentView addSubview:view];
    [progressPanel center];
    [progressPanel makeKeyAndOrderFront:nil];
    __weak OwlMenu *weak = self;
    downloadTimer = [NSTimer scheduledTimerWithTimeInterval:0.2 repeats:YES block:^(NSTimer *timer) {
        [weak pollDownload];
    }];
}
- (void)presentResult:(int)result version:(NSString *)version {
    NSAlert *alert = [NSAlert new];
    if (result > 0) {
        alert.messageText = [NSString stringWithFormat:@"Update to Sovushka %@?", version];
        alert.informativeText = @"Sovushka will download the universal Mac installer, verify the signed release and its contents, then quit when macOS Installer opens. Follow the installer to finish and reopen Sovushka from Applications.";
    } else if (result == 0) {
        alert.messageText = @"Sovushka is up to date";
        alert.informativeText = [NSString stringWithFormat:@"Installed version %@",
            [NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleShortVersionString"]];
    } else {
        alert.messageText = @"Couldn’t check for updates";
        alert.informativeText = @"Check your connection or visit the release page.";
    }
    [alert addButtonWithTitle:result > 0 ? @"Later" : @"OK"];
    if (result > 0)
        [alert addButtonWithTitle:@"Update Now"];
    if (result != 0)
        [alert addButtonWithTitle:@"Open Release Page"];
    NSModalResponse choice = [alert runModal];
    if (result > 0 && choice == NSAlertSecondButtonReturn)
        [self downloadVersion:version];
    else if ((result < 0 && choice == NSAlertSecondButtonReturn) || choice == NSAlertThirdButtonReturn)
        [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@(sovia_release_url())]];
}
- (void)fetch:(BOOL)manual {
    if (download)
        return;
    showResult |= manual;
    if (request)
        return;
    if (!session) {
        NSURLSessionConfiguration *options = NSURLSessionConfiguration.ephemeralSessionConfiguration;
        options.HTTPShouldSetCookies = NO;
        options.URLCache = nil;
        options.URLCredentialStorage = nil;
        options.timeoutIntervalForResource = 20;
        session = [NSURLSession sessionWithConfiguration:options delegate:self
                                           delegateQueue:NSOperationQueue.mainQueue];
    }
    NSMutableURLRequest *head = [NSMutableURLRequest requestWithURL:[NSURL URLWithString:@(sovia_release_url())]];
    head.HTTPMethod = @"HEAD";
    [NSUserDefaults.standardUserDefaults setDouble:NSDate.date.timeIntervalSince1970 forKey:@"OwlLastCheck"];
    request = [session dataTaskWithRequest:head completionHandler:^(NSData *data, NSURLResponse *reply,
                                                                     NSError *error) {
        NSHTTPURLResponse *http = [reply isKindOfClass:NSHTTPURLResponse.class] ? (id)reply : nil;
        char tag[33] = {};
        int result = !error && http.statusCode >= 300 && http.statusCode < 400
            ? sovia_check_location([http valueForHTTPHeaderField:@"Location"].UTF8String, tag) : -1;
        BOOL manualResult = self->showResult;
        self->showResult = NO;
        self->request = nil;
        if (!self->session || (!manualResult &&
            ![NSUserDefaults.standardUserDefaults boolForKey:@"OwlUpdateReminders"]))
            return;
        [self mark:result > 0 && !manualResult ? @(tag) : nil];
        if (manualResult)
            [self presentResult:result version:@(tag)];
    }];
    [self mark:nil];
    [request resume];
}
- (void)checkNow:(id)sender {
    if (download) {
        [progressPanel makeKeyAndOrderFront:nil];
    } else if (available) {
        NSString *version = available;
        [self mark:nil];
        [self presentResult:1 version:version];
    } else {
        [self fetch:YES];
    }
}
- (void)periodic {
    NSUserDefaults *store = NSUserDefaults.standardUserDefaults;
    NSTimeInterval elapsed = NSDate.date.timeIntervalSince1970 - [store doubleForKey:@"OwlLastCheck"];
    if ([store boolForKey:@"OwlUpdateReminders"] && (elapsed < 0 || elapsed >= 86400))
        [self fetch:NO];
}
- (void)start {
    [timer invalidate];
    timer = nil;
    if (![NSUserDefaults.standardUserDefaults boolForKey:@"OwlUpdateReminders"])
        return;
    __weak OwlMenu *weak = self;
    timer = [NSTimer scheduledTimerWithTimeInterval:3600 repeats:YES block:^(NSTimer *t) {
        [weak periodic];
    }];
    timer.tolerance = 120;
    [self periodic];
}
- (void)toggleUpdates:(id)sender {
    NSUserDefaults *store = NSUserDefaults.standardUserDefaults;
    BOOL enabled = ![store boolForKey:@"OwlUpdateReminders"];
    [store setBool:enabled forKey:@"OwlUpdateReminders"];
    if (!enabled)
        [self mark:nil];
    [self start];
    [self refresh];
}
- (void)stop {
    [timer invalidate];
    if (download)
        [self closeUpdate:NO];
    [session invalidateAndCancel];
    session = nil;
}
@end

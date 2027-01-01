// Manual integration test. Only run with the live replacement turned off.
// The only process killed is a disposable child terminating itself.
#import <AppKit/AppKit.h>
#import "../apps/macos/src/arrow.h"
#include <poll.h>
#include <signal.h>
#include <unistd.h>

static int runCase(const char *scenario) {
    OwlArrowControl a = {0};
    if (!resolveArrow(&a))
        return 78;
    if (NSApp.active || !a.visible() || !ordinaryArrow(NSCursor.currentSystemCursor)) {
        fprintf(stderr, "Precondition active %d visible %d kind %d exact %d\n", NSApp.active, a.visible(),
                pointerKind(NSCursor.currentSystemCursor), ordinaryArrow(NSCursor.currentSystemCursor));
        return 75;
    }
    updateArrow(&a, YES, NSCursor.currentSystemCursor);
    if (a.verifyAt > 0) {
        usleep(30000);
        updateArrow(&a, YES, NSCursor.currentSystemCursor);
    }
    if (!a.held || a.verifyAt || a.unavailable) {
        fprintf(stderr, "Unconfirmed transition %u\n", (unsigned)a.fault);
        uncoverArrow(&a);
        return (a.misses || a.unavailable) ? 1 : 75;
    }
    if (!a.held || a.visible() || !ordinaryArrow(NSCursor.currentSystemCursor)) {
        uncoverArrow(&a);
        return 2;
    }
    if (!strcmp(scenario, "kill")) {
        // Report the hidden state to the independent observer, then die
        // without executing any of our application's cleanup code.
        write(STDOUT_FILENO, "H", 1);
        struct pollfd fd = {.fd = STDIN_FILENO, .events = POLLIN};
        poll(&fd, 1, 125);
        kill(getpid(), SIGKILL);
        _exit(3);
    }
    if (!strcmp(scenario, "exit")) {
        write(STDOUT_FILENO, "H", 1);
        struct pollfd fd = {.fd = STDIN_FILENO, .events = POLLIN};
        poll(&fd, 1, 125);
        _exit(0);
    }
    if (!strcmp(scenario, "balanced")) {
        for (int i = 0; i < 32; ++i) {
            if (!updateArrow(&a, YES, NSCursor.currentSystemCursor)) {
                fprintf(stderr, "Repeated update %d latch %d visible %d kind %d\n", i, a.unavailable,
                        a.visible(), pointerKind(NSCursor.currentSystemCursor));
                uncoverArrow(&a);
                return 75;
            }
        }
        uncoverArrow(&a);
        uncoverArrow(&a);
    } else {
        BOOL allowed = strcmp(scenario, "pause") != 0;
        NSCursor *special = !strcmp(scenario, "text")     ? NSCursor.IBeamCursor
                            : !strcmp(scenario, "resize") ? NSCursor.resizeLeftRightCursor
                            : !strcmp(scenario, "hand")   ? NSCursor.pointingHandCursor
                            : !strcmp(scenario, "pause")  ? NSCursor.arrowCursor
                                                          : nil;
        if (updateArrow(&a, allowed, special)) {
            uncoverArrow(&a);
            return 4;
        }
    }
    BOOL after = a.visible();
    if (!after)
        usleep(12000);
    if (!after || a.held || a.background || a.unavailable)
        fprintf(stderr,
                "post %s held %d background %d unavailable %d visible immediately %d visible after %d\n",
                scenario, a.held, a.background, a.unavailable, after, a.visible());
    if (a.held || a.background || a.unavailable || !a.visible())
        return 5;
    write(STDOUT_FILENO, "R", 1);
    return 0;
}

static BOOL waitForArrow(OwlArrowControl *a) {
    if (ordinaryArrow(NSCursor.currentSystemCursor) && a->visible())
        return YES;
    __block BOOL done = NO, queued = NO;
    id monitor =
        [NSEvent addGlobalMonitorForEventsMatchingMask:NSEventMaskMouseMoved
                                               handler:^(NSEvent *e) {
                                                   if (queued)
                                                       return;
                                                   queued = YES;
                                                   dispatch_after(
                                                       dispatch_time(DISPATCH_TIME_NOW, 25 * NSEC_PER_MSEC),
                                                       dispatch_get_main_queue(), ^{
                                                           queued = NO;
                                                           if (ordinaryArrow(NSCursor.currentSystemCursor)) {
                                                               done = YES;
                                                               CFRunLoopStop(CFRunLoopGetMain());
                                                           }
                                                       });
                                               }];
    if (!monitor)
        return NO;
    puts("Waiting on a normal visible arrow. No event data collected.");
    fflush(stdout);
    // A frontmost app can also finish changing its cursor without a move.
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.6, false);
    if (!done && !ordinaryArrow(NSCursor.currentSystemCursor))
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 40, false);
    [NSEvent removeMonitor:monitor];
    return ordinaryArrow(NSCursor.currentSystemCursor) && a->visible();
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        preparePointers();
        if (argc == 3 && !strcmp(argv[1], "--child"))
            return runCase(argv[2]);
        if (argc == 2 && !strcmp(argv[1], "--status")) {
            OwlArrowControl status = {0};
            if (!resolveArrow(&status))
                return 78;
            printf("Shape %d, standard arrow %d, visible %d\n", pointerKind(NSCursor.currentSystemCursor),
                   ordinaryArrow(NSCursor.currentSystemCursor), status.visible());
            return 0;
        }
        if (argc != 2 || strcmp(argv[1], "--test-restoration"))
            return 64;
        OwlArrowControl observer = {0};
        if (!resolveArrow(&observer))
            return 78;
        [NSApp finishLaunching];
        if (!waitForArrow(&observer) || pointerKind(NSCursor.currentSystemCursor) != OwlArrow)
            return 75;
        for (NSString *scenario in
             @[ @"balanced", @"text", @"resize", @"hand", @"unknown", @"pause", @"exit", @"kill" ]) {
            if (!waitForArrow(&observer))
                return 75;
            NSTask *child = [NSTask new];
            child.executableURL = NSBundle.mainBundle.executableURL;
            child.arguments = @[ @"--child", scenario ];
            NSPipe *reply = [NSPipe pipe], *ack = [NSPipe pipe];
            child.standardOutput = reply;
            child.standardInput = ack;
            NSError *error = nil;
            if (![child launchAndReturnError:&error])
                return 71;
            char mark = 0;
            int fd = reply.fileHandleForReading.fileDescriptor;
            struct pollfd event = {.fd = fd, .events = POLLIN};
            if (poll(&event, 1, 5000) > 0)
                read(fd, &mark, 1);
            BOOL hidden = NO;
            if (mark == 'H') {
                hidden = !observer.visible();
                [ack.fileHandleForWriting closeFile];
            }
            [child waitUntilExit];
            BOOL killCase = [scenario isEqualToString:@"kill"];
            BOOL unbalanced = killCase || [scenario isEqualToString:@"exit"];
            BOOL expected = killCase ? (child.terminationReason == NSTaskTerminationReasonUncaughtSignal &&
                                        child.terminationStatus == SIGKILL)
                                     : child.terminationStatus == 0;
            BOOL immediate = observer.visible();
            usleep(40000);
            BOOL restored = observer.visible();
            printf("%s: child %d, hidden confirmed %d, visible at return %d, visible after 40 ms %d\n",
                   scenario.UTF8String, child.terminationStatus, unbalanced ? hidden : mark == 'R', immediate,
                   restored);
            fflush(stdout);
            if (!expected || !restored || (unbalanced ? !hidden : mark != 'R'))
                return child.terminationStatus == 75 ? 75 : 1;
        }
        puts("PASS: verified cursor restore on balanced release, special shapes, pause, abrupt exit and "
             "SIGKILL.");
    }
}

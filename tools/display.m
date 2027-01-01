// Report only anonymous display geometry used to interpret measurements.
// No screenshot, screen capture, serial number or hardware identifier is saved.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <sys/sysctl.h>

int main(void) {
    @autoreleasepool {
        NSProcessInfo *info = NSProcessInfo.processInfo;
        char cpu[256] = {};
        size_t length = sizeof(cpu);
        if (sysctlbyname("machdep.cpu.brand_string", cpu, &length, NULL, 0) != 0)
            snprintf(cpu, sizeof(cpu), "Unknown");
        NSMutableArray *displays = [NSMutableArray array];
        for (NSScreen *screen in NSScreen.screens) {
            CGDirectDisplayID idNumber = [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
            CGDisplayModeRef mode = CGDisplayCopyDisplayMode(idNumber);
            if (!mode)
                continue;
            const CGSize mm = CGDisplayScreenSize(idNumber);
            size_t px = CGDisplayModeGetPixelWidth(mode), py = CGDisplayModeGetPixelHeight(mode);
            double dpi = mm.width > 0 ? 25.4 * px / mm.width : 0;
            [displays addObject:@{
                @"primary" : @(idNumber == CGMainDisplayID()),
                @"logical_points" : @[ @(screen.frame.size.width), @(screen.frame.size.height) ],
                @"mode_pixels" : @[ @(px), @(py) ],
                @"reported_millimeters" : @[ @(mm.width), @(mm.height) ],
                @"backing_scale" : @(screen.backingScaleFactor),
                @"max_hz" : @(screen.maximumFramesPerSecond),
                @"mode_dpi_horizontal" : @(round(dpi * 100.) / 100.)
            }];
            CGDisplayModeRelease(mode);
        }
        if (!displays.count)
            return 1;
        NSDictionary *data = @{
            @"cpu" : [NSString stringWithUTF8String:cpu],
            @"logical_cores" : @(info.processorCount),
            @"os" : info.operatingSystemVersionString,
            @"display_modes" : displays
        };
        NSData *bytes =
            [NSJSONSerialization dataWithJSONObject:data
                                            options:NSJSONWritingPrettyPrinted | NSJSONWritingSortedKeys
                                              error:NULL];
        if (!bytes)
            return 2;
        fwrite(bytes.bytes, 1, bytes.length, stdout);
        putchar('\n');
    }
    return 0;
}

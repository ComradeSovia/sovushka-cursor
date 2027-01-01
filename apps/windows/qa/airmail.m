// Regenerate the shared Settings artwork on macOS, with no window, screen
// capture, preferences or app resources. The Windows build uses the PNG.
#import "../../macos/src/airmail.h"

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2)
            return 2;
        const int scale = 3;
        const int w = 264 * scale, h = 580 * scale;
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef context = CGBitmapContextCreate(NULL, w, h, 8, 4 * w, space,
                                                      (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
        CGColorSpaceRelease(space);
        if (!context)
            return 3;
        CGContextTranslateCTM(context, 0, h);
        CGContextScaleCTM(context, scale, -scale);
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithCGContext:context
                                                                                flipped:YES];
        drawOwlScenery(NSMakeRect(0, 0, 264, 580));
        [NSGraphicsContext restoreGraphicsState];
        CGImageRef image = CGBitmapContextCreateImage(context);
        CGContextRelease(context);
        NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:image];
        CGImageRelease(image);
        NSData *bytes = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        return [bytes writeToFile:[NSString stringWithUTF8String:argv[1]] atomically:YES] ? 0 : 4;
    }
}

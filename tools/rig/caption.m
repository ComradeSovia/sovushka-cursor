// Localized, offline typography for the side-by-side motion proof.
// Write a premultiplied RGBA strip on stdout. No window server is needed.
#import <Foundation/Foundation.h>
#import <CoreText/CoreText.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 4)
        return 2;
    @autoreleasepool {
        int width = atoi(argv[2]), height = 68;
        int role = atoi(argv[3]);
        if (width < 160 || width > 640 || role < 0 || role > 3)
            return 3;
        NSMutableData *rgba = [NSMutableData dataWithLength:width * height * 4];
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef c = CGBitmapContextCreate(rgba.mutableBytes, width, height, 8, width * 4, space,
                                               kCGBitmapByteOrder32Big | kCGImageAlphaPremultipliedLast);
        CGColorSpaceRelease(space);
        if (!c)
            return 4;
        BOOL key = role >= 2;
        CGPathRef rect = CGPathCreateWithRoundedRect(CGRectMake(1, 2, width - 2, 64), 32, 32, NULL);
        CGContextAddPath(c, rect);
        if (key)
            CGContextSetRGBFillColor(c, .136, .208, .286, .96);
        else
            CGContextSetRGBFillColor(c, 1, .993, .958, .95);
        CGContextFillPath(c);
        CGPathRelease(rect);
        if (key) {
            CGPathRef mouse = CGPathCreateWithRoundedRect(CGRectMake(25, 16, 25, 36), 12, 12, NULL);
            CGContextSetLineWidth(c, 2.2);
            CGContextSetRGBStrokeColor(c, 1, .975, .915, 1);
            CGContextAddPath(c, mouse);
            CGContextStrokePath(c);
            CGContextSaveGState(c);
            CGContextAddPath(c, mouse);
            CGContextClip(c);
            CGContextSetRGBFillColor(c, 1., .591, .329, 1);
            CGContextFillRect(c, CGRectMake(role == 2 ? 25 : 38.5, 35, 11.5, 17));
            CGContextRestoreGState(c);
            CGPathRelease(mouse);
        } else {
            if (role == 0) {
                CGContextSetLineWidth(c, 4.5);
                CGContextSetLineJoin(c, kCGLineJoinRound);
                CGContextSetLineCap(c, kCGLineCapRound);
                CGContextSetRGBStrokeColor(c, .85, .325, .157, 1);
                for (int j = 0; j < 2; j++) {
                    int x = 24 + 14 * j;
                    CGPoint pts[] = {{x, 24}, {x + 10, 34}, {x, 44}};
                    CGContextStrokeLineSegments(c, (CGPoint[]){pts[0], pts[1], pts[1], pts[2]}, 4);
                }
            } else {
                CGPoint rays[] = {{36, 53}, {41, 39}, {54, 34}, {41, 29},
                                  {36, 15}, {31, 29}, {18, 34}, {31, 39}};
                CGContextAddLines(c, rays, 8);
                CGContextSetRGBFillColor(c, .088, .50, .66, 1);
                CGContextFillPath(c);
            }
        }
        NSString *label = [NSString stringWithUTF8String:argv[1]];
        // Use the built-in GB face so a font download or a per-user
        // text font cannot change the measured advances in the export.
        CTFontRef font = CTFontCreateWithName(CFSTR("AvenirNext-DemiBold"), key ? 26 : 29, NULL);
        CGColorRef ink =
            key ? CGColorCreateGenericRGB(1., .992, .96, 1.) : CGColorCreateGenericRGB(.128, .204, .276, 1.);
        NSDictionary *attrs = @{
            (__bridge id)kCTFontAttributeName : (__bridge id)font,
            (__bridge id)kCTForegroundColorAttributeName : (__bridge id)ink
        };
        NSAttributedString *run = [[NSAttributedString alloc] initWithString:label attributes:attrs];
        CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)run);
        CGRect bounds = CTLineGetBoundsWithOptions(line, kCTLineBoundsUseGlyphPathBounds);
        CGContextSetTextPosition(c, (width + 41) * .5 - CGRectGetMidX(bounds), 34 - CGRectGetMidY(bounds));
        CTLineDraw(line, c);
        CFRelease(line);
        CFRelease(font);
        CGColorRelease(ink);
        CGContextRelease(c);
        return fwrite(rgba.bytes, 1, rgba.length, stdout) == rgba.length ? 0 : 5;
    }
}

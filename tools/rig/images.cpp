#include <CoreGraphics/CoreGraphics.h>
#include <ImageIO/ImageIO.h>
#include <cstdio>
#include <cstring>
#include <cstdlib>

static CFURLRef path(const char *s) {
    return CFURLCreateFromFileSystemRepresentation(nullptr, (const UInt8 *)s, strlen(s), false);
}
int main(int argc, char **argv) {
    if (argc != 5)
        return 1;
    auto url = path(argv[1]);
    auto source = CGImageSourceCreateWithURL(url, nullptr);
    if (!source)
        return 2;
    auto image = CGImageSourceCreateImageAtIndex(source, 0, nullptr);
    if (!image)
        return 3;
    int w = atoi(argv[2]);
    auto cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    auto ctx = CGBitmapContextCreate(nullptr, w, w, 8, w * 4, cs, kCGImageAlphaNoneSkipLast);
    CGContextSetInterpolationQuality(ctx, kCGInterpolationHigh);
    CGContextDrawImage(ctx, CGRectMake(0, 0, w, w), image);
    FILE *raw = fopen(argv[3], "wb");
    fwrite(CGBitmapContextGetData(ctx), 4, w * w, raw);
    fclose(raw);
    auto out = path(argv[4]);
    auto dst = CGImageDestinationCreateWithURL(out, CFSTR("public.jpeg"), 1, nullptr);
    auto resized = CGBitmapContextCreateImage(ctx);
    double quality = .955;
    auto value = CFNumberCreate(nullptr, kCFNumberDoubleType, &quality);
    auto options = CFDictionaryCreateMutable(nullptr, 1, &kCFTypeDictionaryKeyCallBacks,
                                             &kCFTypeDictionaryValueCallBacks);
    CFDictionarySetValue(options, kCGImageDestinationLossyCompressionQuality, value);
    CGImageDestinationAddImage(dst, resized, options);
    if (!CGImageDestinationFinalize(dst))
        return 4;
    CFRelease(options);
    CFRelease(value);
    CGImageRelease(resized);
    CFRelease(dst);
    CFRelease(out);
    CGContextRelease(ctx);
    CGColorSpaceRelease(cs);
    CGImageRelease(image);
    CFRelease(source);
    CFRelease(url);
}

// Type and floor plates for the offline replay. No window is captured.
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreText/CoreText.h>
#import <ImageIO/ImageIO.h>

static const int W=1440,H=900;
static void color(CGContextRef c,unsigned hex,double alpha) {
    CGContextSetRGBFillColor(c,((hex>>16)&255)/255.,((hex>>8)&255)/255.,(hex&255)/255.,alpha);
}
static void rounded(CGContextRef c,double x,double y,double w,double h,double r) {
    CGPathRef path=CGPathCreateWithRoundedRect(CGRectMake(x,H-y-h,w,h),r,r,NULL);
    CGContextAddPath(c,path);
    CGContextFillPath(c);
    CGPathRelease(path);
}
static void label(CGContextRef c,NSString *s,NSString *name,double size,unsigned ink,double x,double y,double spacing) {
    CTFontRef font=CTFontCreateWithName((__bridge CFStringRef)name,size,NULL);
    NSDictionary *attrs=@{(__bridge NSString*)kCTFontAttributeName:(__bridge id)font,
        (__bridge NSString*)kCTKernAttributeName:@(spacing),
        (__bridge NSString*)kCTForegroundColorFromContextAttributeName:@YES};
    NSAttributedString *text=[[NSAttributedString alloc]initWithString:s attributes:attrs];
    CTLineRef line=CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)text);
    color(c,ink,1);
    CGContextSetTextPosition(c,x,H-y);
    CTLineDraw(line,c);
    CFRelease(line);
    CFRelease(font);
}

int main(int argc,char **argv){
    @autoreleasepool {
        if(argc!=3)return 2;
        NSString *dir=[NSString stringWithUTF8String:argv[1]];
        NSURL *url=[NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[2]]];
        CGImageSourceRef src=CGImageSourceCreateWithURL((__bridge CFURLRef)url,NULL);
        if(!src)return 3;
        CGImageRef icon=CGImageSourceCreateImageAtIndex(src,0,NULL);
        CFRelease(src);
        NSArray *chapters=@[@"Follow the ball",@"A little kick",@"Wing tap",@"Hold on tight",@"Tumble and recover",@"Blink and slide",@"Time for a nap"];
        NSArray *inputs=@[@"MOVE",@"LEFT CLICK",@"RIGHT CLICK",@"DRAG",@"SCROLL",@"CLICK NEAR & FAR",@"20 SECONDS IDLE"];
        NSArray *notes=@[@"Turn, run and catch up",@"Reach with the nearer boot",@"Watch the ball on contact",@"The ball takes the lead",@"Rest for a moment, then stand",@"Distance changes the move",@"The idle wait is shortened"];
        for(int i=0;i<7;i++){
            NSMutableData *out=[NSMutableData dataWithLength:W*H*4];
            CGColorSpaceRef cs=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            CGContextRef c=CGBitmapContextCreate(out.mutableBytes,W,H,8,W*4,cs,
                kCGBitmapByteOrder32Little|kCGImageAlphaPremultipliedFirst);
            BOOL dusk=i==6;
            unsigned dark=dusk?0xfaf2df:0x203955, sub=dusk?0xb2cbe4:0x496b8c,accent=dusk?0xffbe82:0xaf412e;
            CGFloat day[]={.959,.975,.989,1, .836,.913,.982,1, .743,.843,.947,1};
            CGFloat night[]={.224,.310,.467,1, .137,.210,.329,1, .093,.155,.252,1};
            CGGradientRef g=CGGradientCreateWithColorComponents(cs,dusk?night:day,NULL,3);
            CGContextDrawRadialGradient(c,g,CGPointMake(535,734),10,CGPointMake(535,734),1090,3);
            CGGradientRelease(g);
            CGContextSetRGBStrokeColor(c,dusk?.67:1,dusk?.80:1,1,dusk?.086:.35);
            CGContextSetLineWidth(c,1);
            for(int j=-13;j<=13;j++){
                double x=W/2+j*144;
                for(int k=-1;k<=1;k+=2){
                    CGContextMoveToPoint(c,x-900,H/2-k*519.615);
                    CGContextAddLineToPoint(c,x+900,H/2+k*519.615);
                }
            }
            CGContextStrokePath(c);
            if(dusk){
                for(int j=0;j<37;j++){
                    int x=(37+j*563)%W,y=(79+j*j*131)%656;
                    double a=j%6==0 ? 3.2 : 1.65;
                    color(c,0xfff1c8,.35+.09*(j%6));
                    CGContextFillEllipseInRect(c,CGRectMake(x,H-y,a,a));
                }
            }
            color(c,0xffffff,dusk?.13:.88);
            rounded(c,54,46,74,74,23);
            CGContextDrawImage(c,CGRectMake(57,H-117,68,68),icon);
            label(c,@"Sovushka",@"AvenirNext-Bold",39,dark,149,84,-1.3);
            label(c,@"WINDOWS X64   /   RENDERER REPLAY",@"AvenirNext-DemiBold",13.5,sub,151,111,1.35);
            label(c,@"0.5x   /   RED BALL ON",@"AvenirNext-DemiBold",15,sub,1174,82,1.15);
            for(int j=0;j<7;j++){
                color(c,j==i?accent:sub,j==i?1:.21);
                rounded(c,1175+j*30,99,23,5,2.5);
            }
            label(c,inputs[i],@"AvenirNext-Bold",16,accent,58,760,1.6);
            label(c,chapters[i],@"AvenirNext-Bold",44,dark,56,817,-1.4);
            label(c,notes[i],@"AvenirNext-Medium",22,sub,58,854,0);
            label(c,[NSString stringWithFormat:@"0%d",i+1],@"AvenirNext-Bold",46,dark,1266,831,-1);
            label(c,@"/ 07",@"AvenirNext-Medium",21,sub,1328,831,0);
            CGContextRelease(c);CGColorSpaceRelease(cs);
            NSString *file=[dir stringByAppendingPathComponent:[NSString stringWithFormat:@"plate%d.bgra",i]];
            if(![out writeToFile:file atomically:YES])return 4;
        }
        CGImageRelease(icon);
    }
    return 0;
}

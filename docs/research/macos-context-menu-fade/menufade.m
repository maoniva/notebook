// Measures how an AppKit context menu appears and disappears: samples the screen over the menu and the menu
// window's alpha at every tick while the menu opens, stays and is cancelled.
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <dlfcn.h>
typedef CGImageRef (*CreateImage)(CGRect, CGWindowListOption, CGWindowID, CGWindowImageOption);

@interface Blue : NSView @end
@implementation Blue
- (void)drawRect:(NSRect)r { [[NSColor colorWithSRGBRed:0 green:0 blue:1 alpha:1] setFill]; NSRectFill(r); }
@end

static NSWindow *window; static NSMenu *menu; static double start; static CGPoint samplePoint; static double popAt = -1;
static NSMutableString *out;

static void sample(NSString *what) {
    double t = CACurrentMediaTime() - start;
    CGRect rect = CGRectMake(samplePoint.x, samplePoint.y, 1, 1);
    static CreateImage create; if (!create) create = (CreateImage)dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
    CGImageRef image = create(rect, kCGWindowListOptionOnScreenOnly, kCGNullWindowID, kCGWindowImageNominalResolution);
    unsigned char px[4] = {0};
    if (image) {
        CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(px, 1, 1, 8, 4, space, kCGImageAlphaPremultipliedLast);
        CGContextDrawImage(ctx, CGRectMake(0, 0, 1, 1), image);
        CGContextRelease(ctx); CGColorSpaceRelease(space); CGImageRelease(image);
    }
    NSString *alphas = @"";
    CFArrayRef list = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID);
    for (NSDictionary *info in (__bridge NSArray *)list) {
        if ([info[(id)kCGWindowOwnerPID] intValue] != getpid()) continue;
        int layer = [info[(id)kCGWindowLayer] intValue];
        if (layer == 0) continue;
        alphas = [alphas stringByAppendingFormat:@" layer%d:%.3f", layer, [info[(id)kCGWindowAlpha] doubleValue]];
    }
    CFRelease(list);
    NSString *nsAlphas = @"";
    for (NSWindow *w in [NSApp windows]) {
        if (w == window || !w.isVisible) continue;
        nsAlphas = [nsAlphas stringByAppendingFormat:@" %@:%.3f", NSStringFromClass([w class]), w.alphaValue];
    }
    [out appendFormat:@"%.4f %@ rgb %d %d %d |%@ |%@\n", t, what, px[0], px[1], px[2], alphas, nsAlphas];
}

@interface Driver : NSObject @end
@implementation Driver
- (void)tick:(NSTimer *)timer { sample(@"tick"); }
- (void)cancel { sample(@"cancel"); [menu cancelTracking]; }
- (void)pop {
    menu = [[NSMenu alloc] initWithTitle:@""];
    for (NSString *title in @[@"Cut", @"Copy", @"Paste", @"Select All", @"Look Up"]) [menu addItemWithTitle:title action:nil keyEquivalent:@""];
    NSView *content = window.contentView;
    NSPoint at = NSMakePoint(40, 260);
    NSPoint screen = [window convertPointToScreen:[content convertPoint:NSMakePoint(90, 245) toView:nil]];
    samplePoint = CGPointMake(screen.x, NSScreen.screens[0].frame.size.height - screen.y);
    [self performSelector:@selector(cancel) withObject:nil afterDelay:0.8 inModes:@[NSRunLoopCommonModes]];
    popAt = CACurrentMediaTime() - start;
    [out appendFormat:@"%.4f pop sample at %.1f %.1f\n", popAt, samplePoint.x, samplePoint.y];
    [menu popUpMenuPositioningItem:nil atLocation:at inView:content];
    sample(@"returned");
    [self performSelector:@selector(finish) withObject:nil afterDelay:0.8 inModes:@[NSRunLoopCommonModes]];
}
- (void)finish { printf("%s", out.UTF8String); fflush(stdout); exit(0); }
@end

int main(void) {
    @autoreleasepool {
        out = [NSMutableString string];
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSRect region = NSMakeRect(0, 0, 400, 300);
        const char *env = getenv("HOST_WINDOW_REGION");
        double x = 0, y = 0, w = 0, h = 0;
        if (env && sscanf(env, "%lf,%lf,%lf,%lf", &x, &y, &w, &h) == 4) {
            double mainHeight = NSScreen.screens[0].frame.size.height;
            region = NSMakeRect(x + 20, mainHeight - y - 20 - 300, 400, 300);
        }
        window = [[NSWindow alloc] initWithContentRect:region styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        window.contentView = [[Blue alloc] initWithFrame:NSMakeRect(0, 0, 400, 300)];
        [window makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
        start = CACurrentMediaTime();
        Driver *driver = [Driver new];
        NSTimer *timer = [NSTimer timerWithTimeInterval:0.004 target:driver selector:@selector(tick:) userInfo:nil repeats:YES];
        [[NSRunLoop mainRunLoop] addTimer:timer forMode:NSRunLoopCommonModes];
        [driver performSelector:@selector(pop) withObject:nil afterDelay:0.6];
        [NSApp run];
    }
}

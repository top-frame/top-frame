// film FOLDER NAME SECONDS: watches the menu bar and prints every change with its time. ICONS as for look.swift.
#import <Cocoa/Cocoa.h>
#import <dlfcn.h>
typedef CGImageRef (*Grab)(CGDirectDisplayID, CGRect);
static CGFloat scale;
static CGImageRef grab(Grab f, NSString *tmp) {
    CGRect r = CGRectMake(0, 0, CGDisplayBounds(CGMainDisplayID()).size.width, 36);
    CGImageRef i = f ? f(CGMainDisplayID(), r) : NULL;
    if (i) return i;
    NSTask *t = [NSTask new]; t.launchPath = @"/usr/sbin/screencapture";
    t.arguments = @[@"-x", @"-t", @"png", @"-R", [NSString stringWithFormat:@"0,0,%d,36", (int)r.size.width], tmp];
    [t launch]; [t waitUntilExit];
    NSBitmapImageRep *b = [NSBitmapImageRep imageRepWithData:[NSData dataWithContentsOfFile:tmp]];
    return b ? CGImageRetain(b.CGImage) : NULL;
}
int main(int c, char **v) { @autoreleasepool {
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (c == 2) { // film windows: who owns a window at the level of the menu bar's icons
        for (int all = 0; all < 2; all++) { NSArray *l = CFBridgingRelease(CGWindowListCopyWindowInfo(all ? kCGWindowListOptionAll : kCGWindowListOptionOnScreenOnly, 0)); printf("       %s\n", all ? "all windows:" : "on screen:");
            for (NSDictionary *w in l) if ([w[@"kCGWindowLayer"] intValue] == 25 || [w[@"kCGWindowLayer"] intValue] == 24) { NSDictionary *b = w[@"kCGWindowBounds"];
                NSRunningApplication *a = [NSRunningApplication runningApplicationWithProcessIdentifier:[w[@"kCGWindowOwnerPID"] intValue]];
                printf("         %d %s (%s) %s x=%s y=%s %sx%s\n", [w[@"kCGWindowLayer"] intValue], [w[@"kCGWindowOwnerName"] description].UTF8String, (a.bundleIdentifier ?: @"-").UTF8String, [w[@"kCGWindowName"] description].UTF8String, [b[@"X"] description].UTF8String, [b[@"Y"] description].UTF8String, [b[@"Width"] description].UTF8String, [b[@"Height"] description].UTF8String); } }
        return 0; }
    NSString *folder = @(v[1]), *name = @(v[2]); double secs = atof(v[3]);
    Grab f = dlsym(RTLD_DEFAULT, "CGDisplayCreateImageForRect");
    NSMutableArray *icons = [NSMutableArray new];
    for (NSString *p in [@(getenv("ICONS") ?: "") componentsSeparatedByString:@" "]) { NSArray *kv = [p componentsSeparatedByString:@"="]; if (kv.count == 2) [icons addObject:kv]; }
    double start = [NSDate timeIntervalSinceReferenceDate], gapMax = 0, prev = start; NSString *last = nil; int frames = 0, saved = 0;
    while ([NSDate timeIntervalSinceReferenceDate] - start < secs) { @autoreleasepool {
        CGImageRef im = grab(f, [folder stringByAppendingPathComponent:@"film-tmp.png"]);
        double at = [NSDate timeIntervalSinceReferenceDate];
        if (!im) { [NSThread sleepForTimeInterval:.05]; continue; }
        int w = (int)CGImageGetWidth(im), h = (int)CGImageGetHeight(im); scale = w / CGDisplayBounds(CGMainDisplayID()).size.width;
        static unsigned char *px; static CGContextRef ctx; if (!ctx) { px = calloc(w * h, 4); ctx = CGBitmapContextCreate(px, w, h, 8, w * 4, CGColorSpaceCreateWithName(kCGColorSpaceSRGB), kCGImageAlphaPremultipliedLast); }
        CGContextDrawImage(ctx, CGRectMake(0, 0, w, h), im);
        NSMutableString *line = [NSMutableString new];
        for (NSArray *kv in icons) {
            unsigned rgb = (unsigned)strtoul([kv[1] UTF8String], NULL, 16); int n = 0;
            for (int i = 0; i < w * h; i++) { unsigned char *p = px + i * 4; if (abs(p[0] - (int)(rgb >> 16 & 255)) + abs(p[1] - (int)(rgb >> 8 & 255)) + abs(p[2] - (int)(rgb & 255)) < 60) n++; }
            [line appendFormat:@"%@%@ ", kv[0], n >= 60 * scale * scale ? @"+" : n ? @"~" : @"-"];
        }
        // Pieces of dark ink in the right 60 % of the bar, so items without a colour count as well.
        int pieces = 0, gap = 999, y0 = 4 * scale, y1 = 24 * scale; int wide = 0, from = 0;
        for (int x = w * 4 / 10; x < w; x++) {
            BOOL dark = NO;
            for (int y = y0; y < y1 && !dark; y++) { unsigned char *p = px + (y * w + x) * 4; int hi = MAX(p[0], MAX(p[1], p[2])), lo = MIN(p[0], MIN(p[1], p[2])); dark = hi < 110 && hi - lo < 40; }
            if (dark) { if (gap > 7 * scale) { pieces++; from = x; } gap = 0; wide = MAX(wide, x - from); } else gap++;
        }
        [line appendFormat:@"ink %d", pieces];
        frames++; gapMax = MAX(gapMax, at - prev); prev = at;
        if (![line isEqual:last]) {
            printf("       +%.2f s  %s\n", at - start, line.UTF8String); last = line;
            if (saved++ < 14) { NSBitmapImageRep *b = [[NSBitmapImageRep alloc] initWithCGImage:im];
                [[b representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:[NSString stringWithFormat:@"%@/%@-%04d.png", folder, name, (int)((at - start) * 100)] atomically:YES]; }
        }
        CGImageRelease(im); [NSThread sleepForTimeInterval:.02];
    } }
    printf("       %d frames, longest gap %.2f s, %s\n", frames, gapMax, f ? "direct" : "screencapture");
} return 0; }

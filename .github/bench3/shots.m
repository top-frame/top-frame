// Temporary: pictures of the pages in a real WKWebView, with the Mac's own fonts and controls.
// shots <url> <dir>
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
@interface NSObject (WebKitSPI)
+ (NSArray *)_features;
- (void)_setEnabled:(BOOL)on forFeature:(id)f;
- (void)_setOverrideDeviceScaleFactor:(CGFloat)f;
- (void)_setWindowOcclusionDetectionEnabled:(BOOL)on;
@end
static void spin(double s) { [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:s]]; }
static BOOL waitFor(BOOL (^ready)(void)) { NSDate *end = [NSDate dateWithTimeIntervalSinceNow:10]; while (!ready() && end.timeIntervalSinceNow > 0) spin(.02); return ready(); }
int main(int argc, char **argv) { @autoreleasepool {
  NSString *base = @(argv[1]), *dir = @(argv[2]);
  [NSApplication sharedApplication]; [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular]; [NSApp finishLaunching];
  NSString *palette = @"document.dispatchEvent(new KeyboardEvent('keydown',{key:'k',metaKey:true,bubbles:true}));const i=document.querySelector('.cmdk input');if(i){i.value='keep awake';i.dispatchEvent(new Event('input',{bubbles:true}))}";
  NSString *rings = @"localStorage.setItem('bw-cards','health,quick,timeline,gpu,temp,power,bt,audio,clock,vpn,weather,timemachine,countdown,personal,battin,wifi');";
  NSMutableArray *shots = [NSMutableArray new]; // name, page, width, height, dark, then, before
  void (^add)(NSString *, NSString *, int, int, BOOL, NSString *, NSString *) = ^(NSString *n, NSString *h, int w, int t, BOOL d, NSString *then, NSString *before) { [shots addObject:@[n, h, @(w), @(t), @(d), then, before]]; };
  NSString *(^go)(NSString *) = ^(NSString *id) { return [NSString stringWithFormat:@"document.querySelector('.nav[data-id=\"%@\"]').click()", id]; };
  for (NSString *m in @[@"light", @"dark"]) { BOOL d = [m isEqual:@"dark"]; NSString *(^n)(NSString *) = ^(NSString *x) { return [NSString stringWithFormat:@"%@-%@", x, m]; };
    add(n(@"readme-overview"), @"#mock", 440, 780, d, @"", rings); add(n(@"readme-network"), @"#mock-net", 440, 780, d, @"", @""); add(n(@"readme-palette"), @"#mock", 440, 780, d, palette, rings);
    add(n(@"readme-menubar"), @"#mock-settings", 900, 640, d, go(@"menubar"), @""); add(n(@"readme-appearance"), @"#mock-settings", 900, 640, d, go(@"appearance"), @"");
    add(n(@"site-overview"), @"#mock", 440, 875, d, @"", @""); add(n(@"site-network"), @"#mock-net", 440, 875, d, @"", @""); add(n(@"site-processes"), @"#mock-proc", 440, 875, d, @"", @""); add(n(@"site-tools"), @"#mock-tools", 440, 875, d, @"", @"");
    add(n(@"site-simple"), @"#mock", 440, 875, d, @"", @"localStorage.setItem('bw-view','simple');"); add(n(@"site-palette"), @"#mock", 440, 875, d, palette, @""); add(n(@"site-general"), @"#mock-settings", 908, 608, d, @"", @""); add(n(@"site-wide"), @"#mock", 1020, 680, d, @"", @"");
    add(n(@"check-plugins"), @"#mock-settings", 900, 660, d, go(@"plugins"), @""); add(n(@"check-battery"), @"#mock-settings", 900, 660, d, go(@"battery"), @""); add(n(@"check-640"), @"#mock", 640, 900, d, @"", @""); }
  for (NSString *t in @[@"matcha", @"tokyo-night", @"synthwave-84", @"sakura", @"blueprint"]) add([@"theme-" stringByAppendingString:t], @"#mock", 440, 560, NO, @"", [rings stringByAppendingFormat:@"localStorage.setItem('bw-theme','%@');", t]);
  NSString *css = @"html.mock #root,html.mock-settings #root{padding:0!important}html.mock .app,html.mock-settings .shell{width:100%!important;height:100%!important;max-height:none!important;border-radius:0!important}.mock-back{display:none!important}";
  for (NSArray *s in shots) @autoreleasepool {
    if (argc > 3 && ![s[0] containsString:@(argv[3])]) continue;
    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new]; cfg.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    for (id f in [(id)WKPreferences.class _features]) if ([[f valueForKey:@"key"] isEqual:@"AcceleratedDrawingEnabled"]) [(id)cfg.preferences _setEnabled:NO forFeature:f];
    [cfg.userContentController addUserScript:[[WKUserScript alloc] initWithSource:[NSString stringWithFormat:@"%@{const s=document.createElement('style');s.textContent='%@';document.documentElement.append(s)}", s[6], css] injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSRect rect = NSMakeRect(40, 40, [s[2] doubleValue], [s[3] doubleValue]);
    NSWindow *win = [[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    win.releasedWhenClosed = NO; win.appearance = [NSAppearance appearanceNamed:[s[4] boolValue] ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    WKWebView *web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, rect.size.width, rect.size.height) configuration:cfg];
    if ([web respondsToSelector:@selector(_setWindowOcclusionDetectionEnabled:)]) [(id)web _setWindowOcclusionDetectionEnabled:NO];
    [(id)web _setOverrideDeviceScaleFactor:2]; win.level = NSFloatingWindowLevel; win.contentView = web; [win makeKeyAndOrderFront:nil]; [win orderFrontRegardless]; [NSApp activateIgnoringOtherApps:YES];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:[NSString stringWithFormat:@"%@/index.html%@", base, s[1]]]]];
    __block BOOL ready = NO; // the page is drawn once it has its cards or its section
    for (int i = 0; i < 300 && !ready; i++) { __block BOOL told = NO; [web evaluateJavaScript:@"document.readyState=='complete'&&!!document.querySelector('.app .card,.shell .content .nav,.shell .nav')" completionHandler:^(id r, NSError *e) { ready = [r isKindOfClass:NSNumber.class] && [r boolValue]; told = YES; }]; waitFor(^{ return told; }); spin(.15); }
    if (!ready) printf("%s: the page was not ready\n", [s[0] UTF8String]);
    spin(1.5);
    if ([s[5] length]) { [web evaluateJavaScript:[NSString stringWithFormat:@"%@;1", s[5]] completionHandler:^(id r, NSError *e) { if (e) printf("%s: %s\n", [s[0] UTF8String], e.description.UTF8String); }]; spin(1); }
    __block NSImage *img = nil; __block BOOL done = NO;
    [web takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *i, NSError *e) { img = i; done = YES; if (e) printf("%s: %s\n", [s[0] UTF8String], e.description.UTF8String); }];
    waitFor(^{ return done; });
    CGImageRef cg = [img CGImageForProposedRect:NULL context:nil hints:nil];
    NSData *png = cg ? [[[NSBitmapImageRep alloc] initWithCGImage:cg] representationUsingType:NSBitmapImageFileTypePNG properties:@{}] : nil;
    [png writeToFile:[NSString stringWithFormat:@"%@/%@.png", dir, s[0]] atomically:YES];
    printf("%s %zux%zu, %lu bytes\n", [s[0] UTF8String], cg ? CGImageGetWidth(cg) : 0, cg ? CGImageGetHeight(cg) : 0, (unsigned long)png.length); fflush(stdout);
    [win close];
  }
  exit(0);
} }

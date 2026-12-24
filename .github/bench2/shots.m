// Temporary: pictures of the pages in a real WKWebView, with the Mac's own fonts and controls.
// shots <url> <dir>
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
@interface NSObject (WebKitSPI)
+ (NSArray *)_features;
- (void)_setEnabled:(BOOL)on forFeature:(id)f;
- (void)_setOverrideDeviceScaleFactor:(CGFloat)f;
@end
static void spin(double s) { [[NSRunLoop currentRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:s]]; }
static BOOL wait(BOOL (^ready)(void)) { NSDate *end = [NSDate dateWithTimeIntervalSinceNow:10]; while (!ready() && end.timeIntervalSinceNow > 0) spin(.02); return ready(); }
int main(int argc, char **argv) { @autoreleasepool {
  NSString *base = @(argv[1]), *dir = @(argv[2]);
  [NSApplication sharedApplication]; [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory]; [NSApp finishLaunching];
  NSString *simple = @"[...document.querySelectorAll('button')].find(b=>b.textContent.trim()==='Simple').click()";
  NSString *palette = @"document.dispatchEvent(new KeyboardEvent('keydown',{key:'k',metaKey:true,bubbles:true}));const i=document.querySelector('.cmdk input');if(i){i.value='keep awake';i.dispatchEvent(new Event('input',{bubbles:true}))}";
  NSArray *shots = @[ // name, page, width, height, dark, then
    @[@"overview-light", @"#mock", @440, @780, @0, @""], @[@"overview-dark", @"#mock", @440, @780, @1, @""],
    @[@"network-light", @"#mock-net", @440, @780, @0, @""], @[@"network-dark", @"#mock-net", @440, @780, @1, @""],
    @[@"processes-light", @"#mock-proc", @440, @780, @0, @""], @[@"processes-dark", @"#mock-proc", @440, @780, @1, @""],
    @[@"tools-light", @"#mock-tools", @440, @780, @0, @""], @[@"tools-dark", @"#mock-tools", @440, @780, @1, @""],
    @[@"simple-light", @"#mock", @440, @780, @0, simple], @[@"simple-dark", @"#mock", @440, @780, @1, simple],
    @[@"palette-dark", @"#mock", @440, @780, @1, palette], @[@"wide-dark", @"#mock", @1080, @740, @1, @""], @[@"overview-640", @"#mock", @640, @900, @0, @""],
    @[@"general-light", @"#mock-settings", @900, @640, @0, @""], @[@"menubar-light", @"#mock-settings", @900, @640, @0, @"document.querySelector('.nav[data-id=\"menubar\"]').click()"],
    @[@"appearance-dark", @"#mock-settings", @900, @640, @1, @"document.querySelector('.nav[data-id=\"appearance\"]').click()"], @[@"plugins-light", @"#mock-settings", @900, @640, @0, @"document.querySelector('.nav[data-id=\"plugins\"]').click()"],
  ];
  NSString *css = @"html.mock #root,html.mock-settings #root{padding:0!important}html.mock .app,html.mock-settings .shell{width:100%!important;height:100%!important;max-height:none!important;border-radius:0!important}";
  for (NSArray *s in shots) @autoreleasepool {
    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new]; cfg.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    for (id f in [(id)WKPreferences.class _features]) if ([[f valueForKey:@"key"] isEqual:@"AcceleratedDrawingEnabled"]) [(id)cfg.preferences _setEnabled:NO forFeature:f];
    [cfg.userContentController addUserScript:[[WKUserScript alloc] initWithSource:[NSString stringWithFormat:@"{const s=document.createElement('style');s.textContent='%@';document.documentElement.append(s)}", css] injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSRect rect = NSMakeRect(40, 40, [s[2] doubleValue], [s[3] doubleValue]);
    NSWindow *win = [[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    win.releasedWhenClosed = NO; win.appearance = [NSAppearance appearanceNamed:[s[4] boolValue] ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
    WKWebView *web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, rect.size.width, rect.size.height) configuration:cfg];
    [(id)web _setOverrideDeviceScaleFactor:2]; win.contentView = web; [win orderFrontRegardless];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:[NSString stringWithFormat:@"%@/index.html%@", base, s[1]]]]];
    spin(2);
    if ([s[5] length]) { [web evaluateJavaScript:[NSString stringWithFormat:@"%@;1", s[5]] completionHandler:^(id r, NSError *e) { if (e) printf("%s: %s\n", [s[0] UTF8String], e.description.UTF8String); }]; spin(1); }
    __block NSImage *img = nil; __block BOOL done = NO;
    [web takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *i, NSError *e) { img = i; done = YES; if (e) printf("%s: %s\n", [s[0] UTF8String], e.description.UTF8String); }];
    wait(^{ return done; });
    CGImageRef cg = [img CGImageForProposedRect:NULL context:nil hints:nil];
    NSData *png = cg ? [[[NSBitmapImageRep alloc] initWithCGImage:cg] representationUsingType:NSBitmapImageFileTypePNG properties:@{}] : nil;
    [png writeToFile:[NSString stringWithFormat:@"%@/%@.png", dir, s[0]] atomically:YES];
    printf("%s %zux%zu, %lu bytes\n", [s[0] UTF8String], cg ? CGImageGetWidth(cg) : 0, cg ? CGImageGetHeight(cg) : 0, (unsigned long)png.length); fflush(stdout);
    [win close];
  }
  exit(0);
} }

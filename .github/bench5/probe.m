// Temporary: does what WebKit draws follow a changed SVG style? probe <url> <label> <dir>
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#include <dlfcn.h>
@interface NSObject (WebKitSPI)
+ (NSArray *)_features;
- (void)_setEnabled:(BOOL)on forFeature:(id)f;
- (void)_setOverrideDeviceScaleFactor:(CGFloat)f;
- (void)_setWindowOcclusionDetectionEnabled:(BOOL)on;
@end
static void spin(double s) { NSDate *end = [NSDate dateWithTimeIntervalSinceNow:s]; while (end.timeIntervalSinceNow > 0) { NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:end inMode:NSDefaultRunLoopMode dequeue:YES]; if (e) [NSApp sendEvent:e]; } }
static id js(WKWebView *w, NSString *code) { __block BOOL done = NO; __block id out = nil; [w evaluateJavaScript:code completionHandler:^(id r, NSError *e) { out = e ? e.userInfo : r; done = YES; }]; for (int i = 0; i < 500 && !done; i++) spin(.02); return out; }
static void save(CGImageRef cg, NSString *path) { if (!cg) { printf("  no picture for %s\n", path.UTF8String); return; } NSData *d = [[[NSBitmapImageRep alloc] initWithCGImage:cg] representationUsingType:NSBitmapImageFileTypePNG properties:@{}]; [d writeToFile:path atomically:YES]; printf("  %s %zux%zu\n", path.lastPathComponent.UTF8String, CGImageGetWidth(cg), CGImageGetHeight(cg)); }

int main(int argc, char **argv) { @autoreleasepool {
  NSString *base = @(argv[1]), *label = @(argv[2]), *dir = @(argv[3]);
  [NSApplication sharedApplication]; [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular]; [NSApp finishLaunching];
  NSString *look = @"JSON.stringify({ring:[...document.querySelectorAll('.ring .prg')].slice(0,2).map(e=>[e.getAttribute('style'),getComputedStyle(e).strokeDashoffset]),health:(e=>e&&[e.getAttribute('style'),getComputedStyle(e).strokeDashoffset])(document.querySelector('.hscore .prg')),tabs:[...document.querySelectorAll('.seg button')].map(b=>[b.className,getComputedStyle(b.querySelector('.ic')).color,getComputedStyle(b.querySelector('use')).stroke]),vis:document.visibilityState,motion:document.documentElement.dataset.motion||'',reduce:matchMedia('(prefers-reduced-motion: reduce)').matches,frames:window.__n})";
  for (NSString *lean in @[@"yes", @"no"]) for (NSString *hash in @[@"#mock", @"#mock-net"]) @autoreleasepool {
    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new]; cfg.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    if ([lean isEqual:@"yes"]) for (id f in [(id)WKPreferences.class _features]) { NSString *k = [f valueForKey:@"key"]; if ([k isEqual:@"AcceleratedDrawingEnabled"] || [k isEqual:@"PreferPageRenderingUpdatesNear60FPSEnabled"]) [(id)cfg.preferences _setEnabled:NO forFeature:f]; }
    [cfg.userContentController addUserScript:[[WKUserScript alloc] initWithSource:@"window.__n=0;(function f(){window.__n++;requestAnimationFrame(f)})();{const s=document.createElement('style');s.textContent='html.mock #root{padding:0!important}html.mock .app{width:100%!important;height:100%!important;max-height:none!important;border-radius:0!important}';document.documentElement.append(s)}" injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSWindow *win = [[NSWindow alloc] initWithContentRect:NSMakeRect(60, 60, 440, 780) styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    win.releasedWhenClosed = NO; win.level = NSFloatingWindowLevel; win.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    WKWebView *web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 440, 780) configuration:cfg];
    if ([web respondsToSelector:@selector(_setWindowOcclusionDetectionEnabled:)]) [(id)web _setWindowOcclusionDetectionEnabled:NO];
    [(id)web _setOverrideDeviceScaleFactor:2]; win.contentView = web; [win makeKeyAndOrderFront:nil]; [win orderFrontRegardless]; [NSApp activateIgnoringOtherApps:YES];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:[NSString stringWithFormat:@"%@/index.html%@", base, hash]]]];
    for (int i = 0; i < 120; i++) { spin(.25); if ([[js(web, @"String(!!document.querySelector('.app .card'))") description] isEqual:@"true"]) break; }
    spin(4);
    NSString *name = [NSString stringWithFormat:@"%@-%@-%@", label, [hash isEqual:@"#mock"] ? @"ov" : @"net", [lean isEqual:@"yes"] ? @"lean" : @"stock"];
    printf("%s %s\n", name.UTF8String, [[js(web, look) description] UTF8String]);
    CGImageRef (*cap)(CGRect, uint32_t, uint32_t, uint32_t) = dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
    if (cap) save(cap(CGRectNull, 1u << 3, (uint32_t)win.windowNumber, 1u | (1u << 3)), [NSString stringWithFormat:@"%@/%@-screen.png", dir, name]);
    NSTask *t = [NSTask new]; t.launchPath = @"/usr/sbin/screencapture"; t.arguments = @[@"-x", @"-o", [NSString stringWithFormat:@"-l%ld", (long)win.windowNumber], [NSString stringWithFormat:@"%@/%@-capture.png", dir, name]]; [t launch]; for (int i = 0; i < 100 && t.isRunning; i++) spin(.05);
    __block NSImage *img = nil; __block BOOL done = NO;
    [web takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *i, NSError *e) { img = i; done = YES; }]; for (int i = 0; i < 500 && !done; i++) spin(.02);
    save([img CGImageForProposedRect:NULL context:nil hints:nil], [NSString stringWithFormat:@"%@/%@-snap.png", dir, name]);
    fflush(stdout); [win close];
  }
  exit(0);
} }

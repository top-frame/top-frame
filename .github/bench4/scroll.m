// Temporary: scrolls and switches tabs in a real WKWebView set up like the app's, and prints what it costs.
// bench <url> <label>
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <QuartzCore/QuartzCore.h>
#include <libproc.h>
#include <mach/mach_time.h>
#include <sys/resource.h>

@interface VMode : NSObject
- (instancetype)initWithWidth:(unsigned int)w height:(unsigned int)h refreshRate:(double)r;
@end
@interface VDesc : NSObject
@property (retain) dispatch_queue_t queue;
@property (retain) NSString *name;
@property unsigned int maxPixelsWide, maxPixelsHigh, productID, vendorID, serialNum;
@property CGSize sizeInMillimeters;
@property CGPoint redPrimary, greenPrimary, bluePrimary, whitePoint;
@end
@interface VSettings : NSObject
@property (retain) NSArray *modes;
@property unsigned int hiDPI;
@end
@interface VDisplay : NSObject
- (instancetype)initWithDescriptor:(id)d;
- (BOOL)applySettings:(id)s;
@property (readonly) unsigned int displayID;
@end
@interface NSObject (WebKitSPI)
+ (NSArray *)_features;
- (void)_setEnabled:(BOOL)on forFeature:(id)f;
- (pid_t)_webProcessIdentifier;
- (pid_t)_gpuProcessIdentifier;
- (void)_setOverrideDeviceScaleFactor:(CGFloat)f;
- (void)_setWindowOcclusionDetectionEnabled:(BOOL)on;
@end

static void spin(double s) {
  NSDate *end = [NSDate dateWithTimeIntervalSinceNow:s];
  while (end.timeIntervalSinceNow > 0) { NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:end inMode:NSDefaultRunLoopMode dequeue:YES]; if (e) [NSApp sendEvent:e]; }
}
static id js(WKWebView *w, NSString *code) {
  __block BOOL done = NO; __block id out = nil;
  [w evaluateJavaScript:code completionHandler:^(id r, NSError *e) { out = e ? e.userInfo : r; done = YES; }];
  NSDate *end = [NSDate dateWithTimeIntervalSinceNow:10];
  while (!done && end.timeIntervalSinceNow > 0) [[NSRunLoop currentRunLoop] runMode:NSDefaultRunLoopMode beforeDate:[NSDate dateWithTimeIntervalSinceNow:.01]];
  return out;
}
typedef struct { double cpu, mb; } Use;
static Use use(pid_t p) {
  struct rusage_info_v4 r; Use u = {0, 0};
  if (p > 0 && proc_pid_rusage(p, RUSAGE_INFO_V4, (rusage_info_t *)&r) == 0) {
    static mach_timebase_info_data_t tb; if (!tb.denom) mach_timebase_info(&tb);
    u.cpu = (double)(r.ri_user_time + r.ri_system_time) * tb.numer / tb.denom / 1e6; u.mb = r.ri_phys_footprint / 1048576.0;
  }
  return u;
}
static int layers; static double tallest;
static void walk(CALayer *l, double *h) {
  *h = fmod(*h * 31.7 + l.bounds.origin.y * 3.1 + l.position.y, 1e9); layers++;
  if (l.bounds.size.height > tallest) tallest = l.bounds.size.height;
  for (CALayer *s in l.sublayers.copy) walk(s, h);
}

// Where an event has to be to reach the middle of the page. It has no window, so WebKit reads its place as the
// window's; which screen AppKit measures from can change, so ask it and correct.
static CGPoint middle(WKWebView *web) {
  NSRect f = web.window.frame; CGFloat x = f.size.width / 2 + 60, y = f.size.height / 2;
  CGPoint at = CGPointMake(x, NSMaxY(NSScreen.screens[0].frame) - y);
  CGEventRef e = CGEventCreateScrollWheelEvent2(NULL, kCGScrollEventUnitPixel, 1, 0, 0, 0); CGEventSetLocation(e, at);
  NSPoint got = [NSEvent eventWithCGEvent:e].locationInWindow; CFRelease(e);
  return CGPointMake(at.x + x - got.x, at.y + got.y - y);
}
@interface Driver : NSObject
@property WKWebView *web; @property double delta; @property int ticks, moved, sent; @property double last; @property BOOL scrolling;
@property NSMutableArray *gaps; @property double lastMove, pos, max, went;
@end
@implementation Driver
- (void)tick:(CADisplayLink *)link {
  self.ticks++;
  double h = 0; layers = 0; walk(self.web.layer, &h);
  double now = CACurrentMediaTime();
  if (h != self.last) { if (self.moved++) [self.gaps addObject:@((now - self.lastMove) * 1000)]; self.last = h; self.lastMove = now; }
  if (!self.scrolling) return;
  if ((self.delta > 0 && self.pos >= self.max) || (self.delta < 0 && self.pos <= 0)) self.delta = -self.delta;
  self.pos += self.delta; self.went += fabs(self.delta);
  CGEventRef e = CGEventCreateScrollWheelEvent2(NULL, kCGScrollEventUnitPixel, 1, (int32_t)-self.delta, 0, 0);
  CGEventSetIntegerValueField(e, kCGScrollWheelEventIsContinuous, 1);
  CGEventSetIntegerValueField(e, (CGEventField)99, self.sent++ ? 2 : 1);
  CGEventSetLocation(e, middle(self.web));
  NSEvent *n = [NSEvent eventWithCGEvent:e]; CFRelease(e);
  if (self.sent == 1) printf("  first event at %.0f,%.0f in the window\n", n.locationInWindow.x, n.locationInWindow.y);
  [self.web scrollWheel:n];
}
- (void)end {
  CGEventRef e = CGEventCreateScrollWheelEvent2(NULL, kCGScrollEventUnitPixel, 1, 0, 0, 0);
  CGEventSetIntegerValueField(e, kCGScrollWheelEventIsContinuous, 1);
  CGEventSetIntegerValueField(e, (CGEventField)99, 4);
  CGEventSetLocation(e, middle(self.web));
  [self.web scrollWheel:[NSEvent eventWithCGEvent:e]]; CFRelease(e);
}
@end

static double pct(NSMutableArray *a, double p) { if (!a.count) return 0; [a sortUsingSelector:@selector(compare:)]; return [a[(NSUInteger)MIN(a.count - 1, a.count * p)] doubleValue]; }

int main(int argc, char **argv) { @autoreleasepool {
  NSString *base = @(argv[1]), *label = @(argv[2]);
  [NSApplication sharedApplication]; [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular]; [NSApp finishLaunching];
  // A 120 Hz Retina display that exists only for this process.
  id display = nil;
  @try {
    VDesc *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
    d.queue = dispatch_get_main_queue(); d.name = @"Bench"; d.maxPixelsWide = 2880; d.maxPixelsHigh = 1800; d.sizeInMillimeters = CGSizeMake(300, 190); d.productID = 0x1234; d.vendorID = 0x3456; d.serialNum = 1;
    d.redPrimary = CGPointMake(.64, .33); d.greenPrimary = CGPointMake(.30, .60); d.bluePrimary = CGPointMake(.15, .06); d.whitePoint = CGPointMake(.3127, .3290);
    display = [(VDisplay *)[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
    VSettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
    s.hiDPI = 1; s.modes = @[[(VMode *)[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:1440 height:900 refreshRate:120]];
    BOOL ok = display && [(VDisplay *)display applySettings:s];
    printf("virtual display: %s id %u\n", ok ? "yes" : "no", display ? [(VDisplay *)display displayID] : 0);
  } @catch (NSException *x) { printf("virtual display: %s\n", x.description.UTF8String); }
  spin(1); for (int i = 0; i < 60 && NSScreen.screens.count < 2; i++) spin(.25); // AppKit hears of the new screen a little later
  spin(1);
  { uint32_t n = 0; CGDirectDisplayID ids[8]; CGGetOnlineDisplayList(8, ids, &n);
    for (uint32_t i = 0; i < n; i++) { CGDisplayModeRef m = CGDisplayCopyDisplayMode(ids[i]); printf("display %u %.0fx%.0f %.0f Hz\n", ids[i], CGDisplayBounds(ids[i]).size.width, CGDisplayBounds(ids[i]).size.height, m ? CGDisplayModeGetRefreshRate(m) : 0); if (m) CGDisplayModeRelease(m); } }
  NSScreen *screen = NSScreen.screens[0];
  for (NSScreen *s in NSScreen.screens) {
    printf("screen %s %.0fx%.0f @%.0fx %ld Hz\n", s.localizedName.UTF8String, s.frame.size.width, s.frame.size.height, s.backingScaleFactor, (long)s.maximumFramesPerSecond);
    if (s.maximumFramesPerSecond > screen.maximumFramesPerSecond) screen = s;
  }
  fflush(stdout);
  // GitHub's Macs have Reduce Motion on, which the page follows. Most people's do not: say so to the page, and drop its rules for it.
  NSString *moving = @"{const mm=window.matchMedia.bind(window);window.matchMedia=(q)=>mm(/reduced-motion/.test(q)?'not all':q);const go=()=>{window.__rm=(window.__rm||0);for(const s of document.styleSheets){let r;try{r=s.cssRules}catch(_){continue}for(let i=r.length-1;i>=0;i--)if(r[i].media&&/reduced-motion/.test(r[i].media.mediaText)){s.deleteRule(i);window.__rm++}}};addEventListener('DOMContentLoaded',go);addEventListener('load',go)}";
  struct { const char *hash; int w, h; const char *list; } runs[] = {
    {"#mock-settings", 900, 660, "general,menubar,alerts,plugins"},
    {"#mock", 640, 760, "ov,net,tools"},
  };
  for (int r = 0; r < 2; r++) {
    BOOL settings = r == 0;
    WKWebViewConfiguration *cfg = [WKWebViewConfiguration new];
    for (id f in [(id)WKPreferences.class _features]) {
      NSString *k = [f valueForKey:@"key"];
      if ([k isEqual:@"AcceleratedDrawingEnabled"] || [k isEqual:@"PreferPageRenderingUpdatesNear60FPSEnabled"]) [(id)cfg.preferences _setEnabled:NO forFeature:f];
    }
    NSString *css = @"html.mock #root,html.mock-settings #root{padding:0!important}html.mock .app{width:100%!important;max-height:none!important;border-radius:0!important}html.mock-settings .shell{width:100%!important;max-height:none!important;border-radius:0!important}";
    [cfg.userContentController addUserScript:[[WKUserScript alloc] initWithSource:[NSString stringWithFormat:@"{const s=document.createElement('style');s.textContent=%@;document.documentElement.append(s)}", [[NSString alloc] initWithData:[NSJSONSerialization dataWithJSONObject:css options:NSJSONWritingFragmentsAllowed error:nil] encoding:NSUTF8StringEncoding]] injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    [cfg.userContentController addUserScript:[[WKUserScript alloc] initWithSource:moving injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSRect rect = NSMakeRect(NSMinX(screen.frame) + 100, NSMinY(screen.frame) + 60, runs[r].w, runs[r].h);
    NSWindow *win = [[NSWindow alloc] initWithContentRect:rect styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    win.releasedWhenClosed = NO; win.level = NSFloatingWindowLevel;
    WKWebView *web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, rect.size.width, rect.size.height) configuration:cfg];
    if ([web respondsToSelector:@selector(_setWindowOcclusionDetectionEnabled:)]) [(id)web _setWindowOcclusionDetectionEnabled:NO];
    if (screen.backingScaleFactor < 2) [(id)web _setOverrideDeviceScaleFactor:2];
    win.contentView = [[NSView alloc] initWithFrame:web.frame]; win.contentView.wantsLayer = YES;
    if (!settings) { win.contentView.layer.cornerRadius = 26; win.contentView.layer.masksToBounds = YES; }
    [win.contentView addSubview:web];
    [win setFrame:rect display:YES]; [win makeKeyAndOrderFront:nil]; [win orderFrontRegardless]; [NSApp activateIgnoringOtherApps:YES];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:[NSString stringWithFormat:@"%@/index.html%s", base, runs[r].hash]]]];
    for (int i = 0; i < 60; i++) { spin(.25); if ([[js(web, @"String(document.readyState=='complete'&&!!document.querySelector('.app .card,.shell .content'))") description] isEqual:@"true"]) break; }
    spin(2.5);
    pid_t wp = [(id)web _webProcessIdentifier], gp = [web respondsToSelector:@selector(_gpuProcessIdentifier)] ? [(id)web _gpuProcessIdentifier] : 0, me = getpid();
    Driver *d = [Driver new]; d.web = web; d.gaps = [NSMutableArray new];
    CADisplayLink *link = [web displayLinkWithTarget:d selector:@selector(tick:)];
    [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    if (r == 0) { spin(1); printf("%s: display link %d ticks/s, dpr %s, %s, web pid %d gpu pid %d\n", label.UTF8String, d.ticks, [[js(web, @"String(devicePixelRatio)") description] UTF8String], [[js(web, @"'motion '+(document.documentElement.dataset.motion||'?')+', reduce '+matchMedia('(prefers-reduced-motion: reduce)').matches+', '+window.__rm+' rules dropped'") description] UTF8String], wp, gp); }
    js(web, @"window.__raf=()=>{const g=[],s=window.__s;let on=true,l=0,y=s.scrollTop,m=0;const f=()=>{const n=performance.now(),z=s.scrollTop;if(l)g.push(n-l);l=n;if(z!==y){m++;y=z}if(on)requestAnimationFrame(f)};requestAnimationFrame(f);return()=>{on=false;const t=g.reduce((a,b)=>a+b,0);g.sort((a,b)=>a-b);return JSON.stringify({fps:+(1000*g.length/Math.max(1,t)).toFixed(1),moves:+(1000*m/Math.max(1,t)).toFixed(1),p95:g[Math.floor(g.length*.95)],worst:g[g.length-1]})}};1");
    for (NSString *name in [@(runs[r].list) componentsSeparatedByString:@","]) {
      NSString *click = settings ? [NSString stringWithFormat:@".nav[data-id=\"%@\"]", name] : [NSString stringWithFormat:@"#tabs button[data-t=\"%@\"]", name];
      NSString *sel = settings ? @".content:not(.out)" : [NSString stringWithFormat:@"#p-%@", name];
      // 1. The switch: when the next frame comes, and how long the gaps are for half a second.
      Use w0 = use(wp), g0 = use(gp), m0 = use(me);
      js(web, [NSString stringWithFormat:@"window.__sw=null;{const g=[];const t0=performance.now();let l=t0;document.querySelector('%@').click();const c=performance.now()-t0;const f=()=>{const n=performance.now();g.push(n-l);l=n;if(n-t0<500)requestAnimationFrame(f);else window.__sw=JSON.stringify({js:+c.toFixed(1),first:+g[0].toFixed(1),second:+g[1].toFixed(1),worst:+Math.max(...g).toFixed(1),frames:g.length})};requestAnimationFrame(f)};1", click]);
      spin(.9);
      Use w1 = use(wp), g1 = use(gp), m1 = use(me);
      printf("%s %-10s switch %s cpu web %.0f gpu %.0f app %.0f ms\n", label.UTF8String, name.UTF8String, [[js(web, @"window.__sw") description] UTF8String], w1.cpu - w0.cpu, g1.cpu - g0.cpu, m1.cpu - m0.cpu);
      // 2. At rest, then a slow and a fast scroll, one event per display frame like a trackpad.
      js(web, [NSString stringWithFormat:@"window.__s=document.querySelector('%@');window.__s.scrollTop=0;1", sel]);
      d.max = [js(web, @"window.__s.scrollHeight-window.__s.clientHeight") doubleValue]; spin(.3);
      double hz = MAX(30, screen.maximumFramesPerSecond); if (d.max < 200) continue;
      for (int speed = 0; speed <= 5000; speed = speed ? (speed == 800 ? 5000 : 9999) : 800) {
        js(web, @"window.__s.scrollTop=0;window.__stop=window.__raf();1"); spin(.2);
        d.moved = 0; d.ticks = 0; d.sent = 0; d.pos = 0; d.went = 0; [d.gaps removeAllObjects]; d.delta = round(speed / hz); d.scrolling = speed > 0;
        w0 = use(wp); g0 = use(gp); m0 = use(me); double t0 = CACurrentMediaTime();
        spin(speed ? 2 : 1);
        d.scrolling = NO; double t = CACurrentMediaTime() - t0; int moved = d.moved, ticks = d.ticks;
        w1 = use(wp); g1 = use(gp); m1 = use(me); if (speed) [d end];
        id raf = js(web, @"window.__stop()"), at = js(web, @"Math.round(window.__s.scrollTop)");
        printf("%s %-10s %4d px/s: screen %5.1f fps (%d of %d, p95 %.0f, worst %.0f ms) page %s cpu/s web %.0f gpu %.0f app %.0f ms, went %.0f, at %s of %.0f\n", label.UTF8String, name.UTF8String, speed, moved / t, moved, ticks, pct(d.gaps, .95), pct(d.gaps, 1), [[raf description] UTF8String], (w1.cpu - w0.cpu) / t, (g1.cpu - g0.cpu) / t, (m1.cpu - m0.cpu) / t, d.went, [[at description] UTF8String], d.max);
      }
      fflush(stdout); spin(.2);
    }
    spin(3);
    Use a = use(wp), b = use(gp);
    printf("%s memory %s web %.1f MB, gpu %.1f MB\n", label.UTF8String, settings ? "settings" : "dashboard", a.mb, b.mb); fflush(stdout);
    [link invalidate]; [win close]; web = nil; win = nil; spin(.5);
  }
  exit(0);
} }

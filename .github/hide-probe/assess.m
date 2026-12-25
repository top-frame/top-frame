// Drives macOS 27's private menu bar assertion directly, one step per argument:
//   "on NAME 0,1,2 id.one,id.two"   "off NAME"   "wait MS"   "run SHELL COMMAND"
#import <Cocoa/Cocoa.h>
#import <dlfcn.h>
#import <objc/message.h>

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IOLBF, 0);
    [NSApplication sharedApplication];
    void *lib = dlopen("/System/Library/PrivateFrameworks/MenuBarClientCore.framework/MenuBarClientCore", RTLD_LAZY);
    Class config = NSClassFromString(@"MBAssessmentModeConfiguration"), assertion = NSClassFromString(@"MBAssessmentModeAssertion");
    if (!lib || !config || !assertion) {
        printf("no private menu bar framework: library %p, configuration %p, assertion %p\n", lib, config, assertion);
        return 1;
    }
    NSMutableDictionary *live = [NSMutableDictionary new];
    for (int i = 1; i < argc; i++) {
        NSString *step = @(argv[i]);
        NSArray<NSString *> *w = [step componentsSeparatedByString:@" "];
        NSString *op = w[0];
        if ([op isEqual:@"wait"]) {
            [[NSRunLoop mainRunLoop] runUntilDate:[NSDate dateWithTimeIntervalSinceNow:[w[1] doubleValue] / 1000]];
        } else if ([op isEqual:@"run"]) {
            system([step substringFromIndex:4].UTF8String);
        } else if ([op isEqual:@"on"]) {
            NSMutableArray *items = [NSMutableArray new], *ids = [NSMutableArray new];
            for (NSString *s in [w[2] componentsSeparatedByString:@","]) if (s.length && ![s isEqual:@"none"]) [items addObject:@(s.intValue)];
            if (w.count > 3) for (NSString *s in [w[3] componentsSeparatedByString:@","]) if (s.length) [ids addObject:s];
            id c = ((id(*)(id, SEL, id, id))objc_msgSend)([config alloc], sel_registerName("initWithAllowedSystemItems:allowedBundleIdentifiers:"), items, ids);
            id a = [[assertion alloc] init];
            NSString *name = [w[1] copy];
            CFAbsoluteTime t = CFAbsoluteTimeGetCurrent();
            void (^done)(NSError *) = [^(NSError *e) {
                printf("     [%s] answered after %.0f ms on %s: %s\n", name.UTF8String, (CFAbsoluteTimeGetCurrent() - t) * 1000,
                       NSThread.isMainThread ? "the main thread" : "another thread", e ? e.description.UTF8String : "ok");
            } copy];
            ((void (*)(id, SEL, id, id))objc_msgSend)(a, sel_registerName("activateWithConfiguration:completionHandler:"), c, done);
            live[name] = a;
        } else if ([op isEqual:@"off"]) {
            ((void (*)(id, SEL))objc_msgSend)(live[w[1]], sel_registerName("invalidate"));
            [live removeObjectForKey:w[1]];
        }
    }
    return 0;
}

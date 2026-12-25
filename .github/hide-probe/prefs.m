// Reads and flips macOS's own per-app switch, System Settings > Menu Bar > Allow in the Menu Bar.
//   prefs dump            every app in the list, with its switch
//   prefs raw             the whole list as macOS stores it
//   prefs set ID 0|1 [ID 0|1 …]
//   prefs fix ID 0|1 add|only PLACE…   also puts these icons behind the switch of ID (a place is an id or a path)
//   prefs new ID                       an entry for an app that has none
#import <Cocoa/Cocoa.h>

extern CFPropertyListRef _CFPreferencesCopyValueWithContainer(CFStringRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef);
extern void _CFPreferencesSetValueWithContainer(CFStringRef, CFPropertyListRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef);
extern Boolean _CFPreferencesSynchronizeWithContainer(CFStringRef, CFStringRef, CFStringRef, CFStringRef);

static CFStringRef const kDomain = CFSTR("group.com.apple.controlcenter"), kKey = CFSTR("trackedApplications");
static CFStringRef box(void) { return (CFStringRef)[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Group Containers/group.com.apple.controlcenter"]; }

static BOOL mentions(id node, NSString *id_) {
    if ([node isKindOfClass:NSString.class]) return [node isEqual:id_] || [node hasSuffix:[@"/" stringByAppendingString:id_]];
    if ([node isKindOfClass:NSArray.class]) { for (id x in node) if (mentions(x, id_)) return YES; }
    if ([node isKindOfClass:NSDictionary.class]) { for (id k in node) if (mentions(node[k], id_)) return YES; }
    return NO;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        setvbuf(stdout, NULL, _IOLBF, 0);
        const char *out = getenv("PREFS_OUT");
        if (out) freopen(out, "a", stdout);
        NSString *op = argc > 1 ? @(argv[1]) : @"dump";
        id raw = (id)_CFPreferencesCopyValueWithContainer(kKey, kDomain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, box());
        NSString *via = @"container";
        if (!raw) { raw = (id)CFPreferencesCopyValue(kKey, kDomain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost); via = @"plain domain"; }
        NSError *err = nil;
        BOOL nested = [raw isKindOfClass:NSData.class];
        NSPropertyListFormat format = 0;
        id list = nested ? [NSPropertyListSerialization propertyListWithData:raw options:NSPropertyListMutableContainers format:&format error:&err] : [raw mutableCopy];
        if (nested && !list) list = [NSJSONSerialization JSONObjectWithData:raw options:NSJSONReadingMutableContainers error:&err];
        printf("   read via %s: %s, %lu entries%s\n", via.UTF8String, raw ? NSStringFromClass([raw class]).UTF8String : "nothing", (unsigned long)[list count], err ? err.description.UTF8String : "");
        if ([op isEqual:@"raw"]) { printf("%s\n", [list description].UTF8String); return 0; }
        if ([op isEqual:@"dump"]) {
            for (id e in list) {
                if (![e isKindOfClass:NSDictionary.class]) { printf("   (%s) %s\n", NSStringFromClass([e class]).UTF8String, [[e description] stringByReplacingOccurrencesOfString:@"\n" withString:@" "].UTF8String); continue; }
                NSString *d = [[[e description] componentsSeparatedByCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet] componentsJoinedByString:@""];
                printf("   %s\n", d.UTF8String);
            }
            return 0;
        }
        if ([op isEqual:@"find"]) {
            for (int i = 2; i < argc; i++) for (id e in list) {
                if (![e isKindOfClass:NSDictionary.class] || !e[@"isAllowed"] || !mentions(e, @(argv[i]))) continue;
                NSString *d = [[[e description] componentsSeparatedByCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet] componentsJoinedByString:@""];
                printf("   %s\n", d.UTF8String);
            }
            return 0;
        }
        id (^place)(NSString *) = ^id(NSString *what) {
            if ([what hasPrefix:@"/"]) return @{@"adhocBinary": @{@"_0": @{@"relative": [NSURL fileURLWithPath:what isDirectory:NO].absoluteString}}};
            return @{@"bundle": @{@"_0": what}};
        };
        int changed = 0;
        if ([op isEqual:@"new"]) {
            id at = place(@(argv[2]));
            [list addObject:at];
            [list addObject:@{@"isAllowed": @YES, @"location": at, @"menuItemLocations": @[at]}];
            changed = 1;
        }
        if ([op isEqual:@"fix"]) {
            for (id e in list) {
                if (![e isKindOfClass:NSDictionary.class] || !e[@"isAllowed"] || !mentions(e[@"location"], @(argv[2]))) continue;
                NSMutableArray *icons = [@(argv[4]) isEqual:@"add"] ? [[e[@"menuItemLocations"] mutableCopy] autorelease] : [NSMutableArray array];
                for (int i = 5; i < argc; i++) [icons addObject:place(@(argv[i]))];
                e[@"menuItemLocations"] = icons;
                e[@"isAllowed"] = @(atoi(argv[3]) != 0);
                changed++;
            }
            argc = 0;
        }
        for (int i = 2; [op isEqual:@"set"] && i + 1 < argc; i += 2) {
            NSString *id_ = @(argv[i]); BOOL on = atoi(argv[i + 1]); BOOL found = NO;
            for (id e in list) {
                if (![e isKindOfClass:NSDictionary.class] || !e[@"isAllowed"] || !mentions(e[@"location"], id_)) continue;
                found = YES;
                if ([e[@"isAllowed"] boolValue] != on) { e[@"isAllowed"] = @(on); changed++; }
            }
            if (!found) printf("   %s is not in the list\n", id_.UTF8String);
        }
        if (changed) {
            id value = nested ? [NSPropertyListSerialization dataWithPropertyList:list format:format ?: NSPropertyListBinaryFormat_v1_0 options:0 error:&err] : list;
            _CFPreferencesSetValueWithContainer(kKey, (CFPropertyListRef)value, kDomain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, box());
            Boolean ok = _CFPreferencesSynchronizeWithContainer(kDomain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, box());
            printf("   wrote %d switch(es): %s\n", changed, ok ? "ok" : "REFUSED");
        } else printf("   nothing to change\n");
    }
    return 0;
}

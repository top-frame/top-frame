// rights WHAT ID ON: one way to reach macOS's list of menu bar apps, from an app without any permission.
#import <Cocoa/Cocoa.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>

extern CFPropertyListRef _CFPreferencesCopyValueWithContainer(CFStringRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef);
extern void _CFPreferencesSetValueWithContainer(CFStringRef, CFPropertyListRef, CFStringRef, CFStringRef, CFStringRef, CFStringRef);
extern Boolean _CFPreferencesSynchronizeWithContainer(CFStringRef, CFStringRef, CFStringRef, CFStringRef);

static void openFile(NSString *path) {
    int fd = open(path.fileSystemRepresentation, O_RDONLY);
    if (fd < 0) { printf("%s\n", strerror(errno)); return; }
    char some[64];
    printf("read %zd bytes\n", read(fd, some, sizeof some));
    close(fd);
}
static void openFolder(NSString *path) {
    DIR *d = opendir(path.fileSystemRepresentation);
    if (!d) { printf("%s\n", strerror(errno)); return; }
    int n = 0;
    while (readdir(d)) n++;
    printf("%d names\n", n);
    closedir(d);
}

int main(int argc, char **argv) {
    @autoreleasepool {
        setvbuf(stdout, NULL, _IOLBF, 0);
        NSString *what = argc > 1 ? @(argv[1]) : @"", *home = NSHomeDirectory();
        NSString *box = [home stringByAppendingPathComponent:@"Library/Group Containers/group.com.apple.controlcenter"];
        CFStringRef domain = CFSTR("group.com.apple.controlcenter"), key = CFSTR("trackedApplications");
        CFAbsoluteTime t = CFAbsoluteTimeGetCurrent();
        printf("%s: ", what.UTF8String);
        if ([what isEqual:@"file"]) openFile([box stringByAppendingPathComponent:@"Library/Preferences/group.com.apple.controlcenter.plist"]);
        else if ([what isEqual:@"folder"]) openFolder(box);
        else if ([what isEqual:@"messages"]) openFolder([home stringByAppendingPathComponent:@"Library/Messages"]);
        else if ([what isEqual:@"safari"]) openFolder([home stringByAppendingPathComponent:@"Library/Containers/com.apple.Safari/Data"]);
        else if ([what isEqual:@"tcc"]) openFile([home stringByAppendingPathComponent:@"Library/Application Support/com.apple.TCC/TCC.db"]);
        else if ([what isEqual:@"path"]) openFile(@(argv[2]));
        else {
            CFPropertyListRef raw = _CFPreferencesCopyValueWithContainer(key, domain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, (CFStringRef)box);
            printf("%s, %ld bytes; ", raw ? "read" : "NOTHING", raw ? CFDataGetLength(raw) : 0L);
            if (raw && [what isEqual:@"write"] && argc > 3) {
                NSPropertyListFormat format = 0;
                id list = [NSPropertyListSerialization propertyListWithData:(NSData *)raw options:NSPropertyListMutableContainers format:&format error:nil];
                int n = 0;
                for (id e in list) {
                    if (![e isKindOfClass:NSDictionary.class] || !e[@"isAllowed"] || ![[e[@"location"] description] containsString:@(argv[2])]) continue;
                    e[@"isAllowed"] = atoi(argv[3]) ? @YES : @NO;
                    n++;
                }
                NSData *data = [NSPropertyListSerialization dataWithPropertyList:list format:format options:0 error:nil];
                _CFPreferencesSetValueWithContainer(key, (CFPropertyListRef)data, domain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, (CFStringRef)box);
                Boolean ok = _CFPreferencesSynchronizeWithContainer(domain, kCFPreferencesCurrentUser, kCFPreferencesAnyHost, (CFStringRef)box);
                printf("wrote %d: %s", n, ok ? "ok" : "REFUSED");
            }
            printf("\n");
        }
        printf("   after %.2f s\n", CFAbsoluteTimeGetCurrent() - t);
    }
    return 0;
}

// Lists what the private menu bar framework offers: every class with its methods and ivars.
#import <Cocoa/Cocoa.h>
#import <dlfcn.h>
#import <objc/runtime.h>

int main(void) {
    const char *path = "/System/Library/PrivateFrameworks/MenuBarClientCore.framework/MenuBarClientCore";
    void *lib = dlopen(path, RTLD_LAZY);
    printf("library %p\n", lib);
    unsigned total = 0;
    Class *all = objc_copyClassList(&total);
    for (unsigned i = 0; i < total; i++) {
        const char *image = class_getImageName(all[i]);
        if (!image || !strstr(image, "MenuBarClientCore")) continue;
        printf("class %s : %s\n", class_getName(all[i]), class_getSuperclass(all[i]) ? class_getName(class_getSuperclass(all[i])) : "-");
        for (int meta = 0; meta < 2; meta++) {
            unsigned n = 0;
            Method *m = class_copyMethodList(meta ? object_getClass(all[i]) : all[i], &n);
            for (unsigned j = 0; j < n; j++) printf("   %c %s  %s\n", meta ? '+' : '-', sel_getName(method_getName(m[j])), method_getTypeEncoding(m[j]));
        }
        unsigned n = 0;
        Ivar *v = class_copyIvarList(all[i], &n);
        for (unsigned j = 0; j < n; j++) printf("   ivar %s  %s\n", ivar_getName(v[j]), ivar_getTypeEncoding(v[j]) ?: "");
    }
    return 0;
}

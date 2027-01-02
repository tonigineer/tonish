/* Preloaded into tonish by test_gpu.py: eglSwapBuffers fails REFUSED_SWAPS
 * times, after the first few, without an error that eglGetError would name,
 * as NVIDIA's driver does now and then. tonish looks EGL up with dlsym, which
 * is therefore what this stands in for. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <string.h>

typedef void *(*dlsym_t)(void *, const char *);
typedef unsigned (*swap_t)(void *, void *);
typedef void *(*proc_t)(const char *);

static swap_t swap;
static proc_t proc;
static int swaps;

static unsigned refusing(void *display, void *surface) {
    int n = ++swaps, refused = atoi(getenv("REFUSED_SWAPS"));
    return n > 5 && n <= 5 + refused ? 0 : swap(display, surface);
}

static void *looked_up(const char *name) {
    void *found = proc(name);
    if (found && !strcmp(name, "eglSwapBuffers")) {
        if (!swap)
            swap = (swap_t)found;
        return (void *)refusing;
    }
    return found;
}

void *dlsym(void *handle, const char *name) {
    static dlsym_t real;
    if (!real)
        real = (dlsym_t)dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.34");
    if (!real)
        real = (dlsym_t)dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.2.5");
    void *found = real(handle, name);
    if (found && !swap && !strcmp(name, "eglSwapBuffers"))
        swap = (swap_t)found;
    if (found && found == (void *)swap)
        return (void *)refusing;
    if (found && !proc && !strcmp(name, "eglGetProcAddress")) {
        proc = (proc_t)found;
        return (void *)looked_up;
    }
    return found;
}

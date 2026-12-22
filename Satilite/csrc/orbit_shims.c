#define _GNU_SOURCE
#include "orbit_shims.h"
#include <errno.h>
#include <stdint.h>
#include <unistd.h>
#include <sys/syscall.h>
#include <sys/prctl.h>

#ifndef PR_CAPBSET_READ
#define PR_CAPBSET_READ 23
#endif
#ifndef PR_CAPBSET_DROP
#define PR_CAPBSET_DROP 24
#endif
#ifndef PR_SET_NO_NEW_PRIVS
#define PR_SET_NO_NEW_PRIVS 38
#endif

int orbit_pivot_root(const char *new_root, const char *put_old) {
    return (int)syscall(SYS_pivot_root, new_root, put_old);
}

int orbit_set_no_new_privs(void) {
    return prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
}

int orbit_drop_all_caps(void) {
    // 1. Bounding set: drop every capability the kernel knows about.
    for (int cap = 0; cap < 64; cap++) {
        if (prctl(PR_CAPBSET_READ, cap, 0, 0, 0) < 0) {
            if (errno == EINVAL) break;       // past the last valid capability
            return -1;
        }
        if (prctl(PR_CAPBSET_DROP, cap, 0, 0, 0) < 0) return -1;
    }

    // 2. Current sets: clear effective, permitted and inheritable.
    struct { uint32_t version; int pid; } hdr = { 0x20080522, 0 };  // capability version 3
    struct { uint32_t effective, permitted, inheritable; } data[2] = {{0,0,0},{0,0,0}};
    return (int)syscall(SYS_capset, &hdr, data);
}

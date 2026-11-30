/* Test oracle only. Never linked into the Rust product.
 *
 * The harness's fixed clock (harness/NORMALISE.md, "Fixed clock"). Loaded
 * with DYLD_INSERT_LIBRARIES (macOS) or LD_PRELOAD (Linux) into the PHP
 * reference server and the wprs target server of one harness instance, it
 * makes their wall clock read
 *
 *     now = base + (real - anchor) / divisor
 *
 * from a 32-byte record in WPRS_CLOCK_FILE that the harness rewrites at each
 * comparison step (harness/fixed_clock.py): base is a whole second shared by
 * both servers, anchor the real time at which it was set, and divisor slows
 * the clock so a step does not cross a second while it runs. Each process
 * also returns strictly increasing microseconds, as microtime() callers
 * (cache last_changed) expect. For comparisons at millisecond precision,
 * a divisor of -1 holds both processes within the first millisecond.
 * With no file, or a record whose divisor is 0,
 * the real clock is returned. Monotonic clocks are left alone.
 */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#ifdef __APPLE__
#include <stdatomic.h>
#else
#include <dlfcn.h>
#include <stdatomic.h>
#endif

struct record {
    volatile int64_t seq;      /* odd while the harness writes */
    volatile int64_t base_ns;  /* fake time at anchor */
    volatile int64_t anchor_ns;/* real time at which base was set */
    volatile int64_t divisor;  /* 0: real clock; -1: first millisecond */
};

static const struct record *shared;
static atomic_int loaded;
static _Atomic int64_t last_us;

#ifdef __APPLE__
#define REAL(name) name
#else
static int (*real_clock_gettime)(clockid_t, struct timespec *);
#define REAL(name) real_##name
#endif

static void load(void) {
    if (atomic_load(&loaded)) return;
#ifndef __APPLE__
    real_clock_gettime = dlsym(RTLD_NEXT, "clock_gettime");
#endif
    const char *path = getenv("WPRS_CLOCK_FILE");
    if (path && *path) {
        int fd = open(path, O_RDONLY);
        if (fd >= 0) {
            void *map = mmap(NULL, sizeof(struct record), PROT_READ, MAP_SHARED, fd, 0);
            close(fd);
            if (map != MAP_FAILED) shared = map;
        }
    }
    atomic_store(&loaded, 1);
}

static int64_t real_ns(void) {
    struct timespec ts;
    REAL(clock_gettime)(CLOCK_REALTIME, &ts);
    return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

/* Fake wall-clock time in nanoseconds, or -1 for the real clock. */
static int64_t fake_ns(void) {
    load();
    if (!shared) return -1;
    int64_t seq, base, anchor, divisor;
    do {
        seq = shared->seq;
        atomic_thread_fence(memory_order_acquire);
        base = shared->base_ns;
        anchor = shared->anchor_ns;
        divisor = shared->divisor;
        atomic_thread_fence(memory_order_acquire);
    } while ((seq & 1) || seq != shared->seq);
    if (divisor == 0) return -1;
    int64_t us = base / 1000;
    if (divisor > 0) {
        int64_t now = real_ns();
        if (now > anchor) us += (now - anchor) / divisor / 1000;
    }
    int64_t prev = atomic_load(&last_us);
    for (;;) {
        int64_t next = us > prev ? us : prev + 1;
        if (divisor < 0 && next > us + 999) return (us + 999) * 1000;
        if (atomic_compare_exchange_weak(&last_us, &prev, next)) { us = next; break; }
    }
    return us * 1000;
}

static int is_realtime(clockid_t id) {
    return id == CLOCK_REALTIME
#ifdef CLOCK_REALTIME_COARSE
        || id == CLOCK_REALTIME_COARSE
#endif
        ;
}

#ifdef __APPLE__
#define WRAP(name) wprs_##name
#else
#define WRAP(name) name
#endif

time_t WRAP(time)(time_t *out) {
    int64_t ns = fake_ns();
    time_t t;
    if (ns < 0) {
        struct timespec ts;
        REAL(clock_gettime)(CLOCK_REALTIME, &ts);
        t = ts.tv_sec;
    } else {
        t = (time_t)(ns / 1000000000);
    }
    if (out) *out = t;
    return t;
}

int WRAP(gettimeofday)(struct timeval *tv, void *tz) {
    int64_t ns = fake_ns();
    if (ns < 0) ns = real_ns();
    if (tv) {
        tv->tv_sec = (time_t)(ns / 1000000000);
        tv->tv_usec = (suseconds_t)((ns / 1000) % 1000000);
    }
    (void)tz;
    return 0;
}

int WRAP(clock_gettime)(clockid_t id, struct timespec *ts) {
    if (!is_realtime(id)) return REAL(clock_gettime)(id, ts);
    int64_t ns = fake_ns();
    if (ns < 0) return REAL(clock_gettime)(id, ts);
    ts->tv_sec = (time_t)(ns / 1000000000);
    ts->tv_nsec = (long)(ns % 1000000000);
    return 0;
}

#ifdef __APPLE__
uint64_t wprs_clock_gettime_nsec_np(clockid_t id) {
    if (!is_realtime(id)) return clock_gettime_nsec_np(id);
    int64_t ns = fake_ns();
    return ns < 0 ? clock_gettime_nsec_np(id) : (uint64_t)ns;
}

#define INTERPOSE(replacement, original) \
    __attribute__((used)) static struct { const void *r; const void *o; } \
    interpose_##original __attribute__((section("__DATA,__interpose"))) = \
    { (const void *)(unsigned long)&replacement, (const void *)(unsigned long)&original };
INTERPOSE(wprs_time, time)
INTERPOSE(wprs_gettimeofday, gettimeofday)
INTERPOSE(wprs_clock_gettime, clock_gettime)
INTERPOSE(wprs_clock_gettime_nsec_np, clock_gettime_nsec_np)
#endif

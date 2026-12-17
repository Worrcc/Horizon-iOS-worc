#!/usr/bin/env bash
# Type-checks the game for iOS (aarch64-apple-ios) on any host, Linux included.
# `cargo check` never links, so a few stub headers stand in for the iOS SDK where
# C build scripts (ring) want one. On a Mac with Xcode the real SDK is used.
#
#   ios/scripts/check-ios.sh [extra cargo args]
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
target="${HORIZON_IOS_TARGET:-aarch64-apple-ios}"
rustup target add "$target" >/dev/null
if ! command -v xcrun >/dev/null 2>&1; then
    # Stubs for the C dependencies' headers (declarations only: cargo check
    # never links). libmimalloc-sys pulls in <wchar.h> and the POSIX/Apple
    # headers below from its public header and prim code (third_party/
    # libmimalloc-sys/c_src/mimalloc/v3); wasmtime's C helpers (the `mods`
    # feature) want <stdlib.h>, and ring wants <string.h>. On a Mac the real
    # SDK provides all of these.
    stub="${CARGO_TARGET_DIR:-$root/target}/ios-stub-sdk"
    mkdir -p "$stub/usr/include/sys" "$stub/usr/include/mach"
    cat > "$stub/usr/include/TargetConditionals.h" <<'H'
#pragma once
#define TARGET_OS_MAC 1
#define TARGET_OS_IPHONE 1
#define TARGET_OS_IOS 1
#define TARGET_OS_OSX 0
#define TARGET_OS_SIMULATOR 0
#define TARGET_OS_WATCH 0
#define TARGET_OS_TV 0
#define TARGET_OS_VISION 0
#define TARGET_OS_MACCATALYST 0
#define TARGET_OS_EMBEDDED 1
H
    printf '#pragma once\n#define assert(x) ((void)0)\n' > "$stub/usr/include/assert.h"
    # wasmtime's C helpers (the `mods` feature); the rest is what mimalloc's
    # sources call without declaring (getenv, strtol, free, realpath from
    # alloc-posix.c/options.c, arc4random_buf from prim/unix/prim.c).
    cat > "$stub/usr/include/stdlib.h" <<'H'
#pragma once
#include <stddef.h>
void abort(void);
void free(void *);
char *getenv(const char *);
long strtol(const char *, char **, int);
char *realpath(const char *, char *);
void arc4random_buf(void *, size_t);
H
    printf '#pragma once\n#include <stddef.h>\nvoid *memcpy(void*,const void*,size_t);\nvoid *memset(void*,int,size_t);\nint memcmp(const void*,const void*,size_t);\nvoid *memmove(void*,const void*,size_t);\nsize_t strlen(const char*);\n' > "$stub/usr/include/string.h"
    # mimalloc's public header includes <wchar.h> unconditionally
    # (mimalloc.h:539, for mi_wcsdup/mi_wdupenv_s); clang's <stddef.h> already
    # defines wchar_t, so that include is all the stub needs.
    printf '#pragma once\n#include <stddef.h>\n' > "$stub/usr/include/wchar.h"
    # mimalloc's prim code (static.c -> mimalloc.h/internal.h ->
    # prim/prim.c -> prim/osx/prim.c -> prim/unix/prim.c) needs the POSIX
    # headers and one Apple framework header below. AvailabilityMacros.h with
    # MAC_OS_X_VERSION_MIN_REQUIRED >= 1070 keeps the arc4random_buf branch
    # and avoids <sys/stat.h> needs beyond this.
    printf '#pragma once\n' > "$stub/usr/include/features.h"
    printf '#pragma once\n#define MAC_OS_X_VERSION_10_7 1070\n#define MAC_OS_X_VERSION_MIN_REQUIRED 1070\n' > "$stub/usr/include/AvailabilityMacros.h"
    cat > "$stub/usr/include/errno.h" <<'H'
#pragma once
#define ENOENT 2
#define EINTR 4
#define EAGAIN 11
#define ENOMEM 12
#define EACCES 13
#define EFAULT 14
#define EBUSY 16
#define EEXIST 17
#define ENOTDIR 20
#define EISDIR 21
#define EINVAL 22
#define ENOSYS 38
#define EOVERFLOW 75
extern int errno;
H
    cat > "$stub/usr/include/time.h" <<'H'
#pragma once
#include <stddef.h>
typedef long time_t;
typedef long clock_t;
struct timespec { time_t tv_sec; long tv_nsec; };
#define CLOCK_REALTIME 0
#define CLOCK_MONOTONIC 6
#define CLOCKS_PER_SEC 1000000
int clock_gettime(int, struct timespec *);
clock_t clock(void);
time_t time(time_t *);
H
    cat > "$stub/usr/include/unistd.h" <<'H'
#pragma once
#include <stddef.h>
typedef long ssize_t;
typedef long off_t;
#define _SC_PAGESIZE 29
#define _SC_PHYS_PAGES 85
#define _PC_PATH_MAX 4
long sysconf(int);
long pathconf(const char *, int);
unsigned int sleep(unsigned int);
int access(const char *, int);
int close(int);
int unlink(const char *);
ssize_t read(int, void *, size_t);
H
    printf '#pragma once\n#define O_RDONLY 0\n#define O_CLOEXEC 0x1000000\nint open(const char *, int, ...);\n' > "$stub/usr/include/fcntl.h"
    cat > "$stub/usr/include/stdio.h" <<'H'
#pragma once
#include <stddef.h>
#include <stdarg.h>
typedef struct __sFILE FILE;
extern FILE *stdin;
extern FILE *stdout;
extern FILE *stderr;
int fputs(const char *, FILE *);
int fprintf(FILE *, const char *, ...);
int printf(const char *, ...);
int puts(const char *);
int snprintf(char *, size_t, const char *, ...);
int vsnprintf(char *, size_t, const char *, va_list);
H
    cat > "$stub/usr/include/pthread.h" <<'H'
#pragma once
#include <stddef.h>
typedef unsigned long pthread_t;
typedef unsigned int pthread_key_t;
typedef struct { long __opaque[8]; } pthread_mutex_t;
typedef struct { long __opaque[8]; } pthread_mutexattr_t;
#define PTHREAD_MUTEX_INITIALIZER { { 0 } }
int pthread_mutex_lock(pthread_mutex_t *);
int pthread_mutex_trylock(pthread_mutex_t *);
int pthread_mutex_unlock(pthread_mutex_t *);
int pthread_mutex_init(pthread_mutex_t *, const pthread_mutexattr_t *);
int pthread_mutex_destroy(pthread_mutex_t *);
int pthread_key_create(pthread_key_t *, void (*)(void *));
int pthread_key_delete(pthread_key_t);
void *pthread_getspecific(pthread_key_t);
int pthread_setspecific(pthread_key_t, const void *);
pthread_t pthread_self(void);
H
    cat > "$stub/usr/include/sys/types.h" <<'H'
#pragma once
#include <stddef.h>
typedef long ssize_t;
typedef long off_t;
typedef unsigned int mode_t;
H
    printf '#pragma once\n#include <sys/types.h>\n' > "$stub/usr/include/sys/stat.h"
    cat > "$stub/usr/include/sys/mman.h" <<'H'
#pragma once
#include <stddef.h>
#include <sys/types.h>
#define PROT_NONE 0x0
#define PROT_READ 0x1
#define PROT_WRITE 0x2
#define PROT_EXEC 0x4
#define MAP_FAILED ((void *)-1)
#define MAP_PRIVATE 0x2
#define MAP_FIXED 0x10
#define MAP_ANONYMOUS 0x1000
#define MAP_ANON MAP_ANONYMOUS
#define MAP_NORESERVE 0x4000
#define MADV_NORMAL 0
#define MADV_RANDOM 1
#define MADV_SEQUENTIAL 2
#define MADV_WILLNEED 3
#define MADV_DONTNEED 4
#define MADV_FREE 8
void *mmap(void *, size_t, int, int, int, off_t);
int munmap(void *, size_t);
int mprotect(void *, size_t, int);
int madvise(void *, size_t, int);
H
    cat > "$stub/usr/include/sys/resource.h" <<'H'
#pragma once
#include <stddef.h>
struct timeval { long tv_sec; long tv_usec; };
struct rusage {
  struct timeval ru_utime;
  struct timeval ru_stime;
  long ru_maxrss;
  long ru_ixrss;
  long ru_idrss;
  long ru_isrss;
  long ru_minflt;
  long ru_majflt;
  long ru_nswap;
  long ru_inblock;
  long ru_oublock;
  long ru_msgsnd;
  long ru_msgrcv;
  long ru_nsignals;
  long ru_nvcsw;
  long ru_nivcsw;
};
#define RUSAGE_SELF 0
int getrusage(int, struct rusage *);
H
    printf '#pragma once\n#include <stddef.h>\nint sysctlbyname(const char *, void *, size_t *, void *, size_t);\n' > "$stub/usr/include/sys/sysctl.h"
    cat > "$stub/usr/include/mach/mach.h" <<'H'
#pragma once
#include <stddef.h>
#include <stdint.h>
typedef unsigned int mach_port_t;
typedef unsigned int mach_msg_type_number_t;
typedef int kern_return_t;
typedef int *task_info_t;
typedef uint32_t natural_t;
typedef natural_t *integer_t;
#define KERN_SUCCESS 0
#define MACH_TASK_BASIC_INFO 20
#define MACH_TASK_BASIC_INFO_COUNT ((mach_msg_type_number_t)(sizeof(struct mach_task_basic_info) / sizeof(natural_t)))
struct mach_task_basic_info {
  uint64_t virtual_size;
  uint64_t resident_size;
  uint64_t resident_size_max;
  struct { int tv_sec; int tv_usec; } user_time;
  struct { int tv_sec; int tv_usec; } system_time;
  int policy;
  int suspend_count;
};
mach_port_t mach_task_self(void);
kern_return_t task_info(mach_port_t, int, task_info_t, mach_msg_type_number_t *);
H
    export SDKROOT="$stub"
    triple="${target//-/_}"
    export "CC_${triple}=clang"
    export "CFLAGS_${triple}=--target=arm64-apple-ios15.0 -ffreestanding"
fi
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-15.0}"
cd "$root"
exec cargo check --target "$target" -p horizon-client --bins --lib --features mods "$@"

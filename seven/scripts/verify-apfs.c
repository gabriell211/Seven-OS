// SPDX-License-Identifier: MIT
// Preserve attributes that BusyBox cp can omit, then compare the remounted tree.
#define _GNU_SOURCE
#include <errno.h>
#include <ftw.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/xattr.h>
#include <unistd.h>

static int writing;
static unsigned long entries;

static void fail(const char *file, const char *what)
{
    fprintf(stderr, "[Seven APFS] %s: %s\n", file, what);
    exit(1);
}

static void attributes(const char *src, const char *dst)
{
    char names[65536], data[65536], value[65536];
    ssize_t size = llistxattr(src, names, sizeof(names));
    if (size < 0) fail(src, strerror(errno));
    for (const char *key = names; key < names + size; key += strlen(key) + 1) {
        ssize_t len = lgetxattr(src, key, data, sizeof(data));
        if (len < 0) fail(src, strerror(errno));
        if (writing) {
            if (lsetxattr(dst, key, data, len, 0) < 0) fail(dst, key);
        } else if (lgetxattr(dst, key, value, sizeof(value)) != len || memcmp(data, value, len)) {
            fail(dst, key);
        }
    }
}

static void compare_file(const char *src, const char *dst)
{
    static unsigned char a[131072], b[131072];
    FILE *in = fopen(src, "rb"), *out = fopen(dst, "rb");
    if (!in || !out) fail(src, strerror(errno));
    for (;;) {
        size_t len = fread(a, 1, sizeof(a), in);
        if (len != fread(b, 1, sizeof(b), out) || memcmp(a, b, len)) fail(src, "content mismatch");
        if (len < sizeof(a)) break;
    }
    if (ferror(in) || ferror(out)) fail(src, "read error");
    fclose(in);
    fclose(out);
}

static int visit(const char *src, const struct stat *info, int type, struct FTW *entry)
{
    (void)entry;
    struct stat target;
    char dst[PATH_MAX], a[PATH_MAX], b[PATH_MAX];
    if (type == FTW_NS || type == FTW_DNR) fail(src, "cannot read source");
    if (snprintf(dst, sizeof(dst), "/dst%s", src + 4) >= (int)sizeof(dst)) fail(src, "path too long");
    if (lstat(dst, &target) || ((target.st_mode ^ info->st_mode) & (S_ISLNK(info->st_mode) ? S_IFMT : (S_IFMT | 07777))) ||
        target.st_uid != info->st_uid ||
        target.st_gid != info->st_gid || target.st_rdev != info->st_rdev) fail(src, "metadata mismatch");
    attributes(src, dst);
    if (writing) return 0;
    if (S_ISREG(info->st_mode)) {
        if (target.st_size != info->st_size) fail(src, "size mismatch");
        compare_file(src, dst);
    } else if (S_ISLNK(info->st_mode)) {
        ssize_t len = readlink(src, a, sizeof(a));
        if (len < 0 || len != readlink(dst, b, sizeof(b)) || memcmp(a, b, len)) fail(src, "link mismatch");
    }
    ++entries;
    return 0;
}

int main(int argc, char **argv)
{
    if (argc != 2) return 2;
    writing = !strcmp(argv[1], "--attributes");
    if (!writing && strcmp(argv[1], "--verify")) return 2;
    if (nftw("/src", visit, 32, FTW_PHYS | FTW_MOUNT)) fail("/src", strerror(errno));
    if (!writing) printf("[Seven APFS] Verified %lu entries\n", entries);
    return 0;
}

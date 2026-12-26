#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <libgen.h>
#include <limits.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

struct bn_case { const char *path; const char *want; };

/* basename() may modify its argument, so hand it a private copy every time. */
static void check_one(const char *path, const char *want)
{
    char *copy = path ? strdup(path) : NULL;
    assert(!path || copy);

    errno = 0;
    char *got = basename(copy);
    assert(got);
    assert(strcmp(got, want) == 0);
    assert(errno == 0);            /* purely lexical: it never reports failure */
    free(copy);
}

static void check_table(const struct bn_case *t)
{
    for (; t->want; t++)
        check_one(t->path, t->want);
}

/* The SUSv2 table from the manual page, plus NULL and the empty string. */
static void test_susv2_table(void)
{
    static const struct bn_case t[] = {
        { "/usr/lib", "lib" }, { "/usr/", "usr" }, { "usr", "usr" },
        { "/", "/" }, { ".", "." }, { "..", ".." },
        { "", "." }, { NULL, "." },
        { NULL, NULL }
    };
    check_table(t);
}

static void test_null_and_empty(void)
{
    errno = 0;
    char *r = basename(NULL);
    assert(r && strcmp(r, ".") == 0);
    assert(errno == 0);

    /* an empty string is reported as ".", and is not written to */
    char empty[4] = { '\0', 'x', 'y', 'z' };
    assert(strcmp(basename(empty), ".") == 0);
    assert(empty[0] == '\0' && empty[1] == 'x');

    /* a pre-existing errno is neither cleared nor replaced */
    errno = ENAMETOOLONG;
    assert(strcmp(basename(NULL), ".") == 0);
    assert(errno == ENAMETOOLONG);
    errno = 0;

    for (int i = 0; i < 4; i++)
        assert(strcmp(basename(NULL), ".") == 0);

    /* a saved copy survives later calls that may reuse static storage */
    char saved[8];
    strcpy(saved, basename(NULL));
    char path[] = "/a/b";
    assert(strcmp(basename(path), "b") == 0);
    assert(strcmp(saved, ".") == 0);
}

/* Paths made only of slashes collapse to "/", however many there are. */
static void test_slash_only(void)
{
    char buf[130];
    for (size_t n = 1; n <= 128; n++) {
        memset(buf, '/', n);
        buf[n] = '\0';
        assert(strcmp(basename(buf), "/") == 0);
    }
}

static void test_trailing_slashes(void)
{
    static const char *prefix[] = { "", "/", "//", "///", "dir/", "/dir//", "./", "../" };
    char path[128];
    for (size_t i = 0; i < sizeof prefix / sizeof prefix[0]; i++)
        for (int n = 0; n <= 16; n++) {
            int len = snprintf(path, sizeof path, "%sleaf%.*s",
                               prefix[i], n, "////////////////");
            assert(len > 0 && (size_t)len < sizeof path);
            assert(strcmp(basename(path), "leaf") == 0);
        }
}

static void test_dot_components(void)
{
    static const struct bn_case t[] = {
        { ".", "." }, { "..", ".." }, { "...", "..." }, { "....", "...." },
        { ".hidden", ".hidden" }, { "/.hidden", ".hidden" }, { "a/.hidden", ".hidden" },
        { "a/.", "." }, { "a/..", ".." }, { "/.", "." }, { "/..", ".." },
        { "./", "." }, { "../", ".." }, { ".//", "." }, { "..///", ".." },
        { "foo/./", "." }, { "foo/../", ".." }, { "x/./y", "y" }, { "x/../y", "y" },
        { "./x", "x" }, { "../x", "x" }, { "/./x", "x" }, { "a/...", "..." },
        { "//a//", "a" }, { "a//b", "b" }, { "///a", "a" }, { "a///b///", "b" },
        { NULL, NULL }
    };
    check_table(t);
}

/* Only '/' separates components; every other byte is an ordinary character. */
static void test_unusual_bytes(void)
{
    static const struct bn_case t[] = {
        { " ", " " }, { "  /  ", "  " }, { "a b/c d", "c d" }, { "/// ///", " " },
        { "\t/\n", "\n" }, { "x/\ry", "\ry" }, { "a/b c/", "b c" },
        { "a\\b", "a\\b" }, { "C:\\dir\\file", "C:\\dir\\file" },
        { "-", "-" }, { "--help", "--help" }, { "-/x", "x" },
        { "~/*", "*" }, { "/tmp/$VAR", "$VAR" }, { "quote'\"/name\"'", "name\"'" },
        { "\xff/\xc3\xa9", "\xc3\xa9" }, { "\x01\x02/\x7f", "\x7f" },
        { NULL, NULL }
    };
    check_table(t);
}

static void test_embedded_nul(void)
{
    char buf[32];
    memset(buf, 'Z', sizeof buf);
    memcpy(buf, "dir/sub", 8);          /* includes the terminator */
    memcpy(buf + 8, "/more", 6);        /* hidden behind the NUL */
    assert(strcmp(basename(buf), "sub") == 0);
    assert(memcmp(buf + 8, "/more\0", 6) == 0);
    for (size_t i = 14; i < sizeof buf; i++)
        assert(buf[i] == 'Z');

    char first_nul[4] = { '\0', 'a', 'b', 'c' };
    assert(strcmp(basename(first_nul), ".") == 0);
    assert(first_nul[1] == 'a');
}

/* Nothing outside the string (before it or past its NUL) may be touched. */
static void test_canary_bytes(void)
{
    unsigned char buf[64];
    memset(buf, 0xAA, sizeof buf);
    const char *path = "dir/leaf///";
    size_t off = 8, len = strlen(path) + 1;
    memcpy(buf + off, path, len);

    assert(strcmp(basename((char *)buf + off), "leaf") == 0);
    assert(memcmp(buf + off, "dir/leaf", 8) == 0);   /* prefix intact */
    for (size_t i = 0; i < off; i++)
        assert(buf[i] == 0xAA);
    for (size_t i = off + len; i < sizeof buf; i++)
        assert(buf[i] == 0xAA);
}

static void test_long_paths(void)
{
    /* exact PATH_MAX neighbourhood */
    for (int delta = -1; delta <= 1; delta++) {
        size_t total = (size_t)(PATH_MAX + delta);
        char *p = malloc(total + 1);
        assert(p);
        memset(p, 'a', total - 5);
        memcpy(p + total - 5, "/leaf", 6);
        assert(strlen(p) == total);
        errno = 0;
        assert(strcmp(basename(p), "leaf") == 0);
        assert(errno == 0);            /* no ENAMETOOLONG: no path resolution */
        free(p);
    }

    /* far longer than PATH_MAX, then with a long run of trailing slashes */
    size_t cap = 4 * (size_t)PATH_MAX + 512;
    char *path = malloc(cap);
    assert(path);
    size_t len = 0;
    while (len < 3 * (size_t)PATH_MAX) {
        memcpy(path + len, "dir/", 4);
        len += 4;
    }
    memcpy(path + len, "leaf", 5);
    len += 4;                          /* index of the terminator */
    assert(strcmp(basename(path), "leaf") == 0);
    assert(strlen(path) == len);
    memset(path + len, '/', 256);
    path[len + 256] = '\0';
    assert(strcmp(basename(path), "leaf") == 0);
    free(path);

    /* one component far larger than NAME_MAX: no truncation */
    size_t n = 8 * (size_t)NAME_MAX;
    char *comp = malloc(n + 1);
    assert(comp);
    memset(comp, 'x', n);
    comp[n] = '\0';
    char *got = basename(comp);
    assert(strlen(got) == n && strcmp(got, comp) == 0);
    free(comp);
}

static void test_result_lifetime(void)
{
    char *buf = strdup("/one/two/");
    assert(buf);
    char *first = strdup(basename(buf));   /* copy before the buffer dies */
    assert(first && strcmp(first, "two") == 0);
    free(buf);
    assert(strcmp(first, "two") == 0);

    /* later calls may clobber static storage: keep copies, not pointers */
    char b1[] = "/a/first", b2[] = "/b/second";
    char *s1 = strdup(basename(b1));
    char *s2 = strdup(basename(b2));
    assert(s1 && s2);
    assert(strcmp(s1, "first") == 0);
    assert(strcmp(s2, "second") == 0);
    free(s1); free(s2); free(first);
}

/* Results never contain a separator (except "/"), so a second pass is a no-op. */
static void test_idempotent(void)
{
    static const char *paths[] = { "/a/b/c", "a/b///", "/", "//", ".", "..", "", "x", "/usr/" };
    for (size_t i = 0; i < sizeof paths / sizeof paths[0]; i++) {
        char *copy = strdup(paths[i]);
        assert(copy);
        char *first = strdup(basename(copy));
        assert(first);
        free(copy);
        char *again = strdup(first);
        assert(again);
        assert(strcmp(basename(again), first) == 0);
        free(again); free(first);
    }
}

static void *basename_worker(void *arg)
{
    int id = *(int *)arg;
    char path[128], want[32];
    for (int i = 0; i < 5000; i++) {
        snprintf(path, sizeof path, "/t%d/d%04d/f%04d///", id, i, i);
        snprintf(want, sizeof want, "f%04d", i);
        assert(strcmp(basename(path), want) == 0);
    }
    return NULL;
}

static void test_thread_safety(void)
{
    pthread_t th[8];
    int ids[8];
    for (int i = 0; i < 8; i++) {
        ids[i] = i;
        assert(pthread_create(&th[i], NULL, basename_worker, &ids[i]) == 0);
    }
    for (int i = 0; i < 8; i++)
        assert(pthread_join(th[i], NULL) == 0);
}

void basename_libc_test(void)
{
    test_susv2_table();
    test_null_and_empty();
    test_slash_only();
    test_trailing_slashes();
    test_dot_components();
    test_unusual_bytes();
    test_embedded_nul();
    test_canary_bytes();
    test_long_paths();
    test_result_lifetime();
    test_idempotent();
    test_thread_safety();
}
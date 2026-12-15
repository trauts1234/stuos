#include <err.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <stdlib.h>

// void warn (const char *__format, ...);
// void vwarn (const char *__format, va_list);

// void warnx (const char *__format, ...);
// void vwarnx (const char *__format, va_list);

void err (int __status, const char *__format, ...) {
    va_list args;
    va_start(args, __format);
    verr(__status, __format, args);
    //no va_end since exit() is called
}
void verr (int __status, const char *__format, va_list args) {
    const char *e = strerror(errno);
    fprintf(stderr, "err() called: ");
    vfprintf(stderr, __format, args);
    fprintf(stderr, ": %s\n", e);
    exit(__status);
}
void errx (int __status, const char *__format, ...) {
    va_list args;
    va_start(args, __format);
    verrx(__status, __format, args);
    //no va_end since exit() is called
}
void verrx (int __status, const char *__format, va_list args){
    fprintf(stderr, "err() called: ");
    vfprintf(stderr, __format, args);
    exit(__status);
}
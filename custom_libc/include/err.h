#ifndef ERR_H
#define ERR_H
#include <stdarg.h>

/* Print "program: ", FORMAT, ": ", the standard error string for errno,
   and a newline, on stderr.  */
extern void warn (const char *__format, ...);
extern void vwarn (const char *__format, va_list);

/* Likewise, but without ": " and the standard error string.  */
extern void warnx (const char *__format, ...);
extern void vwarnx (const char *__format, va_list);

/* Likewise, and then exit with STATUS.  */
extern void err (int __status, const char *__format, ...);
extern void verr (int __status, const char *__format, va_list);
extern void errx (int __status, const char *__format, ...);
extern void verrx (int __status, const char *, va_list);

#endif
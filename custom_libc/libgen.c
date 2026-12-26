#include <string.h>

char *basename(char *path)
{
    char *p;

    if (path == NULL || *path == '\0')
        return ".";

    /* Remove trailing slashes. */
    p = path + strlen(path) - 1;
    while (p > path && *p == '/')
        *p-- = '\0';

    /* Special case: path consists entirely of slashes. */
    if (*p == '/')
        return "/";

    /* Find the character following the last slash. */
    while (p >= path && *p != '/')
        p--;

    return p + 1;
}
#include <ctype.h>
#include <stddef.h>
#include <stdint.h>
#include <strings.h>


int strcasecmp(const char *s1, const char *s2) {
    return strncasecmp(s1, s2, SIZE_MAX);
}

int strncasecmp(const char *s1, const char *s2, size_t n) {
    if(n == 0) return 0;
    unsigned char c1, c2;

    // Walk through both strings simultaneously
    while (*s1 && *s2 && n > 0) {
        c1 = (unsigned char)*s1;
        c2 = (unsigned char)*s2;

        // Convert to lower case for comparison
        c1 = (unsigned char)tolower(c1);
        c2 = (unsigned char)tolower(c2);

        if (c1 != c2)
            return (int)c1 - (int)c2;

        ++s1;
        ++s2;
        n--;
    }

    c1 = (unsigned char)*s1;
    c2 = (unsigned char)*s2;
    c1 = (unsigned char)tolower(c1);
    c2 = (unsigned char)tolower(c2);

    return (int)c1 - (int)c2;
}
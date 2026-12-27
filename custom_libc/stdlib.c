#include "stdlib.h"
#include "uapi/stddef.h"
#include "uapi/syscalls.h"
#include "stdio.h"
#include "unistd.h"
#include <assert.h>
#include <string.h>
#include "signal.h"

void exit(int status) {
    struct ExitSyscallData data = {
        .exit_code = status
    };
    do_syscall(&data, EXIT_SYSCALL);
    while(1) {printf("ERROR: exit() returned somehow!\n");}
}
void abort() {
    sigset_t set;
    sigemptyset(&set);
    sigaddset(&set, SIGABRT);
    pthread_sigmask(SIG_UNBLOCK, &set, NULL);
    raise(SIGABRT);

    //signal handler handled the ABRT :(
    pthread_sigmask(SIG_UNBLOCK, &set, NULL);
    struct sigaction act = {
        .sa_handler = SIG_DFL
    };
    sigaction(SIGABRT, &act, NULL);
    raise(SIGABRT);
}

void *calloc(size_t nmemb, size_t size) {
    void *region = malloc(nmemb * size);
    if(region == 0) return 0;
    memset(region, 0, nmemb * size);
    return region;
}

int atoi(const char *nptr) {
    return strtol(nptr, NULL, 10);
}
double atof(const char *nptr) {
    return strtod(nptr, NULL);
}

int abs(int j) {
    return (j<0) ? -j : j;
}
long int labs(long int j){
    return (j<0l) ? -j : j;
}
long long int llabs(long long int j){
    return (j<0ll) ? -j : j;
}

char *getenv(const char *name) {
    size_t len;
    char **env;

    assert(name != NULL && strchr(name, '=') == NULL);

    len = strlen(name);

    for (env = environ; env != NULL && *env != NULL; env++) {
        if (strncmp(*env, name, len) == 0 && (*env)[len] == '=') {
            return *env + len + 1;
        }
    }

    return NULL;
}


//lifted from musl
void *bsearch(const void *key, const void *base, size_t nel, size_t width, int (*cmp)(const void *, const void *))
{
	void *try;
	int sign;
	while (nel > 0) {
		try = (char *)base + width*(nel/2);
		sign = cmp(key, try);
		if (sign < 0) {
			nel /= 2;
		} else if (sign > 0) {
			base = (char *)try + width;
			nel -= nel/2+1;
		} else {
			return try;
		}
	}
	return NULL;
}
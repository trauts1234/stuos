#ifndef UAPI_SIGNAL_H
#define UAPI_SIGNAL_H

#include "types.h"
#include "stdint.h"

#define SIG_BLOCK 0
#define SIG_UNBLOCK 1
#define SIG_SETMASK 2

#define SIGINT 0
#define SIGKILL 1
#define	SIGABRT 6
#define SIGSTOP 19

typedef uint32_t sigset_t;
typedef int sig_atomic_t;
typedef void (*sighandler_t)(int);

struct sigaction {
    //what to do at a signal - can be SIG_DFL or SIG_IGN
    //
    // this field is only used if SA_SIGINFO is NOT specified
    sighandler_t sa_handler;
    //mutually exclusive with handler
    //
    // this field is only used if SA_SIGINFO is specified
    // void     (*sigaction)(int, siginfo_t *, void *);
    sigset_t   sa_mask;
    int        sa_flags;
    //following is obsolete
    // void     (*restorer)(void);
};

#endif
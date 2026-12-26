#ifndef UAPI_SIGNAL_H
#define UAPI_SIGNAL_H

#include "types.h"
#include "stdint.h"

#define SIG_BLOCK 0
#define SIG_UNBLOCK 1
#define SIG_SETMASK 2

#define	SIGINT		2	/* Interactive attention signal.  */
#define	SIGABRT		6	/* Abnormal termination.  */
#define	SIGTERM		15	/* Termination request.  */
#define	SIGHUP		1	/* Hangup.  */
#define	SIGQUIT		3	/* Quit.  */
#define	SIGKILL		9	/* Killed.  */
#define SIGSTOP		19	/* Stop, unblockable.  */

// #define SIGTSTP		20	/* Keyboard stop.  */
// #define SIGCONT		18	/* Continue.  */
// #define SIGCHLD		17	/* Child terminated or stopped.  */
// #define SIGTTIN		21	/* Background read from control terminal.  */
// #define SIGTTOU		22	/* Background write to control terminal.  */
// #define SIGPOLL		29	/* Pollable event occurred (System V).  */
// #define SIGXFSZ		25	/* File size limit exceeded.  */
// #define SIGXCPU		24	/* CPU time limit exceeded.  */
// #define SIGVTALRM	26	/* Virtual timer expired.  */
// #define SIGPROF		27	/* Profiling timer expired.  */
#define SIGUSR1		10	/* User-defined signal 1.  */
// #define SIGUSR2		12	/* User-defined signal 2.  */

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
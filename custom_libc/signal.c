#include "signal.h"
#include "uapi/syscalls.h"
#include "stdint.h"
#include "unistd.h"

int sigfillset(sigset_t *set) {
    *set = UINT32_MAX;
    return 0;
}

int sigaddset(sigset_t *set, int signum) {
    *set |= 1 << signum;
    return 0;
}

int sigemptyset(sigset_t *set) {
    *set = 0;
    return 0;
}

int sigprocmask(int how, const sigset_t *set, sigset_t *oldset) {
    return pthread_sigmask(how, set, oldset);
}

int pthread_sigmask(int how, const sigset_t *set, sigset_t *oldset) {
    struct SigMaskData data = {
        .how=how,
        .set = set,
    };
    do_syscall(&data, SIGMASK_SYSCALL);
    if(oldset) *oldset = data.oldset;
    return 0;
}

void __signal_do_nothing(int _) {
}

void sigreturn(unsigned long) {
    do_syscall(NULL, SIGRETURN_SYSCALL);
}

static void signal_trampoline(void (*handler)(int), int signal) {
    handler(signal);
    sigreturn(0);
}

sighandler_t signal(int signum, sighandler_t handler) {
    struct sigaction action = {
        .sa_handler = handler,
        .sa_flags = 0,//this is wrong, but signal() as a function is just wrong in general
    };
    struct sigaction old_action;

    sigemptyset(&action.sa_mask);
    sigaction(signum, &action, &old_action);

    return old_action.sa_handler;
}

int sigaction(int signum, const struct sigaction *act, struct sigaction *oldact) {
    struct SigActionData data = {
        .trampoline = signal_trampoline,
        .signal_number = signum,
        .handler = act
    };
    do_syscall(&data, SIGACTION_SYSCALL);
    if(oldact) *oldact = data.old_handler;
    return 0;
}

int raise(int sig) {
    //only works on single threaded programs.
    //try pthread_kill(pthread_self(), sig);
    return kill(getpid(), sig);
}

int kill(pid_t pid, int sig) {
    struct KillData data = {
        .pid=pid,
        .sig=sig
    };
    do_syscall(&data, KILL_SYSCALL);
    return 0;
}
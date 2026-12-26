#ifndef SIGNAL_H
#define SIGNAL_H

#include "uapi/signal.h"

void __signal_do_nothing(int _);
#define SIG_IGN __signal_do_nothing
#define SIG_DFL 0

int sigfillset(sigset_t *set);
int sigaddset(sigset_t *set, int signum);
int sigemptyset(sigset_t *set);

int sigprocmask(int how, const sigset_t *set, sigset_t *oldset);
int pthread_sigmask(int how, const sigset_t *set, sigset_t *oldset);

__attribute__((noreturn))
void sigreturn(unsigned long __unused);
int sigaction(int signum, const struct sigaction *act, struct sigaction *oldact);
sighandler_t signal(int signum, sighandler_t handler);
int raise(int sig);

int kill(pid_t pid, int sig);

#endif
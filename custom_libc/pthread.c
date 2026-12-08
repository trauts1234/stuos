#include <pthread.h>
#include <uapi/syscalls.h>
#include <assert.h>
#include <stdio.h>

__attribute__((noreturn))
void pthread_exit(void *retval) {
    struct PThreadExitData data = {
        .return_value = retval
    };
    do_syscall(&data, PTHREAD_EXIT_SYSCALL);
}

__attribute__((noreturn))
static void pthread_wrapper(PThreadStartRoutine start_routine, void* arg) {
    void* result = start_routine(arg);
    pthread_exit(result);
}

int pthread_create(pthread_t *thread, const pthread_attr_t *attr, void *(*start_routine) (void *), void *arg) {
    //call start pthread function
    assert(attr == NULL);
    struct PThreadCreateData data = {
        .pthread_wrapper = pthread_wrapper,
        .start_routine = start_routine,
        .arg = arg
    };
    do_syscall(&data, PTHREAD_CREATE_SYSCALL);
    *thread = data.tid_out;
    return 0;
}

int pthread_join(pthread_t thread, void **retval) {
    struct PThreadJoinData data = {
        .tid = thread,
        .retval = retval
    };
    do_syscall(&data, PTHREAD_JOIN_SYSCALL);
    return 0;
}
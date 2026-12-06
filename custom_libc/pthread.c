#include <pthread.h>
#include <uapi/syscalls.h>
#include <assert.h>

int pthread_create(pthread_t *thread, const pthread_attr_t *attr, void *(*start_routine) (void *), void *arg) {
    //call start pthread function
    assert(attr == NULL);
    struct PThreadCreateData data = {
        .start_routine = start_routine,
        .arg = arg
    };
    do_syscall(&data, PTHREAD_CREATE_SYSCALL);
    *thread = data.tid_out;
    return 0;
}
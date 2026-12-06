#ifndef PTHREAD_H
#define PTHREAD_H

#include <uapi/pthread.h>

int pthread_create(pthread_t *thread, const pthread_attr_t *attr, void *(*start_routine) (void *), void *arg);

#endif
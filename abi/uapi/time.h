#ifndef UAPI_TIME_H
#define UAPI_TIME_H

typedef long time_t;

struct timespec {
    time_t tv_sec;
    long tv_nsec;
};

#endif
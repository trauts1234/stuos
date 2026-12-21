#ifndef REQUIRED_H
#define REQUIRED_H

#include "uapi/stdint.h"
#include "uapi/stddef.h"
#include "uapi/stdbool.h"

//call this 
void init_memory_allocator();

//the following functions must be provided:
void *memcpy(void *dest, const void *src, size_t n);
void *memset(void *s, int c, size_t n);
int printf(const char* format, ...);
void abort();
void *sbrk(intptr_t increment);

#endif
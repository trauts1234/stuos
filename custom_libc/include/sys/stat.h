#ifndef STAT_H
#define STAT_H

#include "types.h"
#include "uapi/stat.h"

#define S_ISCHR(m)   (((m) & S_IFMT) == S_IFCHR)
#define S_ISDIR(m)   (((m) & S_IFMT) == S_IFDIR)
#define S_ISBLK(m)   (((m) & S_IFMT) == S_IFBLK)
#define S_ISREG(m)   (((m) & S_IFMT) == S_IFREG)
#define S_ISLNK(m)   (0)

mode_t umask(mode_t mask);
int stat(const char *path, struct stat *buf);
int lstat(const char *path, struct stat *buf);

#endif
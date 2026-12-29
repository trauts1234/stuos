#ifndef UAPI_STAT_H
#define UAPI_STAT_H

#include "types.h"
#include "dirent.h"

//the mode_t st_mode; attribute contains a set of permission flags and a file type number:

/* File types.  */
#define S_IFMT  070000 //all file-types or-ed together
#define S_IFCHR 040000  /* Character device */
#define	S_IFDIR	030000	/* Directory.  */
#define	S_IFBLK	020000	/* Block device.  */
#define	S_IFREG	010000	/* Regular file.  */
/* permissions stuff (the numeric values are defined in POSIX, not arbitrary)*/
#define S_ISUID 04000
#define S_ISGID 02000
#define S_ISVTX 01000
//owner
#define S_IRWXU 0700
#define S_IRUSR 0400
#define S_IWUSR 0200
#define S_IXUSR 0100
//group
#define S_IRWXG 070
#define S_IRGRP 040
#define S_IWGRP 020
#define S_IXGRP 010
//others
#define S_IRWXO 070
#define S_IROTH 04
#define S_IWOTH 02
#define S_IXOTH 01

#define S_ISCHR(m)   (((m) & S_IFMT) == S_IFCHR)
#define S_ISDIR(m)   (((m) & S_IFMT) == S_IFDIR)
#define S_ISBLK(m)   (((m) & S_IFMT) == S_IFBLK)
#define S_ISREG(m)   (((m) & S_IFMT) == S_IFREG)
#define S_ISLNK(m)   (0)
#define S_ISSOCK(m)  (0)
#define S_ISFIFO(m)  (0)

//TODO commented values, and how should stat work
struct stat {
    // dev_t     st_dev;     /* ID of device containing file */
    ino_t     st_ino;     /* inode number */
    mode_t    st_mode;    /* file type? */
    // nlink_t   st_nlink;   /* number of hard links */
    uid_t     st_uid;     /* user ID of owner */
    gid_t     st_gid;     /* group ID of owner */
    // dev_t     st_rdev;    /* device ID (if special file) */
    off_t     st_size;    /* total size, in bytes */
    // blksize_t st_blksize; /* blocksize for file system I/O */
    // blkcnt_t  st_blocks;  /* number of 512B blocks allocated */
    // time_t    st_atime;   /* time of last access */
    // time_t    st_mtime;   /* time of last modification */
    // time_t    st_ctime;   /* time of last status change */
};


#endif
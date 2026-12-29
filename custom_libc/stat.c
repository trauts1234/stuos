#include "sys/stat.h"
#include "uapi/fcntl.h"
#include "uapi/syscalls.h"

//TODO:
//when a user calls open(file, mask) or similar, do mask = mask & ~_file_mode_creation_mask
static mode_t _file_mode_creation_mask = 0777;
mode_t umask(mode_t mask) {
    mode_t prev = _file_mode_creation_mask;
    _file_mode_creation_mask = mask & 0777;
    return prev;
}

int stat(const char *path, struct stat *buf) {
    return fstatat(AT_FDCWD, path, buf, 0);
}
int lstat(const char *path, struct stat *buf) {
    //if symlink, stat the link, not the file being linked to
    return fstatat(AT_FDCWD, path, buf, AT_SYMLINK_NOFOLLOW);
}

int fstatat(int dirfd, const char *pathname, struct stat *buf, int flags) {
    //todo handle flags
    struct FStatAtData data = {
        .dirfd = dirfd,
        .path = pathname,
    };
    do_syscall(&data, FSTATAT_SYSCALL);
    *buf = data.result;
    return 0;
}
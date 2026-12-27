#include "nonstandard.h"
#include "stddef.h"
#include "uapi/stdbool.h"
#include "uapi/syscalls.h"
#include "limits.h"
#include "sys/types.h"
#include "stdint.h"
#include "stdlib.h"
#include "stdio.h"
#include "errno.h"
#include "unistd.h"
#include "fcntl.h"
#include <assert.h>
#include <stdarg.h>
#include <string.h>

char **environ = {NULL};

int fork() {
    int pid = -1;
    struct ForkData data = {
        .pid = &pid
    };

    do_syscall(&data, FORK_SYSCALL);
    
    return pid;
}

int vfork() {
    return fork();
}

//cache the gid, as I am root and I don't care about permissions
static gid_t _current_gid = 0;
gid_t getgid(void) {
    return _current_gid;
}
gid_t getegid(void) {
    return _current_gid;
}
int setgid(gid_t gid) {
    _current_gid = gid;
    return 0;
}

static uid_t _current_uid = 0;
uid_t getuid(void) {
    return _current_uid;
}
uid_t geteuid(void) {
    return _current_uid;
}
int setuid(uid_t uid) {
    _current_uid = uid;
    return 0;
}

pid_t getpgrp(void) {
    struct GetPgrpData data;
    do_syscall(&data, GET_PGRP_SYSCALL);

    return data.result;
}

pid_t getpid(void) {
    struct GetPidData data;
    do_syscall(&data, GET_PID_SYSCALL);

    return data.result;
}

int dup2(int fildes, int fildes2) {
    if(fildes2 < 0 || fildes2 > OPEN_MAX) {
        errno = EBADF;
        return -1;
    }
    if(fildes == fildes2) {
        errno = EINVAL;
        return -1;
    }
    //TODO more edge cases to check, like invalid fildes, or fildes==fildes2
    close(fildes2);
    return fcntl(fildes, F_DUPFD, fildes2);
}
int dup(int fildes) {
    //TODO more edge cases to check, like invalid fildes
    return fcntl(fildes, F_DUPFD, 0);
}

ssize_t read(int fd, void *buf, size_t count) {
    if(count == 0) return 0;//special case
    size_t num_bytes_actually_read = 0;
    struct ReadFDData data = {
        .file_descriptor_number = fd,
        .buffer = buf,
        .num_bytes = count,
        .num_bytes_actually_read = &num_bytes_actually_read
    };
    
    do_syscall(&data, READ_FD_SYSCALL);

    return num_bytes_actually_read;
}
ssize_t write(int fd, const void *buf, size_t count) {
    if(count == 0) return 0;//special case
    struct WriteFDData data = {.file_descriptor_number=fd, .buffer=buf, .num_bytes=count};
    do_syscall(&data, WRITE_FD_SYSCALL);
    return data.num_bytes_actually_written;
}
off_t lseek(int fd, off_t offset, int whence) {
    struct LseekFDData data = {
        .file_descriptor_number = fd,
        .offset = offset,
        .whence = whence
    };

    do_syscall(&data, LSEEK_FD_SYSCALL);

    return data.actual_offset;
}
int close(int fd) {
    struct CloseFDData data = {
        .file_descriptor_number = fd,
    };

    do_syscall(&data, CLOSE_FD_SYSCALL);

    if(data.err != 0) {
        errno = data.err;
        return -1;
    }

    return 0;
}

char *getcwd(char *buf, size_t size) {
    struct GetCwdData data =  {
        .buf = buf,
        .size = size
    };
    do_syscall(&data, GET_CWD_SYSCALL);

    return buf;
}

int chdir(const char *path) {
    struct ChdirData data = {
        .path = path,
    };
    do_syscall(&data, CHDIR_SYSCALL);
    return 0;
}

int execve(const char *filename, char *const argv[], char *const envp[]) {
    struct ExecveData data = {
        .filename = filename,
        .argv = argv,
        .envp = envp
    };
    do_syscall(&data, EXECVE_SYSCALL);
    return -1;
}
int execv(const char *path, char *const argv[]) {
    return execve(path, argv, environ);
}
int execvp(const char *file, char *const argv[]) {
    bool found_file_failed_access = false;
    
    if (file == NULL || file[0] == '\0' || argv == NULL) {
        errno = ENOENT;
        return -1;
    }
    
    /* If file contains '/', do not search PATH. */
    if (strchr(file, '/') != NULL) {
        execv(file, argv);
        return -1;
    }
    
    /* Find PATH using getenv() */
    const char *path = getenv("PATH");
    assert(path);

    const char *p = path;

    while(1) {
        const char *end = strchrnul(p, ':');
        const size_t dirlen = end - p;
        const size_t filelen = strlen(file);

        char *candidate = malloc(dirlen + 1 + filelen + 1);
        assert(candidate);

        if (dirlen != 0) {
            memcpy(candidate, p, dirlen);
            candidate[dirlen] = '/';
            memcpy(candidate + dirlen + 1, file, filelen + 1);
        } else {
            /* An empty PATH component means the current directory. */
            memcpy(candidate, file, filelen + 1);
        }

        execv(candidate, argv);

        int err = errno;

        assert(err != ENOEXEC);//perhaps need to run code via shell?

        free(candidate);

        if (err == EACCES) {
            found_file_failed_access = true;
        } else if (err != ENOENT && err != ENOTDIR) {
            errno = err;
            return -1;
        }

        if (end == NULL) {
            errno = found_file_failed_access ? EACCES : ENOENT;
            return -1;
        }

        p = end + 1;
    }
}
int execlp(const char *file, const char *arg, ...) {
    va_list ap;
    size_t argc = 1;

    va_start(ap, arg);
    while (va_arg(ap, const char *) != NULL) {
        argc++;
    }
    va_end(ap);

    char **argv = malloc((argc + 1) * sizeof(*argv));
    assert(argv);

    va_start(ap, arg);
    argv[0] = (char *)arg;
    for (size_t i = 1; i < argc + 1; i++) {
        argv[i] = (char *)va_arg(ap, const char *);
    }
    va_end(ap);

    execvp(file, argv);
    free(argv);
    return -1;
}

int isatty(int fd) {
    struct IsattyData data = {
        .fd = fd,
        .result = -2
    };
    do_syscall(&data, ISATTY_SYSCALL);

    if(data.result == 0) {
        errno = ENOTTY;
        //TODO EBADF is possible
    }

    return data.result;
}

int pipe(int pipefd[2]) {
    struct PipeData data = {};
    do_syscall(&data, PIPE_SYSCALL);

    pipefd[0] = data.fd_a;
    pipefd[1] = data.fd_b;
    
    return 0;
}

static void mssleep(uint64_t ms) {
    uint64_t start = get_uptime_ms();
    while (get_uptime_ms() - start <= ms){
        __asm("nop");
    }
}

int usleep(useconds_t usec) {
    //TODO error out if signal interrupts me
    mssleep(usec / 1000);
    return 0;
}
unsigned int sleep(unsigned int seconds) {
    //TODO error out if signal interrupts me
    mssleep((uint64_t)seconds * 1000ul);
    return 0;
}

void _exit(int status) {
    //_exit is supposed to die more violently than exit. oh well.
    exit(status);
}
void _Exit(int status) {
    _exit(status);
}

void *sbrk(intptr_t increment) {
    struct SbrkData data = {
        .increment = increment
    };
    do_syscall(&data, SBRK_SYSCALL);
    return data.output;
}
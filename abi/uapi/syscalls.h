#ifndef UAPI_SYSCALLS_H
#define UAPI_SYSCALLS_H

#include "resource.h"
#include "signal.h"
#include "stat.h"
#include "stdint.h"
#include "fcntl.h"
#include "termios.h"
#include "types.h"
#include "pthread.h"

extern void do_syscall(void* data, uint64_t syscall_number);

static const uint64_t HALT_SYSCALL = 0;
struct HaltSyscallData {
    uint8_t exit_code;
};

static const uint64_t GET_UPTIME_MS_SYSCALL = 7;
struct GetUptimeMsData {
    uint64_t ms;
};

static const uint64_t REQUEST_PAGE_SYSCALL = 11;
struct RequestPageData {
    void* page_virt_addr;
    //0, ENOMEM
    int err;
};

static const uint64_t GET_HEAP_START_SYSCALL = 12;
struct GetHeapStartData {
    void* output;
};

static const uint64_t WRITE_FD_SYSCALL = 13;
struct WriteFDData {
    int file_descriptor_number;
    const void* buffer;
    size_t num_bytes;

    size_t num_bytes_actually_written;
};

static const uint64_t OPEN_FILE_SYSCALL = 14;
struct OpenFileData {
    const char* path;
    int output_file_descriptor_number;
    int open_flags;
};

static const uint64_t READ_FD_SYSCALL = 15;
struct ReadFDData {
    int file_descriptor_number;
    void* buffer;
    //Try to read at most this many bytes
    size_t num_bytes;

    size_t *num_bytes_actually_read;
};

static const uint64_t LSEEK_FD_SYSCALL = 16;
struct LseekFDData {
    int file_descriptor_number;
    int64_t offset;
    int whence;
    //actual offset from the start of the file
    int64_t actual_offset;
};

static const uint64_t CLOSE_FD_SYSCALL = 17;
struct CloseFDData {
    int file_descriptor_number;
    int err;
};

static const uint64_t FORK_SYSCALL = 18;
struct ForkData {
    // - parent: process id of child, or -1 on failure
    // - child: 0
    int *pid;
};

static const uint64_t GET_PGRP_SYSCALL = 19;
struct GetPgrpData {
    int result;
};

static const uint64_t GET_PID_SYSCALL = 20;
struct GetPidData {
    int result;
};

static const uint64_t DUPFD_SYSCALL = 21;
struct DupFdData {
    int fildes;
    //find a fd >= to this
    int min_new_fd;
    int result_fd;
};

static const uint64_t GET_CWD_SYSCALL = 22;
struct GetCwdData {
    char* buf;
    //TODO size_t ???
    uint64_t size;
};

static const uint64_t CHDIR_SYSCALL = 23;
struct ChdirData {
    const char* path;
};

static const uint64_t EXECVE_SYSCALL = 24;
struct ExecveData {
    const char* filename;
    char *const *argv;
    char *const *envp;
};

// bitfield for options
enum {WNOHANG=1, WUNTRACED=2, WCONTINUED=4};

static const uint64_t WAIT_SYSCALL = 25;
struct WaitData {
    //as seen in waitpid()
    int pid;
    int* status;

    int options;

    //return value from waitpid()
    //my implementation puts the exit status here
    int *output_pid;
};

static const uint64_t ISATTY_SYSCALL = 26;
struct IsattyData {
    int fd;
    int result;
};

static const uint64_t PIPE_SYSCALL = 27;
struct PipeData {
    int fd_a;
    int fd_b;
};

static const uint64_t STAT_SYSCALL = 28;
struct StatData {
    struct stat result;
    const char *path;
};

static const uint64_t SIGPROCMASK_SYSCALL = 29;
struct SigProcMaskData {
    int how;
    const sigset_t* set;
    sigset_t oldset;
};

static const uint64_t SETSIGNALHANDLER_SYSCALL = 30;
struct SetSignalHandlerData {
    int signal_number;
    // 0 to request the default handler, otherwise a pointer to a handler
    sighandler_t handler;
    sighandler_t old_handler;
};

static const uint64_t KILL_SYSCALL = 31;
struct KillData {
    pid_t pid;
    int sig;
};

//TODO test
static const uint64_t TCGETATTR_SYSCALL = 32;
struct TcGetAttrData {
    int fd;
    //only written to if errno == 0
    struct termios output;
    // 0, EBADF, ENOTTY
    int err;
};

static const uint64_t SETRLIMIT_SYSCALL = 33;
struct SetRLimitData {
    int resource;
    struct rlimit limit;
};

static const uint64_t GETRLIMIT_SYSCALL = 34;
struct GetRLimitData {
    int resource;
    struct rlimit limit;
};

static const uint64_t YIELD_SYSCALL = 35;

static const uint64_t PTHREAD_CREATE_SYSCALL = 36;
typedef void *(*PThreadStartRoutine)(void*);
struct PThreadCreateData {
    pthread_t tid_out;
    void (*pthread_wrapper)(PThreadStartRoutine, void*);
    PThreadStartRoutine start_routine;
    void *arg;
};

static const uint64_t PTHREAD_EXIT_SYSCALL = 37;
struct PThreadExitData {
    void* return_value;
};

static const uint64_t PTHREAD_JOIN_SYSCALL = 38;
struct PThreadJoinData {
    pthread_t tid;
    void **retval;
};

#endif
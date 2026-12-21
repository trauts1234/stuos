#include "required.h"
#include "uapi/errno.h"
#include "uapi/syscalls.h"
#include "uapi/page_size.h"
#include "unistd.h"
#include <stdlib.h>
#include <fcntl.h>

void stuos_libc_init(int argc, char **argv, char **envp) {
    //set environ
    environ = envp;
    //init the heap
    init_memory_allocator();
    //TODO init the tty from /dev/tty
    int fd = open("/dev/tty", O_RDWR);
    dup2(fd, STDIN_FILENO);
    dup2(fd, STDOUT_FILENO);
    dup2(fd, STDERR_FILENO);
    if(fd != STDIN_FILENO && fd != STDOUT_FILENO && fd != STDERR_FILENO) {
        close(fd);
    }
}
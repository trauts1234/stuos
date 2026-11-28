#include <uapi/errno.h>
#include <uapi/signal.h>
#include <uapi/stddef.h>
#include <uapi/stdbool.h>
#include "elf.h"
#include "fs.h"
#include "memory.h"
#include "debugging.h"
#include <uapi/syscalls.h>
#include <uapi/types.h>
#include "pipes_and_files.h"
#include "scheduling.h"
#include "tty.h"
#include "apic.h"
#include "kern_libc.h"
#include "uapi/page_size.h"

#define DEBUG_SYSCALLS false

static uint8_t syscall_stack[4096 * 4] __attribute__ ((__aligned__(16)));
// used in assembly
uint8_t *const syscall_stack_top = syscall_stack + sizeof(syscall_stack);

void syscall_halt(struct HaltSyscallData *data) {
    if(DEBUG_SYSCALLS) printf("%s: exit code %d\n", __func__, data->exit_code);
    set_current_as_zombie(data->exit_code);//TODO this should be a KILL-esque signal????
    run_next_task(NULL);
}

void syscall_execve(const struct ExecveData* data) {
    if(DEBUG_SYSCALLS) {
        printf("%s: %s with args ", __func__, data->filename);
        char*const * curr = data->argv;
        while(curr && *curr) {
            printf("%s,", *curr);
            curr++;
        }
        printf("\n");
    }
    const struct VNode to_execute = vfs_get(get_cwd(), data->filename, 0);

    uint64_t argc=0;
    for(;data->argv[argc]; argc++);
    char** kernel_space_argv = malloc(sizeof(char*) * (argc + 1));//+1 to store NULL
    kernel_space_argv[argc] = NULL;
    for(uint64_t i=0;i<argc;i++) {
        uint64_t len = strlen(data->argv[i]);
        char* kernel_copy = malloc(len + 1);
        strcpy(kernel_copy, data->argv[i]);
        kernel_space_argv[i] = kernel_copy;
    }

    uint64_t env_argc=0;
    for(;data->envp[env_argc]; env_argc++);
    char** kernel_space_envp = malloc(sizeof(char*) * (env_argc + 1));//+1 to store NULL
    kernel_space_envp[env_argc] = NULL;
    for(uint64_t i=0;i<env_argc;i++) {
        uint64_t len = strlen(data->envp[i]);
        char* kernel_copy = malloc(len + 1);
        strcpy(kernel_copy, data->envp[i]);
        kernel_space_envp[i] = kernel_copy;
    }

    const struct LoadedProgram loaded = instantiate_ELF(to_execute, kernel_space_argv, kernel_space_envp);

    for(uint64_t i=0;i<argc;i++) {
        free(kernel_space_argv[i]);
    }
    free(kernel_space_argv);

    for(uint64_t i=0;i<env_argc;i++) {
        free(kernel_space_envp[i]);
    }
    free(kernel_space_envp);
    //TODO:
    // - do not preserve signals (ensure to handle signal stacks too if a signal called the execve!)
    // - do not copy the heap
    // - and more...
    replace_current_process(loaded);
    run_next_task(NULL);
}

void syscall_yield(void*, struct ProcessorState *processor_state) {
    if(DEBUG_SYSCALLS) printf("%s: \n", __func__);
    run_next_task(processor_state);
}
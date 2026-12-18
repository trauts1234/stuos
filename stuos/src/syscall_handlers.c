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
#include "scheduling.h"
#include "tty.h"
#include "apic.h"
#include "kern_libc.h"
#include "uapi/page_size.h"
#include "processes.h"

#define DEBUG_SYSCALLS false

static uint8_t syscall_stack[4096 * 4] __attribute__ ((__aligned__(16)));
// used in assembly
uint8_t *const syscall_stack_top = syscall_stack + sizeof(syscall_stack);

void syscall_halt(struct HaltSyscallData *data) {
    if(DEBUG_SYSCALLS) printf("%s: exit code %d\n", __func__, data->exit_code);
    set_current_as_zombie(data->exit_code);//TODO this should be a KILL-esque signal????
    run_next_task(NULL);
}

void syscall_yield(void*, struct ProcessorState *processor_state) {
    if(DEBUG_SYSCALLS) printf("%s: \n", __func__);
    run_next_task(processor_state);
}
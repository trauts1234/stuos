#ifndef ELF_H
#define ELF_H
#include "vfs/fs4.h"

/// Generates an ELF, given a pointer to the file loaded in RAM, and allocates/sets up the correct structures in memory to make this ready to run
/// 
/// Warning:
/// - `argv` and `envp` must be a pointer to a kernelspace array of kernelspace strings, since the userspace page tables will be destroyed
struct LoadedProgram instantiate_ELF(struct VNode exe, char*const *argv, char*const *envp);

#endif
use crate::{processes::LoadedProgram, vfs::fs4::VNode};

unsafe extern "C" {
    /// Generates an ELF, given a pointer to the file loaded in RAM, and allocates/sets up the correct structures in memory to make this ready to run
    /// 
    /// Warning:
    /// - `argv` and `envp` must be a pointer to a kernelspace array of kernelspace strings, since the userspace page tables will be destroyed
    pub fn instantiate_ELF(exe: VNode, argv: *const *const i8, envp: *const *const i8) -> LoadedProgram;
}
# A toy OS designed around minimal POSIX compliance

This kernel + libc project is to prove that I can run userspace processes without relying on a preexisting kernel. 

## Installing on Debian and Ubuntu
Various dependencies are required for compiling and running the OS.
- install the following dependencies from apt:
```bash
sudo apt install qemu-utils qemu-system-x86 qemu-system-gui xorriso git curl build-essential nasm mtools clang
```
- install x86_64-elf-gcc from source or via [homebrew](https://brew.sh/)
- install [rust](https://doc.rust-lang.org/cargo/getting-started/installation.html)
- add the compiler target:
```bash
rustup target add x86_64-unknown-none
```
- download and compile toolchain:
```bash
cd ports && ./download.sh
```

- compile the OS: 
```bash
./build.sh
```
- run the OS in QEMU:
```bash
./run.sh
```
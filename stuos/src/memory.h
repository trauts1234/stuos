#include <uapi/stdint.h>
#include <uapi/stddef.h>
#include "uapi/stdbool.h"
#include "limine.h"

#ifndef MEMORY_H
#define MEMORY_H

//converts physical addresses to get virtual addresses
void* phys_to_hhdm(uint64_t phys);

/// Sets up physical RAM, by allocating a region to track which pages are free
///
/// Also Sets up archaic paginging things, and allows interrupts to work properly
void memory_init();
/// Copies the original kernel page tables, and returns the physical address of the tree's root (set CR3 to point at them)
uint64_t generate_clean_virtual_addressing();
/// Removes the page table' userland pages under the current virtual addressing. sets CR3 back to a default (the original kernel page tables)
void remove_virtual_addressing();
/// Keeps the kernel page table pointers, but clones the data and page tree, returning physical address of new page table tree
uint64_t clone_virtual_addressing(uint64_t original_root_phys);
/// Sets CR3 to point at the root of a page table tree
extern void set_pml4_phys(uint64_t physical_addr);
/// Gets CR3, returning a physical address of the root of the page table tree
extern uint64_t get_pml4_phys();
/// @brief allocates and zeroes a new page, and you can pick what the address is
/// @param virtual_addr virtual address of the start of an unmapped page
void allocate_ram_page(void* virtual_addr, bool can_execute);
void allocate_ram_pages(void *virtual_addr, size_t num_pages, bool can_execute);
/// @brief Releases a virtual page by walking the paging tree and marking as free - This doesn't free the underlying memory, just means that virtual addresses don't point to it
// void deallocate_page(void* virtual_addr);
void deallocate_ram_pages(void *virtual_addr, size_t num_pages);

// Maps a range of physical addresses to virtual addresses, and disables caching
//
// Returns: a pointer to the virtual address that has been mapped
volatile void *setup_mmio(uint64_t phys_addr, uint64_t size);

#endif
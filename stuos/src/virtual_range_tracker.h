#ifndef VIRTUAL_RANGE_TRACKER_H
#define VIRTUAL_RANGE_TRACKER_H

#include <stddef.h>
#include <stdint.h>


/*
 * Opaque Rust-managed memory map tracker.
 */
struct MemoryMapTracker;

/*
 * Creates a new memory map tracker.
 *
 * Returns a pointer to the tracker.
 * The returned pointer must eventually be passed to
 * memory_map_tracker_free().
 */
struct MemoryMapTracker* memory_map_tracker_new(void);

/*
 * Destroys a tracker.
 *
 * Passing NULL is safe.
 */
void memory_map_tracker_free(struct MemoryMapTracker* tracker);

/*
 * Attempts to allocate a region at a specific address.
 *
 * Returns:
 *   1 - Allocation successful
 *   0 - Allocation failed
 *
 * Both start and length must be page-aligned.
 */
uint8_t memory_map_tracker_try_allocate_at(
    struct MemoryMapTracker* tracker,
    size_t start,
    size_t length
);

/*
 * Allocates a region anywhere in the address space.
 *
 * Parameters:
 *   tracker   - Tracker instance
 *   length    - Requested allocation size
 *   out_start - Receives the allocated starting address
 *
 * Returns:
 *   1 - Allocation successful
 *   0 - Allocation failed
 *
 * out_start is only modified on success.
 */
uint8_t memory_map_tracker_allocate_anywhere(
    struct MemoryMapTracker* tracker,
    size_t length,
    size_t* out_start
);

#endif
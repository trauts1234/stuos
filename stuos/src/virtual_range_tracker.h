#ifndef VIRTUAL_RANGE_TRACKER_H
#define VIRTUAL_RANGE_TRACKER_H

#include <stddef.h>
#include <stdbool.h>

/**
 * Opaque handle to a memory map builder.
 */
typedef struct LowerHalfMemoryMapBuilder LowerHalfMemoryMapBuilder;

LowerHalfMemoryMapBuilder *memory_map_builder_new();

void memory_map_builder_map_ram_to(
    LowerHalfMemoryMapBuilder *tracker,
    size_t start,
    size_t length,
    bool can_execute
);

void *memory_map_builder_map_ram_anywhere(
    LowerHalfMemoryMapBuilder *tracker,
    size_t length
);


#endif

#ifndef PROCESSES_H
#define PROCESSES_H

#include "virtual_range_tracker.h"
#include "scheduling.h"
#include <uapi/stdint.h>

struct LoadedProgram {
    LowerHalfMemoryMapBuilder *memory_map_builder;
    uint64_t rip;
    uint64_t integer_args[6];
};

#endif
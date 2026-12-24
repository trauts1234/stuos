#include "required.h"
#include "linked_list_item.h"

#define MALLOC_ALIGNMENT 16

struct MemoryAllocator {
    struct LinkedListItem *head, *tail;
};

static struct MemoryAllocator allocator;

static bool expand_heap(uint64_t requested_bytes) {
    void *old_heap_end = sbrk(requested_bytes + sizeof(struct LinkedListItem));
    if(old_heap_end == (void*)-1) return false;

    __lli_insert_after(allocator.tail, old_heap_end, &allocator.tail);
    return true;
}

static struct LinkedListItem *find_or_make_free(uint64_t size) {
    for(struct LinkedListItem *cursor = allocator.head; cursor; cursor = cursor->next) {
        //coalesce free regions
        while(__lli_try_merge_after(cursor, &allocator.tail)) {}

        if(__lli_region_size(cursor) >= size && __lli_is_free(cursor)) {
            return cursor;//found a big enough free region
        }
    }
    //broke out of loop as didn't find region

    struct LinkedListItem *old_last_item_ptr = allocator.tail;
    uint64_t last_size = __lli_is_free(old_last_item_ptr) ? __lli_region_size(old_last_item_ptr) : 0;//hope that there is some free at the end
    
    uint64_t remaining_to_request = size - last_size;
    bool result = expand_heap(remaining_to_request);
    if(!result) return 0;
    __lli_try_merge_after(old_last_item_ptr, &allocator.tail);
    if(!allocator.tail->is_free) HCF
    if(__lli_region_size(allocator.tail) < size) HCF

    return allocator.tail;
}

static void initialize_memory_allocator() {
    void *old_heap_end = sbrk(sizeof(struct LinkedListItem));
    if(old_heap_end == (void*)-1) HCF;

    struct LinkedListItem *first_ll_item_ptr = old_heap_end;
    __lli_new(0, first_ll_item_ptr);

    allocator = (struct MemoryAllocator) {
        .head = first_ll_item_ptr,
        .tail = first_ll_item_ptr
    };
}

void* malloc(size_t size) {
    if(size == 0) return 0;
    if(allocator.head == 0) initialize_memory_allocator();
    //sometimes give more RAM than needed, to maintain alignment
    size = ((size+MALLOC_ALIGNMENT-1)/MALLOC_ALIGNMENT) * MALLOC_ALIGNMENT;
    struct LinkedListItem *reserved_metadata_ptr = find_or_make_free(size);
    if(reserved_metadata_ptr == 0) {return 0;}
    //mark area as used
    __lli_mark_as(reserved_metadata_ptr, false);
    //get size and data pointer
    uint64_t reserved_size = __lli_region_size(reserved_metadata_ptr);
    void* reserved_data = __lli_region_start(reserved_metadata_ptr);

    if(reserved_size >= size + sizeof(struct LinkedListItem)) {
        //enough memory for the allocated region, plus a new free region after
        void* next_region_pointer = reserved_data + size;
        __lli_insert_after(reserved_metadata_ptr, next_region_pointer, &allocator.tail);
    } else {
        //only just enough memory for the allocation
    }

    return reserved_data;
}

void free(void* ptr) {
    if(ptr == 0) return;
    struct LinkedListItem *ptr_to_ll = ((struct LinkedListItem*)ptr)-1;
    __lli_mark_as(ptr_to_ll, true);
}

void *realloc(void *ptr, size_t size) {
    void* region = malloc(size);
    if(ptr == 0 || region == 0) return region;//fail or ptr is null

    struct LinkedListItem *ptr_to_ll = ((struct LinkedListItem*)ptr)-1;
    uint64_t curr_size = __lli_region_size(ptr_to_ll);
    size_t smallest = (curr_size > size) ? size : curr_size;
    //copy data to new region
    memcpy(region, ptr, smallest);
    free(ptr);

    return region;
}
#include "uapi/stdbool.h"
#include "uapi/stdint.h"
#include "required.h"
#include "linked_list_item.h"

#define LL_CANARY 0xDEADBEEFu

// struct LinkedListCursor {
//     /// Pointer to the `next` field that points at the next item
//     struct LinkedListItem **next_pointer;
// };

static void assert_invariant(const struct LinkedListItem *const self) {
    if(self->canary != LL_CANARY) {
        printf("ERROR WITH MALLOC CANARY!\ncanary: %X", self->canary);
        HCF
    }
}
static struct LinkedListItem *get_next(struct LinkedListItem *self) {
    assert_invariant(self);
    return self->next;
}

/// Generates a `LinkedListItem`, that is free and represents all the memory after `self`, up to `next`, or the end of the heap if `next` is null
void __lli_new(struct LinkedListItem *next, struct LinkedListItem *output) {
    *output = (struct LinkedListItem){ .next=next, .canary = LL_CANARY, .is_free = true };
}

static void destroy(struct LinkedListItem *self) {
    self->canary = 0xABABABABu;
    self->next = (void*)0xCAFECAFECAFECAFEULL;
}

bool __lli_is_free(struct LinkedListItem *self) {
    assert_invariant(self);
    return self->is_free;
}
void __lli_mark_as(struct LinkedListItem *self, bool is_free) {
    assert_invariant(self);
    self->is_free = is_free;
}
void* __lli_region_start(const struct LinkedListItem *self) {
    assert_invariant(self);
    return (void*)(self+1);
}
uint64_t __lli_region_size(const struct LinkedListItem *self) {
    assert_invariant(self);
    void* region_start_ptr = __lli_region_start(self);
    void* region_end_ptr = self->next ? self->next : sbrk(0);//end is either the next item or the end of the heap

    int64_t region_size_bytes = region_end_ptr - region_start_ptr;
    if(region_size_bytes < 0) {
        HCF
    }
    return region_size_bytes;
}

/// Initialises and inserts a blank segment after self at address `to_insert_addr`
/// 
/// Also updates `last_item_ptr` if required
void __lli_insert_after(struct LinkedListItem *self, void* to_insert_addr, struct LinkedListItem **last_item_ptr) {
    // let's call the nodes self -> to_insert -> after
    struct LinkedListItem *after_addr = get_next(self);
    if(to_insert_addr == 0) HCF
    //inserted item must be after me, either in my region (as I am being split), or at the start of a newly brk'd region
    if(__lli_region_start(self) > to_insert_addr) HCF

    //insert
    self->next = to_insert_addr;
    __lli_new(after_addr, to_insert_addr);
    if(after_addr == 0) {
        //as I added a new last item, update
        *last_item_ptr = to_insert_addr;
    } else {
        //next item must be after inserted item
        if(__lli_region_start(to_insert_addr) > (void*)after_addr) HCF
    }
}

/// Removes the item after myself, if both myself and next are free
/// 
/// ### Returns
/// True if a merge was successful
bool __lli_try_merge_after(struct LinkedListItem *self, struct LinkedListItem **last_item_ptr) {
    //find the next item after self
    struct LinkedListItem *to_destroy = get_next(self);
    if(to_destroy == 0) return false;//I am last item, can't possible remove after

    if(!self->is_free || !to_destroy->is_free) return false;//can only merge free regions

    //make my pointer skip the deleted item
    struct LinkedListItem *after_removed_addr = get_next(to_destroy);
    self->next = after_removed_addr;

    //if I removed the last item, update
    if(to_destroy == *last_item_ptr) {
        *last_item_ptr = self;
    }

    destroy(to_destroy);
    return true;
}
use alloc::{boxed::Box, collections::BTreeMap};

use crate::rs_uapi::page_size::PAGE_SIZE;

pub struct MemoryMapTracker {
    // maps range start -> is free
    internal: BTreeMap<usize, bool>,
}

impl MemoryMapTracker {
    pub fn new() -> Self {
        let mut ans = Self {
            internal: BTreeMap::new()
        };
        ans.internal.insert(0, false);
        ans.internal.insert(PAGE_SIZE, true);
        ans
    }

    pub fn try_allocate_at(&mut self, start: usize, length: usize) -> bool {
        assert!(start % PAGE_SIZE == 0);
        assert!(length % PAGE_SIZE == 0);
        
        //this finds the range that should encapsulate the requested range
        let (important_start, important_is_free) = self.internal.range(0..(start+length)).next_back().unwrap();

        if !important_is_free || *important_start > start {
            return false;
        }

        //insert a used and free region
        assert!(self.internal.insert(start, false).is_none());
        assert!(self.internal.insert(start+length, true).is_none());
        
        true
    }

    pub fn allocate_anywhere(&mut self, length: usize) -> usize {
        assert!(length % PAGE_SIZE == 0);

        let mut it = self.internal.iter_mut().peekable();
        while let Some((&offset, is_free)) = it.next() {
            let expected_end_of_region = offset.checked_add(length).expect("ran out of 64 bit address space???");
            if 
                *is_free && 
                it.peek().is_none_or(|(next_offset, _)|**next_offset >= expected_end_of_region)
            {
                //allocate it!
                *is_free = false;
                drop(it);
                self.internal.insert(expected_end_of_region, true);
                return offset;
            }
        }

        unreachable!()
    }
}

// -------------------------------------------------------------------------
// C API
// -------------------------------------------------------------------------

/// Creates a new tracker.
///
/// Returns NULL if allocation fails.
#[unsafe(no_mangle)]
pub extern "C" fn memory_map_tracker_new() -> *mut MemoryMapTracker {
    Box::into_raw(Box::new(MemoryMapTracker::new()))
}

/// Destroys a tracker.
///
/// Passing NULL is safe.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memory_map_tracker_free(
    tracker: *mut MemoryMapTracker,
) {
    if !tracker.is_null() {
        unsafe {
            drop(Box::from_raw(tracker));
        }
    }
}

/// Attempts to allocate a region at a specific address.
///
/// Returns 1 on success, 0 on failure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memory_map_tracker_try_allocate_at(
    tracker: *mut MemoryMapTracker,
    start: usize,
    length: usize,
) -> u8 {
    let Some(tracker) = (unsafe { tracker.as_mut() }) else {
        return 0;
    };

    tracker.try_allocate_at(start, length) as u8
}

/// Allocates a region anywhere in the address space.
///
/// Returns 1 on success, 0 on failure.
/// On success, writes the allocated address to `out_start`.
///
/// `out_start` must point to writable memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memory_map_tracker_allocate_anywhere(
    tracker: *mut MemoryMapTracker,
    length: usize,
    out_start: *mut usize,
) -> u8 {
    let Some(tracker) = (unsafe { tracker.as_mut() }) else {
        return 0;
    };

    let Some(out_start) = (unsafe { out_start.as_mut() }) else {
        return 0;
    };

    *out_start = tracker.allocate_anywhere(length);
    1
}

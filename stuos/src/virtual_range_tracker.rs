use core::{ffi::c_void, ops::Div};

use alloc::{boxed::Box, collections::BTreeMap};

use crate::{memory::{allocate_ram_pages, clone_virtual_addressing, deallocate_ram_pages, generate_clean_virtual_addressing, get_pml4_phys, remove_virtual_addressing, set_pml4_phys}, physical_slab_allocation::ram_size_bytes, rs_uapi::page_size::{LOWER_HALF, PAGE_MASK, PAGE_SIZE}};

const STACK_SIZE: usize = PAGE_SIZE * 16;

#[derive(Debug)]
#[repr(C)]
pub struct LowerHalfMemoryMapBuilder {
    range_tracker: BTreeMap<usize, bool>,
    cr3: u64
}

impl LowerHalfMemoryMapBuilder {
    //Replaces the address space with a blank one, as represented by Self
    pub fn new() -> Self {
        let mut ans = Self {
            range_tracker: BTreeMap::new(),
            cr3: unsafe { generate_clean_virtual_addressing() }
        };
        //pretend first page is already allocated
        ans.range_tracker.insert(0, false);
        ans.range_tracker.insert(PAGE_SIZE, true);
        unsafe { set_pml4_phys(ans.cr3) };
        ans
    }

    //reserves and maps physical pages to the requested region of virtual memory
    pub fn map_ram_to(&mut self, start: usize, length: usize, can_execute: bool) {
        assert!(start % PAGE_SIZE == 0);
        assert!(length % PAGE_SIZE == 0);
        assert!(start < LOWER_HALF);

        let end = start.checked_add(length).unwrap();
        assert!(end <= LOWER_HALF);
        
        //this finds the range that should encapsulate the requested range
        let (important_start, important_is_free) = self.range_tracker.range(0..end).next_back().unwrap();

        assert!(*important_is_free && *important_start <= start);

        //insert a used and free region
        if *important_start == start {
            //used region is exactly at the start of an empty region
            *self.range_tracker.get_mut(&start).unwrap() = false;
        } else {
            //new region is in the middle of an empty region 
            assert!(self.range_tracker.insert(start, false).is_none());
        }
        assert!(self.range_tracker.insert(end, true).is_none());

        unsafe { allocate_ram_pages(start as *mut c_void, length/PAGE_SIZE, can_execute) };
    }

    pub fn map_ram_anywhere(&mut self, length: usize) -> *mut c_void {
        assert!(length % PAGE_SIZE == 0);
        let offset = self.reserve_region_dont_allocate(length);
        unsafe { allocate_ram_pages(offset.cast(), length / PAGE_SIZE, false) };
        return offset.cast();
    }

    pub fn build(mut self) -> LowerHalfMemoryMap {
        let ram_size = unsafe { ram_size_bytes() };
        let heap_start = self.reserve_region_dont_allocate(ram_size as usize);

        LowerHalfMemoryMap {
            range_tracker: self.range_tracker,
            heap_start,
            brk: heap_start,
            cr3: self.cr3,
        }
    }

    //marks a region as allocated without mapping physical pages to it
    fn reserve_region_dont_allocate(&mut self, length: usize) -> *mut () {
        assert!(length % PAGE_SIZE == 0);

        let mut it = self.range_tracker.iter_mut().peekable();
        while let Some((&offset, is_free)) = it.next() {
            let expected_end_of_region = offset.checked_add(length).expect("ran out of 64 bit address space???");
            assert!(expected_end_of_region <= LOWER_HALF);
            if 
                *is_free && 
                it.peek().is_none_or(|(next_offset, _)|**next_offset >= expected_end_of_region)
            {
                //allocate it!
                *is_free = false;
                drop(it);
                self.range_tracker.insert(expected_end_of_region, true);
                return offset as *mut ();
            }
        }

        unreachable!()
    }
}

#[derive(Debug)]
pub struct LowerHalfMemoryMap {
    // maps start of a range -> is free
    range_tracker: BTreeMap<usize, bool>,
    //where the heap starts
    heap_start: *mut (),
    //where the current heap end is (points into unused space)
    brk: *mut (),
    cr3: u64,
}

unsafe impl Send for LowerHalfMemoryMap {}

impl Drop for LowerHalfMemoryMap {
    fn drop(&mut self) {
        unsafe {
            let prev_cr3 = self.activate();
            remove_virtual_addressing();
            set_pml4_phys(prev_cr3);
        }
    }
}

impl Clone for LowerHalfMemoryMap {
    fn clone(&self) -> Self {
        let new_cr3 = unsafe { clone_virtual_addressing(self.cr3) };

        Self {
            range_tracker: self.range_tracker.clone(),
            heap_start: self.heap_start,
            brk: self.brk,
            cr3: new_cr3,
        }
    }
}

impl LowerHalfMemoryMap {

    ///applies the current address space
    ///
    ///Returns: the previous cr3 value
    pub fn activate(&self) -> u64 {
        unsafe {
            let prev_cr3 = get_pml4_phys();
            set_pml4_phys(self.cr3);

            prev_cr3
        }
    }

    //allocate a no-execute page anywhere where there is room and return a 
    pub fn allocate_anywhere(&mut self, length: usize) -> *mut () {
        assert!(length % PAGE_SIZE == 0);

        let mut it = self.range_tracker.iter_mut().peekable();
        while let Some((&offset, is_free)) = it.next() {
            let expected_end_of_region = offset.checked_add(length).expect("ran out of 64 bit address space???");
            assert!(expected_end_of_region <= LOWER_HALF);
            if 
                *is_free && 
                it.peek().is_none_or(|(next_offset, _)|**next_offset >= expected_end_of_region)
            {
                //allocate it!
                *is_free = false;
                drop(it);
                self.range_tracker.insert(expected_end_of_region, true);

                let offset = offset as *mut ();
                unsafe {
                    let prev_cr3 = self.activate(); 
                    allocate_ram_pages(offset.cast(), length / PAGE_SIZE, false);
                    set_pml4_phys(prev_cr3);
                };

                return offset;
            }
        }

        unreachable!()
    }

    fn free_anywhere(&mut self, ptr: *mut ()) {
        let offset = ptr as usize;
        assert!(offset as usize >= PAGE_SIZE);
        assert!(offset as usize % PAGE_SIZE == 0);
        
        *self.range_tracker.get_mut(&offset).unwrap() = true;

        //see if the proceeding region is free, and remove it to merge the two
        let (&proceeding_offset, &proceeding_is_free) = self.range_tracker.range(offset+1..).next().expect("expected to have a region after this current allocated one");
        let length = proceeding_offset - offset;
        if proceeding_is_free {
            self.range_tracker.remove(&proceeding_offset).unwrap();
        }

        //see if there is a preceeding free region, and remove myself to merge the two
        if let Some((&preceeding_offset, true)) = self.range_tracker.range(..offset).next_back() {
            self.range_tracker.remove(&preceeding_offset).unwrap();
        }

        unsafe {
            let prev_cr3 = self.activate(); 
            deallocate_ram_pages(ptr.cast(), length / PAGE_SIZE);
            set_pml4_phys(prev_cr3);
        };

        //debug check for now
        self.range_tracker.values()
        .fold(false, |prev, &x|  {
            debug_assert!(!(prev && x));//ensure there aren't two free regions in a row
            x
        });
    }

    pub fn get_brk(&self) -> *mut () {
        self.brk
    }
    pub fn increase_brk(&mut self, increase: usize) {
        assert!(increase != 0);
        let curr_brk = self.brk as usize;
        let new_brk = curr_brk.strict_add(increase);

        //page boundaries strictly before brk = ceil_div(brk, PAGE_SIZE)
        //page boundaries strictly before brk+offset = ceil_div(brk+offset, PAGE_SIZE)
        //page boundaries in [brk, brk+offset) = the difference between the above
        let num_pages = new_brk.div_ceil(PAGE_SIZE) - curr_brk.div_ceil(PAGE_SIZE);
        
        let current_break_rounded_up = ((curr_brk + PAGE_MASK) & !PAGE_MASK) as *mut ();

        unsafe { allocate_ram_pages(current_break_rounded_up.cast(), num_pages, false) };
        
        self.brk = new_brk as *mut ();
    }
    pub fn decrease_brk(&mut self, decrease: usize) {
        assert!(decrease != 0);
        let curr_brk = self.brk as usize;
        let new_brk = curr_brk.strict_sub(decrease);
        assert!(new_brk >= self.heap_start as usize);

        //page boundaries strictly before brk = ceil_div(brk, PAGE_SIZE)
        //page boundaries strictly before brk-offset = ceil_div(brk-offset, PAGE_SIZE)
        //page boundaries in [brk, brk+offset) = the difference between the above
        let num_pages = curr_brk.div_ceil(PAGE_SIZE) - new_brk.div_ceil(PAGE_SIZE);
        
        let new_break_rounded_up = ((new_brk + PAGE_MASK) & !PAGE_MASK) as *mut ();

        unsafe { deallocate_ram_pages(new_break_rounded_up.cast(), num_pages) };
        
        self.brk = new_brk as *mut ();
    }

    ///Returns a pointer to the high address (bottom of the stack)
    pub fn allocate_stack(&mut self) -> *mut () {
        let ans = unsafe{ self.allocate_anywhere(STACK_SIZE).byte_add(STACK_SIZE) };
        ans
    }
    pub fn free_stack(&mut self, stack_high: *mut ()) {
        let stack_low = unsafe { stack_high.byte_sub(STACK_SIZE) };
        assert!(self.range_tracker.range(stack_low as usize+1..).next().is_some_and(|(x, _)| x-stack_low as usize == STACK_SIZE));
        self.free_anywhere(stack_low);
    }
}

// -------------------------------------------------------------------------
// C API
// -------------------------------------------------------------------------

/// Creates a new tracker.
/// changes the address space to a new clean one
///
/// Returns NULL if allocation fails.
#[unsafe(no_mangle)]
pub extern "C" fn memory_map_builder_new() -> *mut LowerHalfMemoryMapBuilder {
    Box::into_raw(Box::new(LowerHalfMemoryMapBuilder::new()))
}

/// Attempts to allocate a region at a specific address.
///
/// Returns 1 on success, 0 on failure.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memory_map_builder_map_ram_to(
    tracker: *mut LowerHalfMemoryMapBuilder,
    start: usize,
    length: usize,
    can_execute: bool
) {
    let tracker = unsafe { tracker.as_mut() }.unwrap();

    tracker.map_ram_to(start, length, can_execute);
}

/// Allocates a region anywhere in the address space.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memory_map_builder_map_ram_anywhere(tracker: *mut LowerHalfMemoryMapBuilder, length: usize) -> *mut c_void {
    let tracker = unsafe { tracker.as_mut() }.unwrap();

    tracker.map_ram_anywhere(length)
}

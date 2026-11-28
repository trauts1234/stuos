unsafe extern "C" {
    pub fn strcpy(dest: *mut i8, src: *const i8) -> *mut i8;
}
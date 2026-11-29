use core::ffi::c_char;

unsafe extern "C" {
    pub fn tty_write_char(c: c_char);
    pub fn tty_read(out: *mut c_char, num: usize) -> usize;
}
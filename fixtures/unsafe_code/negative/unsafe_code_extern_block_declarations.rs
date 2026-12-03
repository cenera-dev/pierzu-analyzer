// unsafe_code negative: an `unsafe extern` block and the `safe` and `unsafe` declarations in it have no body;
// only `unsafe` blocks, `unsafe fn` with a body and `unsafe impl` count. Expected: no finding.
#[repr(C)]
pub struct Settings(u32);

unsafe extern "C" {
    pub safe fn version() -> u32;
    pub fn create(settings: *const Settings, out: *mut *mut Settings) -> i32;
    pub unsafe fn release(settings: *mut Settings);
    pub safe static LIMIT: u32;
    unsafe static COUNT: u32;
}

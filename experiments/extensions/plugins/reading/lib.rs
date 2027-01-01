#![no_std]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[no_mangle]
pub extern "C" fn render(words: u32) -> *const u8 {
    // Estimate at 200 words per minute, rounded up.
    let mut minutes = words.div_ceil(200);
    let mut result = *b"00000000 min\0";
    let mut start = 8;
    loop {
        start -= 1;
        result[start] = b'0' + (minutes % 10) as u8;
        minutes /= 10;
        if minutes == 0 {
            break;
        }
    }
    static mut TEXT: [u8; 13] = [0; 13];
    unsafe {
        TEXT = result;
    }
    core::ptr::addr_of!(TEXT).cast::<u8>().wrapping_add(start)
}

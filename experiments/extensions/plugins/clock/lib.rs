#![no_std]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ABI v1: a single call per instance. Return UTF-8 terminated by NUL.
#[no_mangle]
pub extern "C" fn render(minute: u32) -> *const u8 {
    assert!(minute < 1440);
    let (h, m) = ((minute / 60) as u8, (minute % 60) as u8);
    static mut TIME: [u8; 6] = [0; 6];
    unsafe {
        TIME = [48 + h / 10, 48 + h % 10, b':', 48 + m / 10, 48 + m % 10, 0];
    }
    core::ptr::addr_of!(TIME).cast()
}

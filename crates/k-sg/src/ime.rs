//! Windows IME mode switching and composition cancellation.
use std::ffi::c_void;

type Handle = *mut c_void;
const NI_COMPOSITIONSTR: u32 = 0x15;
const CPS_CANCEL: u32 = 4;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> Handle;
}
#[link(name = "imm32")]
unsafe extern "system" {
    fn ImmGetContext(window: Handle) -> Handle;
    fn ImmReleaseContext(window: Handle, context: Handle) -> i32;
    fn ImmNotifyIME(context: Handle, action: u32, index: u32, value: u32) -> i32;
}
/// Run outside GPUI borrows because Windows sends messages synchronously.
/// Forget letters that are not converted yet.
pub fn cancel() {
    // SAFETY: The active window belongs to this thread. The context is given back right away.
    unsafe {
        let window = GetActiveWindow();
        let context = ImmGetContext(window);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            ImmReleaseContext(window, context);
        }
    }
}

const WM_KEYDOWN: u32 = 0x100;
const VK_PROCESSKEY: usize = 0xe5;
const VK_DBE_SBCSCHAR: u32 = 0xf3;
const VK_DBE_DBCSCHAR: u32 = 0xf4;

#[repr(C)]
struct Message {
    window: Handle,
    message: u32,
    key: usize,
    data: isize,
    time: u32,
    point: [i32; 2],
    private: u32,
}

type Subclass = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(window: Handle, callback: Subclass, id: usize, data: usize) -> i32;
    fn DefSubclassProc(window: Handle, message: u32, key: usize, data: isize) -> isize;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn TranslateMessage(message: &Message) -> i32;
}
#[link(name = "imm32")]
unsafe extern "system" {
    fn ImmGetVirtualKey(window: Handle) -> u32;
}

/// GPUI 0.2.2 skips TranslateMessage for keys without a printable mapping.
/// Let Windows handle the Japanese mode switch before GPUI parses the key.
unsafe extern "system" fn mode_key(
    window: Handle,
    message: u32,
    key: usize,
    data: isize,
    _: usize,
    _: usize,
) -> isize {
    // SAFETY: Windows supplies the window and arguments for this invocation.
    unsafe {
        if message == WM_KEYDOWN {
            let vk = if key == VK_PROCESSKEY {
                ImmGetVirtualKey(window)
            } else {
                key as u32
            };
            if matches!(vk, VK_DBE_SBCSCHAR | VK_DBE_DBCSCHAR) {
                TranslateMessage(&Message {
                    window,
                    message,
                    key,
                    data,
                    time: 0,
                    point: [0; 2],
                    private: 0,
                });
                return 0;
            }
        }
        DefSubclassProc(window, message, key, data)
    }
}

pub fn install() {
    // SAFETY: The active window belongs to the calling thread. The callback
    // has static lifetime and carries no pointer to application state.
    unsafe {
        let window = GetActiveWindow();
        if !window.is_null() {
            SetWindowSubclass(window, mode_key, 1, 0);
        }
    }
}

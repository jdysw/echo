//! 低级键盘钩子（`WH_KEYBOARD_LL`）：在独立极轻线程运行，回调只做非阻塞 `PostMessageW` 并立刻放行。
//!
//! 相比 Raw Input（`RIDEV_INPUTSINK`），`WH_KEYBOARD_LL` 位于 Windows Shell `RegisterHotKey` 之前，
//! 可以捕获 `Win+D / Win+E / Win+V / Win+Tab / Win+Shift+S / Win+1–9` 等系统快捷键。
//! 隐私红线不变：只传递虚拟键码与按下/抬起标志给主循环计数，绝不保存顺序或输入内容。

use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG, PostMessageW,
    PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN,
    WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

/// 投递给 daemon 主窗口的键盘事件：`wparam = vk (u8)`，`lparam = is_up (0 / 1)`。
pub const WM_APP_KEY: u32 = WM_APP + 3;

static TARGET: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

pub struct KbdHook {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl KbdHook {
    /// 启动独立钩子线程并挂载 `WH_KEYBOARD_LL`。挂载失败返回 `None`（调用方可回退 Raw Input）。
    pub fn install(target: HWND) -> Option<Self> {
        TARGET.store(target, Ordering::Relaxed);
        let (tx, rx) = mpsc::sync_channel::<Option<u32>>(1);
        let handle = std::thread::Builder::new()
            .name("kbd-hook".into())
            .spawn(move || {
                // SAFETY: 低级键盘钩子不依赖 DLL 注入，hmod 传 null，thread_id 传 0（全局）。
                let hhook: HHOOK = unsafe {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), std::ptr::null_mut(), 0)
                };
                if hhook.is_null() {
                    let _ = tx.send(None);
                    return;
                }
                let tid = unsafe { GetCurrentThreadId() };
                let _ = tx.send(Some(tid));

                let mut msg: MSG = unsafe { std::mem::zeroed() };
                while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {}
                unsafe { UnhookWindowsHookEx(hhook) };
            })
            .ok()?;

        match rx.recv().ok().flatten() {
            Some(thread_id) => Some(KbdHook {
                thread_id,
                join: Some(handle),
            }),
            None => {
                let _ = handle.join();
                None
            }
        }
    }
}

impl Drop for KbdHook {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam != 0 {
        let msg = wparam as u32;
        let is_up = match msg {
            WM_KEYUP | WM_SYSKEYUP => Some(1isize),
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(0isize),
            _ => None,
        };
        if let Some(up) = is_up {
            // SAFETY: code == HC_ACTION 时 lparam 指向有效的 KBDLLHOOKSTRUCT。
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let vk = kb.vkCode;
            if vk > 0 && vk < 0xFF {
                let target = TARGET.load(Ordering::Relaxed);
                if !target.is_null() {
                    unsafe { PostMessageW(target, WM_APP_KEY, vk as WPARAM, up) };
                }
            }
        }
    }
    // 只读观察，永远立刻放行，绝不拦截任何按键
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

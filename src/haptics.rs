//! Small haptic taps for game events.
//!
//! * Android: `View.performHapticFeedback` on the activity's decor view (needs no permission).
//! * iOS:     `UIImpactFeedbackGenerator`.
//! * Web:     `navigator.vibrate` (through the JS plugin in web/index.html).
//! * Desktop: not available, so the setting is hidden.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Haptic {
    /// A line was placed.
    Tick,
    /// A box was completed.
    Bump,
    /// Something bigger: the game ended, or the pieces were launched.
    Thud,
}

/// Can this platform do haptics at all?
pub fn available() -> bool {
    #[cfg(any(target_os = "android", all(target_os = "ios", target_arch = "aarch64")))]
    {
        true
    }
    #[cfg(target_arch = "wasm32")]
    {
        web::AVAILABLE.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(not(any(target_os = "android", target_arch = "wasm32", all(target_os = "ios", target_arch = "aarch64"))))]
    {
        false
    }
}

pub fn play(h: Haptic) {
    #[cfg(target_os = "android")]
    android(h);
    #[cfg(all(target_os = "ios", target_arch = "aarch64"))]
    ios(h);
    #[cfg(target_arch = "wasm32")]
    web::vibrate(match h {
        Haptic::Tick => 8,
        Haptic::Bump => 18,
        Haptic::Thud => 40,
    });
    #[cfg(not(any(target_os = "android", target_arch = "wasm32", all(target_os = "ios", target_arch = "aarch64"))))]
    let _ = h;
}

#[cfg(target_os = "android")]
fn android(h: Haptic) {
    // HapticFeedbackConstants: KEYBOARD_TAP = 3 (light tick), CONTEXT_CLICK = 6, LONG_PRESS = 0 (strongest)
    let constant: i32 = match h {
        Haptic::Tick => 3,
        Haptic::Bump => 6,
        Haptic::Thud => 0,
    };
    use lglass::miniquad::native::android as a;
    // SAFETY: plain JNI calls on the activity miniquad keeps a global reference to; every failure path
    // clears the pending Java exception instead of unwinding into it.
    unsafe {
        let act = a::ACTIVITY;
        if act.is_null() {
            return;
        }
        let env = a::attach_jni_env();
        let clear = |env: *mut a::ndk_sys::JNIEnv| {
            if (**env).ExceptionCheck.unwrap()(env) != 0 {
                (**env).ExceptionClear.unwrap()(env);
            }
        };
        let window = lglass::miniquad::call_object_method!(env, act, "getWindow", "()Landroid/view/Window;");
        clear(env);
        if window.is_null() {
            return;
        }
        let decor = lglass::miniquad::call_object_method!(env, window, "getDecorView", "()Landroid/view/View;");
        clear(env);
        if decor.is_null() {
            return;
        }
        let _ = lglass::miniquad::call_bool_method!(env, decor, "performHapticFeedback", "(I)Z", constant);
        clear(env);
    }
}

#[cfg(all(target_os = "ios", target_arch = "aarch64"))]
fn ios(h: Haptic) {
    use std::ffi::{c_char, c_void};
    #[link(name = "UIKit", kind = "framework")]
    extern "C" {}
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }
    // UIImpactFeedbackStyle: light = 0, medium = 1, heavy = 2
    let style: isize = match h {
        Haptic::Tick => 0,
        Haptic::Bump => 1,
        Haptic::Thud => 2,
    };
    // SAFETY: standard Objective-C message sends with the exact argument/return shapes of these selectors.
    unsafe {
        let cls = objc_getClass(c"UIImpactFeedbackGenerator".as_ptr());
        if cls.is_null() {
            return;
        }
        let send: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let send_style: unsafe extern "C" fn(*mut c_void, *mut c_void, isize) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let alloc = send(cls, sel_registerName(c"alloc".as_ptr()));
        let gen = send_style(alloc, sel_registerName(c"initWithStyle:".as_ptr()), style);
        if gen.is_null() {
            return;
        }
        send(gen, sel_registerName(c"impactOccurred".as_ptr()));
        send(gen, sel_registerName(c"release".as_ptr()));
    }
}

#[cfg(target_arch = "wasm32")]
pub mod web {
    use std::sync::atomic::{AtomicBool, Ordering};
    pub static AVAILABLE: AtomicBool = AtomicBool::new(false);

    #[link(wasm_import_module = "env")]
    extern "C" {
        fn lboxes_vibrate(ms: u32);
    }
    pub fn vibrate(ms: u32) {
        // SAFETY: a plain import with a scalar argument; the JS side ignores it when vibration is unsupported.
        unsafe { lboxes_vibrate(ms) }
    }
    /// Called from JS at start-up when `navigator.vibrate` exists.
    #[no_mangle]
    pub extern "C" fn lboxes_set_haptics(on: u32) {
        AVAILABLE.store(on != 0, Ordering::Relaxed);
    }
}

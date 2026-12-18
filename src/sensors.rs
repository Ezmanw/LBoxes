//! Platform motion sensors → `[gx, gy, gz, ax, ay, az]` (gravity incl. reading in m/s² with the
//! Android/W3C convention "reading is +g along the axis pointing up", plus linear acceleration in g).
//!
//! * Web:     `DeviceMotionEvent` (see web/index.html) calls the exported `lboxes_motion`.
//! * Android: NDK `ASensorManager` accelerometer polled once per frame.
//! * iOS:     `CMMotionManager` device-motion polled once per frame.
//! * Desktop: no sensor → `None`; the app falls back to a virtual tilt (keys / right-drag).

use std::sync::Mutex;

static LATEST: Mutex<Option<[f32; 6]>> = Mutex::new(None);

#[allow(dead_code)]
fn push(v: [f32; 6]) {
    if let Ok(mut l) = LATEST.lock() {
        *l = Some(v);
    }
}

pub fn poll() -> Option<[f32; 6]> {
    #[cfg(target_os = "android")]
    android::pump();
    #[cfg(all(target_os = "ios", target_arch = "aarch64"))]
    ios::pump();
    LATEST.lock().ok().and_then(|mut l| l.take())
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn lboxes_motion(gx: f32, gy: f32, gz: f32, ax: f32, ay: f32, az: f32) {
    push([gx, gy, gz, ax / 9.81, ay / 9.81, az / 9.81]);
}

#[cfg(target_os = "android")]
mod android {
    use super::push;
    use std::ffi::c_void;
    use std::sync::Mutex;

    #[repr(C)]
    struct ASensorEvent {
        version: i32,
        sensor: i32,
        type_: i32,
        reserved0: i32,
        timestamp: i64,
        data: [f32; 16],
        flags: i32,
        reserved1: [i32; 3],
    }
    #[link(name = "android")]
    extern "C" {
        fn ALooper_prepare(opts: i32) -> *mut c_void;
        fn ASensorManager_getInstance() -> *mut c_void;
        fn ASensorManager_getDefaultSensor(m: *mut c_void, t: i32) -> *const c_void;
        fn ASensorManager_createEventQueue(m: *mut c_void, looper: *mut c_void, ident: i32, cb: *const c_void, data: *mut c_void) -> *mut c_void;
        fn ASensorEventQueue_enableSensor(q: *mut c_void, s: *const c_void) -> i32;
        fn ASensorEventQueue_setEventRate(q: *mut c_void, s: *const c_void, usec: i32) -> i32;
        fn ASensorEventQueue_hasEvents(q: *mut c_void) -> i32;
        fn ASensorEventQueue_getEvents(q: *mut c_void, ev: *mut ASensorEvent, count: usize) -> isize;
    }
    struct Q(*mut c_void);
    unsafe impl Send for Q {}
    static QUEUE: Mutex<Option<Q>> = Mutex::new(None);
    static LP: Mutex<[f32; 3]> = Mutex::new([0.0, 9.81, 0.0]);

    pub fn pump() {
        unsafe {
            let mut g = QUEUE.lock().unwrap();
            if g.is_none() {
                let looper = ALooper_prepare(1);
                let mgr = ASensorManager_getInstance();
                let acc = ASensorManager_getDefaultSensor(mgr, 1);
                if mgr.is_null() || acc.is_null() {
                    return;
                }
                let q = ASensorManager_createEventQueue(mgr, looper, 3, std::ptr::null(), std::ptr::null_mut());
                if q.is_null() {
                    return;
                }
                ASensorEventQueue_enableSensor(q, acc);
                ASensorEventQueue_setEventRate(q, acc, 16_000);
                *g = Some(Q(q));
            }
            let q = g.as_ref().unwrap().0;
            let mut ev: ASensorEvent = std::mem::zeroed();
            while ASensorEventQueue_hasEvents(q) > 0 && ASensorEventQueue_getEvents(q, &mut ev, 1) > 0 {
                let a = [ev.data[0], ev.data[1], ev.data[2]];
                let mut lp = LP.lock().unwrap();
                for i in 0..3 {
                    lp[i] += (a[i] - lp[i]) * 0.08;
                }
                push([lp[0], lp[1], lp[2], (a[0] - lp[0]) / 9.81, (a[1] - lp[1]) / 9.81, (a[2] - lp[2]) / 9.81]);
            }
        }
    }
}

#[cfg(all(target_os = "ios", target_arch = "aarch64"))]
mod ios {
    use super::push;
    use std::ffi::{c_char, c_void};
    use std::sync::Mutex;

    #[link(name = "CoreMotion", kind = "framework")]
    extern "C" {}
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Acc {
        x: f64,
        y: f64,
        z: f64,
    }
    struct M(*mut c_void);
    unsafe impl Send for M {}
    static MGR: Mutex<Option<M>> = Mutex::new(None);

    unsafe fn sel(s: &str) -> *mut c_void {
        let c = std::ffi::CString::new(s).unwrap();
        sel_registerName(c.as_ptr())
    }
    pub fn pump() {
        unsafe {
            let send_obj: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
            let send_acc: unsafe extern "C" fn(*mut c_void, *mut c_void) -> Acc = std::mem::transmute(objc_msgSend as *const ());
            let mut g = MGR.lock().unwrap();
            if g.is_none() {
                let cls = objc_getClass(c"CMMotionManager".as_ptr());
                if cls.is_null() {
                    return;
                }
                let m = send_obj(send_obj(cls, sel("alloc")), sel("init"));
                send_obj(m, sel("startDeviceMotionUpdates"));
                *g = Some(M(m));
            }
            let m = g.as_ref().unwrap().0;
            let dm = send_obj(m, sel("deviceMotion"));
            if dm.is_null() {
                return;
            }
            let gr = send_acc(dm, sel("gravity"));
            let ua = send_acc(dm, sel("userAcceleration"));
            // CoreMotion reports gravity (points down); the shared convention is the accelerometer
            // reading (points up) in m/s², hence the negation.
            push([-(gr.x as f32) * 9.81, -(gr.y as f32) * 9.81, -(gr.z as f32) * 9.81, ua.x as f32, ua.y as f32, ua.z as f32]);
        }
    }
}

// ---- web: platform / appearance hints pushed in from JS before `main` -----------------------
use std::sync::atomic::{AtomicU8, Ordering};
static WEB_PLATFORM: AtomicU8 = AtomicU8::new(0);
static WEB_DARK: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 light, 2 dark

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn lboxes_set_platform(p: u32) {
    WEB_PLATFORM.store(p as u8, Ordering::Relaxed);
}
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn lboxes_set_dark(d: u32) {
    WEB_DARK.store(if d != 0 { 2 } else { 1 }, Ordering::Relaxed);
}
pub fn web_platform() -> Option<lglass::Platform> {
    match WEB_PLATFORM.load(Ordering::Relaxed) {
        1 => Some(lglass::Platform::Apple),
        2 => Some(lglass::Platform::Fluent),
        3 => Some(lglass::Platform::Gnome),
        4 => Some(lglass::Platform::Material3),
        _ => None,
    }
}
pub fn web_dark() -> Option<bool> {
    match WEB_DARK.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

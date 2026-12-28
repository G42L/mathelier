//! JNI entry points for `io.github.g42l.mathelier.core.NativeCore`: the document and the
//! plotter, without the CAS. This library runs in the app's own process, so
//! panics are caught and never reach the JVM.

use jni::objects::{JByteBuffer, JIntArray, JObject, JString};
use jni::sys::{jfloat, jfloatArray, jint, jlong, jstring};
use jni::JNIEnv;
use mathelier_core::session::Session;
use mathelier_core::surface::{render, Rgb, Theme};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, PoisonError};

type Shared = Mutex<Session>;

#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_core_NativeCore_create(_env: JNIEnv, _this: JObject) -> jlong {
    Box::into_raw(Box::<Shared>::default()) as jlong
}

/// # Safety
/// `handle` must come from `create` and not be used afterwards.
#[no_mangle]
pub unsafe extern "system" fn Java_io_github_g42l_mathelier_core_NativeCore_destroy(_env: JNIEnv, _this: JObject, handle: jlong) {
    if handle != 0 {
        drop(Box::from_raw(handle as *mut Shared));
    }
}

fn with_session<T>(handle: jlong, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    // SAFETY: the Kotlin side only passes handles from `create` that have not
    // been destroyed; the mutex serializes access.
    let shared = unsafe { (handle as *const Shared).as_ref() }?;
    let mut session = shared.lock().unwrap_or_else(PoisonError::into_inner);
    catch_unwind(AssertUnwindSafe(|| f(&mut session))).ok()
}

#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_core_NativeCore_call(
    mut env: JNIEnv,
    _this: JObject,
    handle: jlong,
    request: JString,
) -> jstring {
    let answer = env
        .get_string(&request)
        .ok()
        .map(String::from)
        .and_then(|r| with_session(handle, |s| s.call(&r)))
        .unwrap_or_else(|| r#"{"error":"internal error"}"#.into());
    env.new_string(answer).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_core_NativeCore_curve(
    env: JNIEnv,
    _this: JObject,
    handle: jlong,
    plot: jlong,
    width: jint,
    height: jint,
) -> jfloatArray {
    let points = with_session(handle, |s| s.document.curve(plot as u64, width.into(), height.into()))
        .unwrap_or_default();
    let filled = env.new_float_array(points.len() as i32).and_then(|array| {
        env.set_float_array_region(&array, 0, &points)?;
        Ok(array.into_raw())
    });
    filled.unwrap_or(std::ptr::null_mut())
}

/// Draws the visible surfaces into a direct buffer of `width * height` RGBA
/// pixels. `colors` holds paper, ink and grid, then the surfaces' colours.
/// Returns the labels as JSON, or null if the arguments make no sense.
#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_core_NativeCore_surfaces(
    env: JNIEnv,
    _this: JObject,
    handle: jlong,
    colors: JIntArray,
    width: jint,
    height: jint,
    smooth: jint,
    density: jfloat,
    buffer: JByteBuffer,
) -> jstring {
    let draw = || -> Option<String> {
        let mut argb = [0; 9];
        env.get_int_array_region(&colors, 0, &mut argb).ok()?;
        let rgb: Vec<Rgb> = argb.iter().map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect();
        let theme = Theme { paper: rgb[0], ink: rgb[1], grid: rgb[2] };
        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        let smooth = usize::try_from(smooth).ok().filter(|n| (1..=3).contains(n))?;
        let size = w.checked_mul(h)?.checked_mul(4)?;
        if w == 0 || h == 0 || env.get_direct_buffer_capacity(&buffer).ok()? < size {
            return None;
        }
        // Drawing takes a while; the document stays free in the meantime.
        let scene = with_session(handle, |s| s.document.scene(&rgb[3..]))?;
        let address = env.get_direct_buffer_address(&buffer).ok()?;
        // SAFETY: the buffer holds at least `size` bytes, and the Kotlin side
        // keeps it and leaves it alone until this call returns.
        let out = unsafe { std::slice::from_raw_parts_mut(address, size) };
        let labels = catch_unwind(AssertUnwindSafe(|| render(&scene, &theme, w, h, smooth, density, out)));
        serde_json::to_string(&labels.ok()?).ok()
    };
    match draw() {
        Some(text) => env.new_string(text).map_or(std::ptr::null_mut(), |s| s.into_raw()),
        None => std::ptr::null_mut(),
    }
}

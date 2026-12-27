//! JNI entry points for `dev.quire.core.NativeCore`: the document and the
//! plotter, without the CAS. This library runs in the app's own process, so
//! panics are caught and never reach the JVM.

use jni::objects::{JObject, JString};
use jni::sys::{jfloatArray, jint, jlong, jstring};
use jni::JNIEnv;
use quire_core::session::Session;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, PoisonError};

type Shared = Mutex<Session>;

#[no_mangle]
pub extern "system" fn Java_dev_quire_core_NativeCore_create(_env: JNIEnv, _this: JObject) -> jlong {
    Box::into_raw(Box::<Shared>::default()) as jlong
}

/// # Safety
/// `handle` must come from `create` and not be used afterwards.
#[no_mangle]
pub unsafe extern "system" fn Java_dev_quire_core_NativeCore_destroy(_env: JNIEnv, _this: JObject, handle: jlong) {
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
pub extern "system" fn Java_dev_quire_core_NativeCore_call(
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
pub extern "system" fn Java_dev_quire_core_NativeCore_curve(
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

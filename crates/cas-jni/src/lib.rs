//! JNI entry point for `dev.quire.cas.NativeCas`. A Rust panic must never
//! unwind into the JVM, so every failure becomes a JSON error instead.

use cas_core::{CasEngine, CasError, Evaluation};
use cas_giac::GiacEngine;
use jni::objects::{JObject, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

#[no_mangle]
pub extern "system" fn Java_dev_quire_cas_NativeCas_evaluate(
    mut env: JNIEnv,
    _this: JObject,
    expression: JString,
    limit_millis: jlong,
) -> jstring {
    let result: Result<Evaluation, CasError> = catch_unwind(AssertUnwindSafe(|| {
        let input: String = env
            .get_string(&expression)
            .map_err(|e| CasError::InvalidInput(e.to_string()))?
            .into();
        GiacEngine.evaluate(&input, Duration::from_millis(limit_millis.max(0) as u64))
    }))
    .unwrap_or(Err(CasError::Crashed));

    let json = serde_json::to_string(&result).expect("these types always serialize");
    env.new_string(json).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

//! JNI entry point for `io.github.g42l.mathelier.cas.NativeCas`. A Rust panic must never
//! unwind into the JVM, so every failure becomes a JSON error instead.

use cas_core::{CasEngine, CasError, Evaluation};
use cas_giac::GiacEngine;
use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

#[no_mangle]
pub extern "system" fn Java_io_github_g42l_mathelier_cas_NativeCas_evaluate(
    mut env: JNIEnv,
    _this: JObject,
    setup: JObjectArray,
    expression: JString,
    limit_millis: jlong,
) -> jstring {
    let result: Result<Evaluation, CasError> = catch_unwind(AssertUnwindSafe(|| {
        let bad = |e: jni::errors::Error| CasError::InvalidInput(e.to_string());
        let input: String = env.get_string(&expression).map_err(bad)?.into();
        let mut definitions = Vec::new();
        for i in 0..env.get_array_length(&setup).map_err(bad)? {
            let item = JString::from(env.get_object_array_element(&setup, i).map_err(bad)?);
            definitions.push(env.get_string(&item).map_err(bad)?.into());
        }
        GiacEngine.evaluate(&definitions, &input, Duration::from_millis(limit_millis.max(0) as u64))
    }))
    .unwrap_or(Err(CasError::Crashed));

    let json = serde_json::to_string(&result).expect("these types always serialize");
    env.new_string(json).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

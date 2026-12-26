use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_ir_zoro_yadet_Core_call<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    data_dir: JString<'local>,
    request: JString<'local>,
) -> jstring {
    let dir: String = env.get_string(&data_dir).map(Into::into).unwrap_or_default();
    let req: String = env.get_string(&request).map(Into::into).unwrap_or_default();
    // A panic must not unwind into the JVM.
    let out = std::panic::catch_unwind(|| crate::api::call(&dir, &req))
        .unwrap_or_else(|_| r#"{"error":"internal error"}"#.to_string());
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

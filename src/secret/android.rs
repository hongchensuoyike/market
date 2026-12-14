//! Android's half of the credential store: the token is sealed by a key the Android Keystore
//! keeps and never hands out, and the sealed bytes sit in the app's private sandbox beside
//! `r2.json`.
//!
//! The Keystore is a Java API, so the cryptography is a small Kotlin helper
//! (`android/src/dev/market/MarketSecrets.kt`): `seal` encrypts with a non-exportable
//! AES-256-GCM key, `open` decrypts, `erase` drops the key. This module reaches that helper over
//! JNI. Rune has no credential store on Android (`CredentialError::Unsupported`), so the app owns
//! this seam. When the VM or the helper is missing (an older APK, a process that never loaded the
//! library) the store is unavailable rather than faked: the token is then only kept for the
//! session, and the form comes back on the next launch.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_void};
use std::io;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

use jni_sys::{
    JNI_EDETACHED, JNI_OK, JNI_VERSION_1_6, JNIEnv, JavaVM, _jmethodID, _jobject, jbyte, jbyteArray,
    jclass, jmethodID, jobject, jsize, jstring,
};

use super::Token;
use crate::store;

/// The sealed token: the twelve-byte GCM IV, the ciphertext and its tag.
const FILE: &str = "r2.secret";

/// The process's Java VM, from `JNI_OnLoad`.
static VM: AtomicPtr<JavaVM> = AtomicPtr::new(ptr::null_mut());
/// `dev/market/MarketSecrets`, as a global reference.
static HELPER: AtomicPtr<_jobject> = AtomicPtr::new(ptr::null_mut());
static SEAL: AtomicPtr<_jmethodID> = AtomicPtr::new(ptr::null_mut());
static OPEN: AtomicPtr<_jmethodID> = AtomicPtr::new(ptr::null_mut());
static ERASE: AtomicPtr<_jmethodID> = AtomicPtr::new(ptr::null_mut());

/// Keep the Java VM and bind the Kotlin helper.
///
/// `JNI_OnLoad` runs with the class loader that called `System.loadLibrary`, the one context in
/// which `FindClass` finds an app class; a worker thread attached later would only see the boot
/// class loader.
pub fn on_load(vm: *mut c_void) {
    VM.store(vm.cast::<JavaVM>(), Ordering::Release);
    let _ = with_env(|env| unsafe { bind(env) });
}

unsafe fn bind(env: *mut JNIEnv) {
    // SAFETY: `env` is a valid `JNIEnv*` for this thread.
    unsafe {
        let Some(find) = (**env).FindClass else {
            return;
        };
        let class = find(env, c"dev/market/MarketSecrets".as_ptr());
        if class.is_null() {
            clear(env);
            return;
        }
        let seal = static_id(
            env,
            class,
            c"seal",
            c"(Ljava/lang/String;Ljava/lang/String;)[B",
        );
        let open = static_id(
            env,
            class,
            c"open",
            c"(Ljava/lang/String;[B)Ljava/lang/String;",
        );
        let erase = static_id(env, class, c"erase", c"(Ljava/lang/String;)V");
        if let (Some(seal), Some(open), Some(erase), Some(new_ref)) =
            (seal, open, erase, (**env).NewGlobalRef)
        {
            let global = new_ref(env, class);
            if !global.is_null() {
                // The method ids are stable for the process; the global reference is what keeps
                // the loaded dex alive for the calls made from a worker thread.
                SEAL.store(seal, Ordering::Release);
                OPEN.store(open, Ordering::Release);
                ERASE.store(erase, Ordering::Release);
                HELPER.store(global, Ordering::Release);
            }
        }
        delete_local(env, class);
    }
}

/// The stored token, or `None` when there is no sealed file or the Keystore cannot open it.
pub fn load() -> Option<Token> {
    let bytes = std::fs::read(path()?).ok()?;
    let json = open(&bytes)?;
    serde_json::from_str(&json).ok()
}

/// Seal the token and write it into the app's private sandbox. The account is not part of the
/// file: a device has one token.
pub fn save(_account: &str, token: &Token) -> io::Result<()> {
    let json = serde_json::to_string(token).map_err(io::Error::other)?;
    let sealed = seal(&json)
        .ok_or_else(|| io::Error::other("the Android Keystore did not seal the token"))?;
    let path = path().ok_or_else(|| io::Error::other("no data directory"))?;
    store::write_atomic_bytes(&path, &sealed)
}

/// Drop the sealed file and the key that opens it.
pub fn forget() -> io::Result<()> {
    let Some(path) = path() else {
        return Ok(());
    };
    // The key goes first: a sealed file whose key is gone is unreadable, while a sealed file left
    // beside a live key is still a secret.
    erase();
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn path() -> Option<std::path::PathBuf> {
    store::data_dir().map(|dir| dir.join(FILE))
}

/// `MarketSecrets.seal(name, plain)`: the IV followed by the sealed bytes.
fn seal(plain: &str) -> Option<Vec<u8>> {
    let method = SEAL.load(Ordering::Acquire);
    with_env(|env| unsafe {
        let class = HELPER.load(Ordering::Acquire);
        if class.is_null() || method.is_null() {
            return None;
        }
        let name = java_string(env, super::SERVICE)?;
        let text = java_string(env, plain)?;
        let call = (**env).CallStaticObjectMethod?;
        let sealed = call(env, class, method, name, text);
        delete_local(env, name);
        delete_local(env, text);
        let bytes = take_bytes(env, sealed);
        delete_local(env, sealed);
        clear(env);
        bytes
    })?
}

/// `MarketSecrets.open(name, sealed)`: the plaintext, or `None` when the key cannot open it.
fn open(sealed: &[u8]) -> Option<String> {
    let method = OPEN.load(Ordering::Acquire);
    with_env(|env| unsafe {
        let class = HELPER.load(Ordering::Acquire);
        if class.is_null() || method.is_null() {
            return None;
        }
        let name = java_string(env, super::SERVICE)?;
        let array = java_bytes(env, sealed)?;
        let call = (**env).CallStaticObjectMethod?;
        let text = call(env, class, method, name, array);
        delete_local(env, name);
        delete_local(env, array);
        let plain = take_string(env, text);
        delete_local(env, text);
        clear(env);
        plain
    })?
}

/// `MarketSecrets.erase(name)`: drop the key when the device can.
fn erase() {
    let method = ERASE.load(Ordering::Acquire);
    let _ = with_env(|env| unsafe {
        let class = HELPER.load(Ordering::Acquire);
        if class.is_null() || method.is_null() {
            return;
        }
        let Some(name) = java_string(env, super::SERVICE) else {
            return;
        };
        if let Some(call) = (**env).CallStaticVoidMethod {
            call(env, class, method, name);
        }
        delete_local(env, name);
        clear(env);
    });
}

/// Runs `f` with a `JNIEnv*` attached to this thread, detaching it again when this call was the
/// one that attached it.
fn with_env<R>(f: impl FnOnce(*mut JNIEnv) -> R) -> Option<R> {
    let vm = VM.load(Ordering::Acquire);
    if vm.is_null() {
        return None;
    }
    let mut env: *mut c_void = ptr::null_mut();
    // SAFETY: `vm` is the process's JavaVM from `JNI_OnLoad`, which outlives every call.
    let rc = unsafe {
        let get = (**vm).GetEnv?;
        get(vm, &mut env, JNI_VERSION_1_6)
    };
    let _detach = if rc == JNI_EDETACHED {
        // SAFETY: attaching this thread to `vm` writes a valid `JNIEnv*` into `env`.
        let rc = unsafe {
            let attach = (**vm).AttachCurrentThread?;
            attach(vm, &mut env, ptr::null_mut())
        };
        if rc != JNI_OK || env.is_null() {
            return None;
        }
        Some(Detach(vm))
    } else if rc == JNI_OK && !env.is_null() {
        None
    } else {
        return None;
    };
    Some(f(env.cast::<JNIEnv>()))
}

struct Detach(*mut JavaVM);

impl Drop for Detach {
    fn drop(&mut self) {
        // SAFETY: `self.0` is the process's JavaVM, and this thread is the one that attached.
        unsafe {
            if let Some(detach) = (**self.0).DetachCurrentThread {
                let _ = detach(self.0);
            }
        }
    }
}

/// A static method id, or `None` when the helper lacks it. The failed lookup's
/// `NoSuchMethodError` is cleared so the next JNI call never runs with one pending.
unsafe fn static_id(env: *mut JNIEnv, class: jclass, name: &CStr, sig: &CStr) -> Option<jmethodID> {
    // SAFETY: `env` and `class` are live references.
    unsafe {
        let get = (**env).GetStaticMethodID?;
        let id = get(env, class, name.as_ptr(), sig.as_ptr());
        clear(env);
        (!id.is_null()).then_some(id)
    }
}

unsafe fn java_string(env: *mut JNIEnv, text: &str) -> Option<jstring> {
    // SAFETY: `env` is a valid `JNIEnv*`; the UTF-16 buffer outlives the call.
    unsafe {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        let new = (**env).NewString?;
        let string = new(env, utf16.as_ptr(), utf16.len() as jsize);
        if string.is_null() {
            clear(env);
            return None;
        }
        Some(string)
    }
}

unsafe fn java_bytes(env: *mut JNIEnv, bytes: &[u8]) -> Option<jbyteArray> {
    // SAFETY: `env` is a valid `JNIEnv*`; the bytes are copied into the array.
    unsafe {
        let raw: Vec<jbyte> = bytes.iter().map(|byte| *byte as jbyte).collect();
        let new = (**env).NewByteArray?;
        let array = new(env, raw.len() as jsize);
        if array.is_null() {
            clear(env);
            return None;
        }
        let region = (**env).SetByteArrayRegion?;
        region(env, array, 0, raw.len() as jsize, raw.as_ptr());
        Some(array)
    }
}

unsafe fn take_bytes(env: *mut JNIEnv, array: jbyteArray) -> Option<Vec<u8>> {
    if array.is_null() {
        return None;
    }
    // SAFETY: `array` is a live `byte[]`; the region is copied out of it.
    unsafe {
        let length = (**env).GetArrayLength?;
        let len = length(env, array);
        if len < 0 {
            return None;
        }
        let mut raw = vec![0 as jbyte; len as usize];
        let region = (**env).GetByteArrayRegion?;
        region(env, array, 0, len, raw.as_mut_ptr());
        Some(raw.into_iter().map(|byte| byte as u8).collect())
    }
}

unsafe fn take_string(env: *mut JNIEnv, text: jstring) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: `text` is a live string; the characters are read while the reference is held.
    unsafe {
        let length = (**env).GetStringLength?;
        let len = length(env, text);
        let chars = (**env).GetStringChars?;
        let chars = chars(env, text, ptr::null_mut());
        if chars.is_null() {
            clear(env);
            return None;
        }
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(chars, len as usize));
        if let Some(release) = (**env).ReleaseStringChars {
            release(env, text, chars);
        }
        Some(value)
    }
}

unsafe fn delete_local(env: *mut JNIEnv, object: jobject) {
    if object.is_null() {
        return;
    }
    // SAFETY: `object` is a local reference this thread owns.
    unsafe {
        if let Some(delete) = (**env).DeleteLocalRef {
            delete(env, object);
        }
    }
}

/// Clear a pending Java exception: CheckJNI aborts the process when the next JNI call runs with
/// one pending.
unsafe fn clear(env: *mut JNIEnv) {
    if env.is_null() {
        return;
    }
    // SAFETY: `env` is a valid `JNIEnv*`.
    unsafe {
        if let Some(check) = (**env).ExceptionCheck
            && check(env) != 0
            && let Some(clear) = (**env).ExceptionClear
        {
            clear(env);
        }
    }
}

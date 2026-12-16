//! macOS: authorize each read of the saved R2 token with Touch ID (LocalAuthentication).
//!
//! The login keychain's own access dialog only accepts the account password. A Touch ID
//! protected keychain item would need the Data Protection Keychain and an Apple-issued
//! entitlement, which an ad-hoc local build does not have. So the token stays in the login
//! keychain and LocalAuthentication gates the read with the system Touch ID prompt (with the
//! account password as the system's own fallback). A stable code-signing identity keeps the
//! keychain's "Always Allow" grant across rebuilds, so no password dialog appears on launch.
#![allow(unsafe_code)]

use std::sync::mpsc;

use block2::RcBlock;
use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::NSString;

// The linker must load the framework so the Objective-C class can be found at runtime.
#[link(name = "LocalAuthentication", kind = "framework")]
unsafe extern "C" {}

/// The policy that asks for Touch ID and lets the user fall back to the account password.
const DEVICE_OWNER_AUTHENTICATION: usize = 2;

/// True when the person authorized this launch. If LocalAuthentication cannot evaluate any
/// policy (no Touch ID and no password method available), leave access to the Keychain's own
/// protection instead of locking the app out.
pub(super) fn confirm_access() -> bool {
    let Some(class) = AnyClass::get(c"LAContext") else {
        return true;
    };
    // SAFETY: the class is the live LAContext class; every message uses its documented
    // selector, the context is released once at the end, and the reply block only sends a
    // bool over a channel that outlives the call until the synchronous receive returns.
    unsafe {
        let context: *mut AnyObject = msg_send![class, new];
        if context.is_null() {
            return true;
        }
        let mut error: *mut AnyObject = std::ptr::null_mut();
        let can: Bool = msg_send![
            context,
            canEvaluatePolicy: DEVICE_OWNER_AUTHENTICATION,
            error: &mut error
        ];
        if !can.as_bool() {
            let _: () = msg_send![context, release];
            return true;
        }
        let reason = NSString::from_str(crate::t!("sync.touch_id"));
        let (tx, rx) = mpsc::channel();
        let reply = RcBlock::new(move |success: Bool, _error: *mut AnyObject| {
            let _ = tx.send(success.as_bool());
        });
        let _: () = msg_send![
            context,
            evaluatePolicy: DEVICE_OWNER_AUTHENTICATION,
            localizedReason: &*reason,
            reply: &*reply
        ];
        let allowed = rx.recv().unwrap_or(false);
        let _: () = msg_send![context, release];
        allowed
    }
}

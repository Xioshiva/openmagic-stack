//! The engine as a C library with four functions, for every language that can call one.
//! `include/rules.h` declares them, `docs/HOST.md` lists the requests, and `bindings/` has
//! examples. This is the only crate with unsafe code.

use rules_host::Host;
use std::ffi::{c_char, CStr, CString};
use std::panic::catch_unwind;
use std::sync::{Mutex, PoisonError};

/// A host that threads can share. They wait for each other.
pub struct RulesHost(Mutex<Host>);

/// A new host with all cards. Null if that fails. Give it back with [`rules_free`].
#[no_mangle]
pub extern "C" fn rules_new() -> *mut RulesHost {
    let new = catch_unwind(|| Box::new(RulesHost(Mutex::new(Host::new()))));
    new.map_or(std::ptr::null_mut(), Box::into_raw)
}

/// Answers a request, a JSON text in UTF-8. Give the answer back with [`rules_free_text`].
///
/// # Safety
///
/// `host` is from [`rules_new`] and not given back yet. `request` is a text that ends with
/// a zero. Either of them may also be null, which gives an error as the answer.
#[no_mangle]
pub unsafe extern "C" fn rules_handle(host: *const RulesHost, request: *const c_char) -> *mut c_char {
    let answer = if host.is_null() || request.is_null() {
        bad_request("the host or the request is null")
    } else {
        // SAFETY: the caller promises that both are what they should be.
        let (host, request) = unsafe { (&*host, CStr::from_ptr(request)) };
        match request.to_str() {
            // A mistake in the engine ends up in the answer and leaves the host usable.
            Ok(text) => host.0.lock().unwrap_or_else(PoisonError::into_inner).handle(text),
            Err(_) => bad_request("the request is not UTF-8"),
        }
    };
    // JSON has no zero in it.
    CString::new(answer).unwrap_or_default().into_raw()
}

fn bad_request(message: &str) -> String {
    format!(r#"{{"type":"error","code":"bad_request","message":"{message}"}}"#)
}

/// Gives back an answer of [`rules_handle`].
///
/// # Safety
///
/// `text` is from [`rules_handle`] and not given back yet, or null.
#[no_mangle]
pub unsafe extern "C" fn rules_free_text(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: it comes from `CString::into_raw`.
        drop(unsafe { CString::from_raw(text) });
    }
}

/// Gives back a host with all its games.
///
/// # Safety
///
/// `host` is from [`rules_new`] and not given back yet, or null. Nobody uses it any more.
#[no_mangle]
pub unsafe extern "C" fn rules_free(host: *mut RulesHost) {
    if !host.is_null() {
        // SAFETY: it comes from `Box::into_raw`.
        drop(unsafe { Box::from_raw(host) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn ask(host: *const RulesHost, request: &CStr) -> String {
        let answer = rules_handle(host, request.as_ptr());
        let text = CStr::from_ptr(answer).to_str().unwrap().to_string();
        rules_free_text(answer);
        text
    }

    #[test]
    fn answers_and_survives_bad_calls() {
        unsafe {
            let host = rules_new();
            assert!(ask(host, c"{\"type\": \"hello\"}").contains("\"engine\""));
            assert!(ask(host, c"what").contains("bad_request"));
            assert!(ask(host, c"\xff").contains("UTF-8"));
            assert!(ask(std::ptr::null(), c"{}").contains("null"));
            rules_free_text(std::ptr::null_mut());
            rules_free(host);
            rules_free(std::ptr::null_mut());
        }
    }
}

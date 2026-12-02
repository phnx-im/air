// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Zero-copy byte buffers from Rust to Dart.
//!
//! An FRB call takes a [`BytesPort`] and returns its typed result through FRB as usual. The bytes
//! are posted to the port as an unmodifiable external `Uint8List`, which the VM creates around the
//! Rust memory without copying.
//!
//! The VM drops the owner in a finalizer, at the first GC after the `Uint8List` is unreachable, or
//! if the message is never delivered. A shared owner like `Arc` only gives up its reference.

use std::{ffi::c_void, sync::Arc};

use dart_sys::{
    _Dart_CObject__bindgen_ty_1, _Dart_CObject__bindgen_ty_1__bindgen_ty_5, Dart_CObject,
    Dart_CObject_Type_Dart_CObject_kUnmodifiableExternalTypedData,
    Dart_TypedData_Type_Dart_TypedData_kUint8,
};
use flutter_rust_bridge::frb;

/// Destination for a zero-copy buffer, the native id of a Dart `SendPort`.
///
/// A call taking a port returns whether it sent the bytes. Dart waits for a message only if it did.
///
/// Only constructed by `withBytes` in Dart.
pub struct BytesPort {
    pub port: i64,
}

/// Byte owner whose memory can be lent to Dart without copying.
///
/// # Safety
///
/// The bytes live on the heap and neither move nor change while the owner lives, even when the
/// owner itself is moved.
pub(crate) unsafe trait DartBytesOwner: Send + 'static {
    fn bytes(&self) -> &[u8];
}

// SAFETY: the slice is a separate heap allocation that is never mutated through the box
unsafe impl DartBytesOwner for Box<[u8]> {
    fn bytes(&self) -> &[u8] {
        self
    }
}

// SAFETY: the slice is a separate heap allocation and immutable while shared
unsafe impl DartBytesOwner for Arc<[u8]> {
    fn bytes(&self) -> &[u8] {
        self
    }
}

impl BytesPort {
    /// Posts `owner`'s bytes as an unmodifiable external `Uint8List`.
    ///
    /// Returns whether the bytes were posted. If so, the VM owns `owner` and drops it in a
    /// finalizer once the Dart view is collected, or when the message is never delivered. Otherwise
    /// `owner` is dropped here.
    #[frb(ignore)]
    pub(crate) fn send<T: DartBytesOwner>(&self, owner: T) -> bool {
        post_bytes(self.port, owner)
    }

    /// Sends `bytes` as an exactly sized boxed slice.
    ///
    /// Reallocates if `bytes` has spare capacity, so the size reported to the VM is the memory
    /// held. Returns whether the bytes were posted.
    #[frb(ignore)]
    pub(crate) fn send_vec(&self, bytes: Vec<u8>) -> bool {
        self.send(bytes.into_boxed_slice())
    }

    /// Sends `bytes` if any, see [`Self::send_vec`]. Returns whether bytes were posted.
    #[frb(ignore)]
    pub(crate) fn send_vec_opt(&self, bytes: Option<Vec<u8>>) -> bool {
        bytes.is_some_and(|bytes| self.send_vec(bytes))
    }
}

fn post_bytes<T: DartBytesOwner>(port: i64, owner: T) -> bool {
    // Ownership must be released before post: VM might run finalizer on another thread at any time
    // once it succeeds.
    let peer = Box::into_raw(Box::new(owner));
    // SAFETY: `peer` stays valid until the post hands it to the VM
    let bytes = unsafe { (*peer).bytes() };
    let (data, length) = (bytes.as_ptr().cast_mut(), bytes.len() as isize);

    let mut message = Dart_CObject {
        type_: Dart_CObject_Type_Dart_CObject_kUnmodifiableExternalTypedData,
        value: _Dart_CObject__bindgen_ty_1 {
            as_external_typed_data: _Dart_CObject__bindgen_ty_1__bindgen_ty_5 {
                type_: Dart_TypedData_Type_Dart_TypedData_kUint8,
                length,
                data,
                peer: peer.cast(),
                callback: Some(finalize::<T>),
            },
        },
    };

    let posted = post(port, &mut message);
    if !posted {
        // SAFETY: the VM did not take `peer`
        drop(unsafe { Box::from_raw(peer) });
    }
    posted
}

fn post(port: i64, message: &mut Dart_CObject) -> bool {
    // SAFETY: the DL table is written once by FRB's init, before any port exists
    let Some(post_cobject) = (unsafe { dart_sys::Dart_PostCObject_DL }) else {
        return false;
    };
    // SAFETY: `message` is a valid CObject for the duration of the call
    unsafe { post_cobject(port, message) }
}

unsafe extern "C" fn finalize<T>(_isolate_callback_data: *mut c_void, peer: *mut c_void) {
    // SAFETY: the VM passes back the `peer` from `post_bytes` exactly once
    drop(unsafe { Box::from_raw(peer.cast::<T>()) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_post_drops_owner() {
        let bytes: Arc<[u8]> = Arc::from(vec![1, 2, 3]);
        let port = BytesPort { port: 0 };
        assert!(!port.send(bytes.clone()));
        assert_eq!(Arc::strong_count(&bytes), 1);
    }
}

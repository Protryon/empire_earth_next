//! Live bitmap controls retain the active bitmap for queries and updates.
//! The display copy and its location belong only to the original drawing replay.

use core::ffi::c_void;

use crate::obj::{EeUiHostFn, EeUiOp as Op, Host};

/// `UIBitmap`'s members (`include/lle/UIBitmap.h`), the C++ class's private base.
#[repr(C)]
#[allow(non_snake_case)]
#[derive(Debug)]
pub struct EeUiBitmapFields {
    /// The host of the calls out (its object is the record).
    pub mBitmapHost: EeUiHostFn,
    /// The control's top left as of the last `CopyData` (x, y).
    #[cfg(test)]
    pub mLocation: [f32; 2],
    /// The bitmap (`GEBitmap*`, referenced; NULL for none).
    pub mBitmap: *mut c_void,
    /// The bitmap as of the last `CopyData` (referenced), drawn.
    #[cfg(test)]
    pub mCopiedBitmap: *mut c_void,
}

/// UIBitmap's inward calls.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiBitmapCall {
    /// The constructor's part after `UIControl`'s: the bitmap `a` (referenced when not NULL), no copy.
    Init = 1,
    /// The destructor: release the active bitmap.
    Release = 2,
    /// `CopyData()` -> the base's result.
    #[cfg(test)]
    CopyData = 3,
    /// `DrawPolygons()` -> the last draw's result.
    #[cfg(test)]
    DrawPolygons = 4,
    /// `DrawTextA()` -> the base's result.
    #[cfg(test)]
    DrawText = 5,
    /// `SetBitmap(a)`: the old one released, `a` referenced (the original's: never NULL), the control dirty.
    SetBitmap = 6,
}

fn read<R>(p: *mut EeUiBitmapFields, get: impl FnOnce(&EeUiBitmapFields) -> R) -> R {
    // SAFETY: a live record (the callers' contract); the copy ends before any call out
    let r = unsafe { &*p };
    get(r)
}

/// One of UIBitmap's methods on its record.
///
/// # Safety
/// `p` is a live record (a C++ `UIBitmap`'s base; for `Init`, its storage); the host's objects are live.
pub unsafe fn bitmap_call(p: *mut EeUiBitmapFields, host: EeUiHostFn, call: EeUiBitmapCall, a: isize) -> isize {
    type C = EeUiBitmapCall;
    if call == C::Init {
        // SAFETY: the contract (the record's storage)
        unsafe {
            (*p).mBitmapHost = host;
            (*p).mBitmap = a as *mut c_void;
            #[cfg(test)]
            {
                (*p).mLocation = [0.0, 0.0];
                (*p).mCopiedBitmap = core::ptr::null_mut();
            }
        }
        if a != 0 {
            Host::new(p.cast(), host).op(Op::BitmapReference, a, 0, 0, 0);
        }
        return 0;
    }
    let (h, bmp) = read(p, |r| (Host::new(p.cast(), r.mBitmapHost), r.mBitmap));
    #[cfg(test)]
    let copied = read(p, |r| r.mCopiedBitmap);
    match call {
        C::Init => 0,
        C::Release => {
            if !bmp.is_null() {
                h.op(Op::BitmapRelease, bmp as isize, 0, 0, 0);
            }
            #[cfg(test)]
            if !copied.is_null() {
                h.op(Op::BitmapRelease, copied as isize, 0, 0, 0);
            }
            0
        }
        #[cfg(test)]
        C::CopyData => {
            let r = h.op(Op::BaseCopyData, 0, 0, 0, 0);
            let copied = read(p, |r| r.mCopiedBitmap);
            if !copied.is_null() {
                h.op(Op::BitmapRelease, copied as isize, 0, 0, 0);
            }
            let bmp = read(p, |r| r.mBitmap);
            let next = if !bmp.is_null() {
                let rect = h.rect();
                // SAFETY: the contract; no call out holds the record
                unsafe { (*p).mLocation = [rect.left, rect.top] };
                bmp
            } else {
                core::ptr::null_mut()
            };
            // SAFETY: as above
            unsafe { (*p).mCopiedBitmap = next };
            if !next.is_null() {
                h.op(Op::BitmapReference, next as isize, 0, 0, 0);
            }
            r
        }
        #[cfg(test)]
        C::DrawPolygons => {
            let mut r = h.op(Op::BaseDrawPolygons, 0, 0, 0, 0);
            let copied = read(p, |r| r.mCopiedBitmap);
            if !copied.is_null() {
                // SAFETY: the contract
                let loc = unsafe { (*p).mLocation };
                crate::geometry::bitmap_set_location(copied as isize, loc[0], loc[1], || {
                    h.op_f(Op::BitmapSetLocation, copied as isize, 0, 0, 0, &mut [loc[0], loc[1], 0.0, 0.0])
                });
                r = h.op(Op::BitmapDraw, copied as isize, 0, 0, 0);
            }
            r
        }
        #[cfg(test)]
        C::DrawText => h.op(Op::BaseDrawText, 0, 0, 0, 0),
        C::SetBitmap => {
            if !bmp.is_null() {
                h.op(Op::BitmapRelease, bmp as isize, 0, 0, 0);
            }
            // SAFETY: the contract
            unsafe { (*p).mBitmap = a as *mut c_void };
            h.op(Op::BitmapReference, a, 0, 0, 0);
            h.op(Op::SetDirty, 1, 0, 0, 0);
            0
        }
    }
}

// ---- the C ABI

/// One of UIBitmap's methods ([`EeUiBitmapCall`]); `host` is read by `Init` only.
pub fn ee_ui_bitmap_call(rec: &mut EeUiBitmapFields, host: EeUiHostFn, call: EeUiBitmapCall, a: isize) -> isize {
    // SAFETY: the contract
    unsafe { bitmap_call(rec, host, call, a) }
}

#[cfg(test)]
#[path = "mediaobj_tests.rs"]
mod tests;

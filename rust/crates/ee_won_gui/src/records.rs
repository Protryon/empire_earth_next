//! The plain members of the WONGUI classes as `#[repr(C)]` records (the data records pass, R6 WON GUI round 42).
//!
//! Each record is a base of its C++ class (after the class's other bases), with the C++ members' names, so the C++
//! keeps its direct member access and the Rust objects read and write the fields typed, in place. This module
//! declares only types and constants (its header, `rust/won_gui/records.h`, has no functions): a class header
//! includes it without depending on any FFI change. The C++ asserts each record's offset in its class.
#![allow(non_snake_case)]

/// The offset of ListItem's record ([`EeWonListItemRec`]) in a C++ `ListItem` (after RefCount's vtable pointer and
/// count).
pub const EE_WON_LIST_ITEM_AT: usize = 16;

/// ListItem's members (`class ListItem : public RefCount, public EeWonListItemRec`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeWonListItemRec {
    pub mSelected: bool,
    pub mSelectable: bool,
    pub mTop: i32,
    pub mWidth: i32,
    pub mHeight: i32,
}

/// The record of the game's list item `item` (a `ListItem*`).
pub fn list_item(item: isize) -> *mut EeWonListItemRec {
    (item as usize).wrapping_add(EE_WON_LIST_ITEM_AT) as *mut EeWonListItemRec
}

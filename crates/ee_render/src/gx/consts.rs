//! The DirectX 7 constants GX uses (include/gx/GX.h has them as macros and enums: not in the generated header).

use crate::gx::abi::GxResult;

pub const GX_OK: GxResult = 0;
pub const GXERR_GENERIC: GxResult = 0x8000_4005u32 as GxResult;
pub const GXERR_INVALIDPARAMS: GxResult = 0x8007_0057u32 as GxResult;
pub const GXERR_OUTOFMEMORY: GxResult = 0x8007_000Eu32 as GxResult;
pub const GXERR_UNSUPPORTED: GxResult = 0x8000_4001u32 as GxResult;
pub const GXERR_NOTLOCKED: GxResult = (0x8876_0000u32 | 584) as GxResult;
pub const GXERR_NOTFOUND: GxResult = (0x8876_0000u32 | 255) as GxResult;
pub const GXENUMRET_CANCEL: GxResult = 0;
pub const GXENUMRET_OK: GxResult = 1;

pub const GXSD_CAPS: u32 = 0x0000_0001;
pub const GXSD_HEIGHT: u32 = 0x0000_0002;
pub const GXSD_WIDTH: u32 = 0x0000_0004;
pub const GXSD_PIXELFORMAT: u32 = 0x0000_1000;
pub const GXSD_CKSRCBLT: u32 = 0x0001_0000;
pub const GXSD_MIPMAPCOUNT: u32 = 0x0002_0000;

pub const GXSCAPS_FLIP: u32 = 0x0000_0010;
pub const GXSCAPS_PRIMARYSURFACE: u32 = 0x0000_0200;
pub const GXSCAPS_TEXTURE: u32 = 0x0000_1000;
pub const GXSCAPS_3DDEVICE: u32 = 0x0000_2000;
pub const GXSCAPS_ZBUFFER: u32 = 0x0002_0000;
pub const GXSCAPS_MIPMAP: u32 = 0x0040_0000;

pub const GXPF_ALPHAPIXELS: u32 = 0x0000_0001;
pub const GXPF_RGB: u32 = 0x0000_0040;
pub const GXPF_ZBUFFER: u32 = 0x0000_0400;

pub const GXBLT_COLORFILL: u32 = 0x0000_0400;
pub const GXBLT_KEYSRC: u32 = 0x0000_8000;
pub const GXFLIP_NOVSYNC: u32 = 0x0000_0008;
pub const GXLOCK_WRITEONLY: u32 = 0x0000_0020;
pub const GXLOCK_DISCARDCONTENTS: u32 = 0x0000_2000;

pub const GXCAPS_3D: u32 = 0x0000_0001;
pub const GXFXCAPS_BLTARITHSTRETCHY: u32 = 0x0000_0020;
pub const GXFXCAPS_BLTSHRINKX: u32 = 0x0000_0400;
pub const GXFXCAPS_BLTSHRINKY: u32 = 0x0000_1000;
pub const GXFXCAPS_BLTSTRETCHX: u32 = 0x0000_4000;
pub const GXFXCAPS_BLTSTRETCHY: u32 = 0x0001_0000;
pub const GXBD_16: u32 = 0x0000_0400;
pub const GXBD_32: u32 = 0x0000_0100;

pub const GXDEVCAPS_FLOATTLVERTEX: u32 = 0x0000_0001;
pub const GXDEVCAPS_HWTRANSFORMANDLIGHT: u32 = 0x0001_0000;
pub const GXDEVCAPS_HWRASTERIZATION: u32 = 0x0008_0000;
pub const GXCLEAR_TARGET: u32 = 1;
pub const GXCLEAR_ZBUFFER: u32 = 2;

pub const GXTADDRESS_WRAP: u32 = 1;
pub const GXTADDRESS_MIRROR: u32 = 2;
pub const GXTADDRESS_CLAMP: u32 = 3;
pub const GXTFG_POINT: u32 = 1;
pub const GXTFG_LINEAR: u32 = 2;
pub const GXTFN_POINT: u32 = 1;
pub const GXTFN_LINEAR: u32 = 2;
pub const GXTFP_NONE: u32 = 1;
pub const GXTFP_LINEAR: u32 = 3;

/// `GXIID_Direct3D7`.
pub const GXIID_DIRECT3D7: u32 = 1;

//! Manager event operations. Historical window and texture operations run only in replays.

use crate::lle_cpp::{Cpp, HostArgs};
use crate::obj::EeUiOp as Op;

/// `kStageOpModulate`.
const STAGE_OP_MODULATE: u32 = 2;
/// `kMipFilterPoint`.
const MIP_FILTER_POINT: u32 = 1;
/// `kAddressingClamp`.
const ADDRESSING_CLAMP: u32 = 0;

/// The UI textures' stages (`UIManager::LoadTexture`, `UIControlsTable::CreateBitmap`): modulated alpha and colour,
/// linear min and mag filters, point MIP filter, bias -0.75, clamped.
pub(crate) fn ui_texture_stages<C: Cpp + ?Sized>(c: &mut C, texture: usize) {
    c.texture_stage_alpha(texture, STAGE_OP_MODULATE);
    c.texture_stage_color(texture, STAGE_OP_MODULATE);
    c.texture_stage_min(texture, 1);
    c.texture_stage_mag(texture, 1);
    c.texture_stage_mip(texture, MIP_FILTER_POINT);
    c.texture_stage_bias(texture, -0.75);
    c.texture_stage_address(texture, ADDRESSING_CLAMP);
}

/// `UIManager::LoadTexture(name)`: the texture loaded with the UI bit depth and alpha, referenced, its stages set.
pub(crate) fn load_ui_texture<C: Cpp + ?Sized>(c: &mut C, m: usize, name: &'static str) -> usize {
    let manager = c.mgr_texture_manager(m);
    let depth = c.mgr_ui_depth(m);
    let texture = c.texture_load_ui(manager, name, depth, true);
    c.texture_reference(texture);
    ui_texture_stages(c, texture);
    texture
}

/// Two 32-bit numbers in one answer (low, high).
fn pack(low: u64, high: u64) -> isize {
    (low | high << 32) as isize
}

/// The manager's host's moved cases (`UIManager::HostOp`); `None` for the C++ host's.
pub(crate) fn manager_call<C: Cpp + ?Sized>(c: &mut C, h: &HostArgs) -> Option<isize> {
    let m = h.obj;
    Some(match h.op {
        Op::MgrTranslatedKey => {
            c.key_copy(h.pb());
            c.form_translated_key(h.pa(), h.c as i32) as isize
        }
        Op::FormEventCall => {
            if h.b == 1 {
                c.event_dereference(h.pa());
            } else {
                c.event_reference(h.pa());
            }
            0
        }
        Op::MgrWindowSize => {
            let window = c.mgr_window(m);
            let width = c.window_width(window);
            pack(u64::from(width), u64::from(c.window_height(window)))
        }
        Op::MgrTextureLoad => {
            c.mgr_rasterizer_screen(m);
            load_ui_texture(c, m, "textures\\UIControls") as isize
        }
        Op::MgrTextureSize => {
            h.set_f(0, c.texture_width(h.pa()) as f32);
            h.set_f(1, c.texture_height(h.pa()) as f32);
            0
        }
        Op::MgrBitmapNew => {
            let bitmap = c.bitmap_new();
            let screen = c.mgr_screen(m);
            c.bitmap_set_texture(bitmap, h.pa(), screen);
            bitmap as isize
        }
        Op::MgrBitmapCoords => {
            // CreateBitmap (0x1007a438): top-left, top-right, bottom-left, bottom-right
            let [u0, v0, u1, v1] = h.f4();
            c.bitmap_set_opacity(h.pa(), 1.0);
            c.bitmap_set_uvs(h.pa(), u0, v0, u1, v0, u0, v1, u1, v1);
            0
        }
        Op::MgrLockNew => new_lock(c, h.a as u32) as isize,
        _ => return None,
    })
}

/// `TSScheduler::CreateCriticalSection`, verified at `line`: the lock (the forms' and the manager's).
pub(crate) fn new_lock<C: Cpp + ?Sized>(c: &mut C, line: u32) -> usize {
    let (created, lock) = c.lock_create();
    if !created {
        c.es_verify(line, "TSScheduler::CreateCriticalSection(theLock) == keseOK");
    }
    lock
}

#[path = "lle_manager_tests.rs"]
mod tests;

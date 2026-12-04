//! The data pre-loading thread's media objects' bodies (world lane round 2): the graphic object table's dump and
//! delete and the turret part lookup (`EEGraphicObject`), the graphic effects' links, dump, unload and random graphic
//! (`EEGraphicEffect`), the sound table's dump and unload and a one-shot play (`EESoundObject`), the music table's
//! "New Music.txt" override and its epochs' songs (`EEMusicObject`). The C++ classes stay (their members are what the
//! game reads); each C++ call is one operation ([`EePreloadMediaCpp`]) answered by a one-statement case of
//! `ee_preload_mediacpp` (`src/Empire Earth/Data Pre-Loading Thread/EESoundObject.cpp`).

use std::cell::{Cell, RefCell};
use std::ffi::{c_long, c_ulong, c_void};

use ee_audio::sound::managerobj;
use ee_base::fs::{CppFile, FsFile};
use ee_base::ustring::{
    ee_ustring_append_text, ee_ustring_assign, ee_ustring_load_file, ee_ustring_new, ee_ustring_new_text,
    ee_ustring_startup_path, EeUStringObj,
};
use ee_data::db_tables::{media, sounds};
use ee_data::media::{EeDataMediaLock, EeDataMediaStep, EeDataMediaUse};

use ee_data::tables::{EeDataGraphicEffectFields, EeDataGraphicEffectLinks};
use ee_render::gfx::effect_reads::{layout as gfx, Gobj, GraphicEffect};
use ee_render::gfx::geffect_table as table;
use ee_sim::world::layout;

type P = usize;

// ---- Rust-allocated EEGraphicObject, EEGraphicEffect, EEMusicObject

/// `UReferenceCounter` (lle/UReferenceCounter.h): kind word + reference count.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeRefCounter {
    pub mRefKind: usize,
    pub mReferenceCount: c_ulong,
}

/// 3-word pointer vector matching MSVC `std::vector<T*>` (`first`, `last`, `end`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EePtrVec3 {
    pub first: *mut *mut c_void,
    pub last: *mut *mut c_void,
    pub end: *mut *mut c_void,
}

impl EePtrVec3 {
    const EMPTY: Self = Self { first: std::ptr::null_mut(), last: std::ptr::null_mut(), end: std::ptr::null_mut() };

    unsafe fn push(&mut self, item: *mut c_void) {
        let (len, cap) = if self.first.is_null() {
            (0, 0)
        } else {
            (self.last.offset_from(self.first) as usize, self.end.offset_from(self.first) as usize)
        };
        let mut v = if cap == 0 { Vec::new() } else { Vec::from_raw_parts(self.first, len, cap) };
        v.push(item);
        let ptr = v.as_mut_ptr();
        let new_len = v.len();
        let new_cap = v.capacity();
        std::mem::forget(v);
        self.first = ptr;
        self.last = ptr.add(new_len);
        self.end = ptr.add(new_cap);
    }

    unsafe fn clear_with<T>(&mut self) {
        if self.first.is_null() {
            return;
        }
        let len = self.last.offset_from(self.first) as usize;
        let cap = self.end.offset_from(self.first) as usize;
        let v = Vec::from_raw_parts(self.first, len, cap);
        for item in v {
            if !item.is_null() {
                drop(Box::from_raw(item as *mut T));
            }
        }
        self.first = std::ptr::null_mut();
        self.last = std::ptr::null_mut();
        self.end = std::ptr::null_mut();
    }
}

/// `EETurretPart` (ee/EEGraphicObject.h).
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeTurretPart {
    pub mPosition: ee_base::math::types::Ge3DPoint,
    pub mTransformation: ee_base::math::types::GeTransformation,
    pub mModel: *mut c_void,
}

/// `EEOrbital` (ee/EEGraphicObject.h).
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeOrbital {
    pub mModel: *mut c_void,
    pub mSpeed: f32,
    pub mAngle: f32,
}

/// `EEWheel` (ee/EEWheel.h).
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeWheel {
    pub mModel: *mut c_void,
    pub mRadius: f32,
    pub mAngle: f32,
}

/// `EEGraphicObject` (ee/EEGraphicObject.h): exact C++ layout, Rust-allocated.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeGameGraphicObject {
    pub media_kind: usize,
    pub fields: ee_data::tables::EeDataGraphicObjectFields,
    pub usage: EeDataMediaUse,
    pub mTurretParts: EePtrVec3,
    pub mOrbitals: EePtrVec3,
    pub mWheels: EePtrVec3,
    pub mTagPoints: [*mut c_void; 14],
    pub mTags: *mut c_void,
    pub mDefaultPoint: ee_base::math::types::Ge3DPoint,
    pub mTopPoint: ee_base::math::types::Ge3DPoint,
    pub mBar: ee_base::math::types::Ge3DPoint,
    pub mFileName: *mut c_void,
    pub mTextureName: *mut c_void,
    pub mShadowModelName: *mut c_void,
    pub mShadowTextureName: *mut c_void,
    pub mModelNames: [*mut c_void; 14],
    pub mTextureNames: [*mut c_void; 14],
    pub mTextures: [*mut c_void; 14],
    pub mModels: [*mut c_void; 14],
    pub mModel: *mut c_void,
    pub mTexture: *mut c_void,
    pub mShadowModel: *mut c_void,
    pub mShadowTexture: *mut c_void,
    pub mSounds1: [*mut c_void; 14],
    pub mSounds2: [*mut c_void; 14],
}

/// `EEGraphicEffect` (ee/EEGraphicEffect.h): exact C++ layout, Rust-allocated.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeGameGraphicEffect {
    pub ref_count: EeRefCounter,
    pub media_kind: usize,
    pub fields: EeDataGraphicEffectFields,
    pub mGraphicObject: *mut c_void,
    pub mLinkedEffect1: *mut c_void,
    pub mLinkedEffect2: *mut c_void,
    pub mLinkedEffect3: *mut c_void,
    pub mNumLoads: c_long,
}

/// `EEMusicObject` (ee/EEMusicObject.h): exact C++ layout, Rust-allocated.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeGameMusicObject {
    pub ref_count: EeRefCounter,
    pub media_kind: usize,
    pub fields: ee_data::tables::EeDataMusicFields,
    pub usage: EeDataMediaUse,
    pub mFileName: ee_base::ustring::EeUWideStringObj,
    pub mScoreID: c_long,
}

fn graphic_obj<'a>(object: P) -> &'a mut EeGameGraphicObject {
    // SAFETY: a live graphic object allocated by `graphic_new`
    unsafe { &mut *(object as *mut EeGameGraphicObject) }
}

fn music_obj<'a>(song: P) -> &'a mut EeGameMusicObject {
    // SAFETY: a live song allocated by `music_new`
    unsafe { &mut *(song as *mut EeGameMusicObject) }
}

fn graphic_new() -> P {
    let mut obj = Box::new(EeGameGraphicObject {
        media_kind: EE_MEDIA_KIND_GRAPHIC,
        // SAFETY: all-zeros is valid for `EeDataGraphicObjectFields`, initialized below by `ee_data_graphic_object_default`
        fields: unsafe { core::mem::zeroed() },
        usage: EeDataMediaUse { mMediaCount: 0, mIsLoading: 0 },
        mTurretParts: EePtrVec3::EMPTY,
        mOrbitals: EePtrVec3::EMPTY,
        mWheels: EePtrVec3::EMPTY,
        mTagPoints: [std::ptr::null_mut(); 14],
        mTags: std::ptr::null_mut(),
        mDefaultPoint: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
        mTopPoint: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
        mBar: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
        mFileName: std::ptr::null_mut(),
        mTextureName: std::ptr::null_mut(),
        mShadowModelName: std::ptr::null_mut(),
        mShadowTextureName: std::ptr::null_mut(),
        mModelNames: [std::ptr::null_mut(); 14],
        mTextureNames: [std::ptr::null_mut(); 14],
        mTextures: [std::ptr::null_mut(); 14],
        mModels: [std::ptr::null_mut(); 14],
        mModel: std::ptr::null_mut(),
        mTexture: std::ptr::null_mut(),
        mShadowModel: std::ptr::null_mut(),
        mShadowTexture: std::ptr::null_mut(),
        mSounds1: [std::ptr::null_mut(); 14],
        mSounds2: [std::ptr::null_mut(); 14],
    });
    // SAFETY: newly allocated `fields`
    unsafe { ee_data::tables::ee_data_graphic_object_default(&mut obj.fields) };
    Box::into_raw(obj) as P
}

fn graphic_delete(object: P) {
    if object == 0 {
        return;
    }
    graphic_free(object);
    clear_parts(object as *mut c_void);
    // SAFETY: allocated by `graphic_new` and no longer referenced
    unsafe { drop(Box::from_raw(object as *mut EeGameGraphicObject)) };
}

extern "C" fn effect_free(p: *mut c_void) {
    if !p.is_null() {
        // SAFETY: allocated by `effect_new`
        unsafe { drop(Box::from_raw(p as *mut EeGameGraphicEffect)) };
    }
}

fn effect_new(fields: EeDataGraphicEffectFields, media_index: u64) -> P {
    // SAFETY: `effect_free` matches `EeGameGraphicEffect`
    let kind =
        unsafe { ee_base::util::refcount::ee_ref_kind(ee_base::util::refcount::EeRefKind::GraphicEffect, effect_free) };
    Box::into_raw(Box::new(EeGameGraphicEffect {
        ref_count: EeRefCounter { mRefKind: kind, mReferenceCount: 1 },
        media_kind: EE_MEDIA_KIND_EFFECT,
        fields,
        mGraphicObject: media_get(media_index) as *mut c_void,
        mLinkedEffect1: std::ptr::null_mut(),
        mLinkedEffect2: std::ptr::null_mut(),
        mLinkedEffect3: std::ptr::null_mut(),
        mNumLoads: 0,
    })) as P
}

extern "C" fn music_free(p: *mut c_void) {
    if !p.is_null() {
        // SAFETY: allocated by `music_new`
        let mut obj = unsafe { Box::from_raw(p as *mut EeGameMusicObject) };
        // SAFETY: its own handle
        unsafe { obj.mFileName.free() };
    }
}

fn music_new(record: *const u8) -> P {
    // SAFETY: `music_free` matches `EeGameMusicObject`
    let kind =
        unsafe { ee_base::util::refcount::ee_ref_kind(ee_base::util::refcount::EeRefKind::MusicObject, music_free) };
    let mut fields = ee_data::tables::EeDataMusicFields::default();
    // SAFETY: a whole dbmusic record; `name.text` has `name.length` bytes
    let name = unsafe { ee_data::tables::ee_data_music_from_record(record, &mut fields) };
    let raw = if name.text.is_null() {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(name.text.cast::<u8>(), name.length) }
    };
    let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let mut bytes = Vec::with_capacity(len + 4);
    bytes.extend_from_slice(&raw[..len]);
    bytes.extend_from_slice(b".sgt");
    Box::into_raw(Box::new(EeGameMusicObject {
        ref_count: EeRefCounter { mRefKind: kind, mReferenceCount: 1 },
        media_kind: EE_MEDIA_KIND_MUSIC,
        fields,
        usage: EeDataMediaUse { mMediaCount: 0, mIsLoading: 0 },
        mFileName: ee_base::ustring::EeUWideStringObj::from_bytes(&bytes),
        mScoreID: -1,
    })) as P
}

extern "C" fn song_deref(song: *mut c_void) {
    crate::screens::obj_direct::ref_release(song as P);
}

/// `EEMusicObject::ClearAll`: releases every song and empties all epoch song lists and shuffled lists.
pub fn clear_songs() {
    ee_data::tables::ee_data_songs_clear(song_deref);
}

extern "C" fn gobj_sound_load(sound: *mut c_void) {
    sound_load_media(sound as P);
}

extern "C" fn gobj_sound_unload(sound: *mut c_void) {
    sound_unload_media(sound as P);
}

extern "C" fn gobj_add_turret(
    object: *mut c_void,
    position: *const ee_base::math::types::Ge3DPoint,
    at: *const ee_base::math::types::GeTransformation,
    model: *mut c_void,
) {
    // SAFETY: `object` is a live `EeGameGraphicObject`, `position` and `at` are valid
    unsafe {
        let part = Box::into_raw(Box::new(EeTurretPart { mPosition: *position, mTransformation: *at, mModel: model }));
        graphic_obj(object as P).mTurretParts.push(part.cast());
    }
}

extern "C" fn gobj_add_orbital(object: *mut c_void, model: *mut c_void) {
    // SAFETY: `object` is a live `EeGameGraphicObject`, `model` is a live `GEModel*`
    unsafe {
        let orb = Box::into_raw(Box::new(EeOrbital { mModel: std::ptr::null_mut(), mSpeed: 0.0, mAngle: 0.0 }));
        crate::gamecpp::ro_misc::ee_gamecpp_ov_orbital_init(orb.cast(), model);
        graphic_obj(object as P).mOrbitals.push(orb.cast());
    }
}

extern "C" fn gobj_add_wheel(object: *mut c_void, model: *mut c_void) -> bool {
    // SAFETY: `model` is a live `GEModel*`
    unsafe {
        let m = ee_render::ge::cppobj::counted::<ee_render::ge::modobj::EeGeModel>(model as usize);
        let name =
            ee_render::ge::modobj::ee_ge_mod_ptr(m, ee_render::ge::modobj::EeGeModPtr::Name) as *const EeUStringObj;
        let bytes = (*name).bytes();
        if bytes.len() < 5 || !bytes[..5].eq_ignore_ascii_case(b"wheel") {
            return false;
        }
        let boxes = ee_render::ge::modobj::ee_ge_mod_ptr(m, ee_render::ge::modobj::EeGeModPtr::BoundingBoxes)
            as *const ee_base::math::types::GeBoundingBox;
        let radius = (*boxes).height * 0.5;
        let wheel = Box::into_raw(Box::new(EeWheel { mModel: model, mRadius: radius, mAngle: 0.0 }));
        graphic_obj(object as P).mWheels.push(wheel.cast());
        true
    }
}

const GOBJ_HOST: ee_render::gfx::gobj_media::EeGfxGobjHost = ee_render::gfx::gobj_media::EeGfxGobjHost {
    sound_load: gobj_sound_load,
    sound_unload: gobj_sound_unload,
    add_turret: gobj_add_turret,
    add_orbital: gobj_add_orbital,
    add_wheel: gobj_add_wheel,
    clear_parts,
};

extern "C" fn graphic_load_step(object: *mut c_void) -> c_long {
    #[cfg(not(test))]
    {
        let model_manager = crate::gamecpp::globals::get!(gModelManager);
        let texture_manager = crate::gamecpp::globals::get!(gTextureManager);
        // SAFETY: the game's live managers and preferences
        unsafe {
            let pixel_depth = *(crate::gamecpp::global_objects::gTexturePixelDepth.0 as *const c_ulong);
            let mip_levels_to_drop = *(crate::gamecpp::global_objects::gTextureMipLevelsToDrop.0 as *const c_ulong);
            let trilinear = *(crate::gamecpp::global_objects::gTrilinearFilter.0 as *const bool);
            let load = ee_render::gfx::gobj_media::EeGfxGobjLoad {
                model_manager,
                texture_manager,
                pixel_depth,
                mip_levels_to_drop,
                trilinear,
                host: &GOBJ_HOST,
            };
            ee_render::gfx::gobj_media::ee_gfx_gobj_load(object, &load)
        }
    }
    #[cfg(test)]
    {
        let _ = object;
        panic!("no graphics in the tests")
    }
}

extern "C" fn graphic_unload_step(object: *mut c_void) -> c_long {
    // SAFETY: a live `EeGameGraphicObject`
    unsafe { ee_render::gfx::gobj_media::ee_gfx_gobj_unload(object, &GOBJ_HOST) };
    1
}

/// `EEGraphicObject::LoadMedia`: loads the models, textures, sounds and parts on first use.
pub fn graphic_load_media(object: P) -> c_long {
    let usage: *mut EeDataMediaUse = &mut graphic_obj(object).usage;
    let load = step(object as *mut c_void, graphic_load_step);
    // SAFETY: the graphic object's live use; the steps outlive the call
    unsafe { ee_data::media::ee_data_media_acquire(usage, &rust_media_lock(), &load, &NO_STEP, false) }
}

/// `EEGraphicObject::UnloadMedia`: releases the models, textures, sounds and parts on last use; 0.
pub fn graphic_unload_media(object: P) -> c_long {
    let usage: *mut EeDataMediaUse = &mut graphic_obj(object).usage;
    let unload = step(object as *mut c_void, graphic_unload_step);
    // SAFETY: as `graphic_load_media`
    unsafe { ee_data::media::ee_data_media_release(usage, &rust_media_lock(), &unload) };
    0
}

#[cfg(not(test))]
fn conductor() -> *const ee_audio::sound::conductorobj::EeSoundConductor {
    // SAFETY: the game's live mixer (`gConductor`)
    unsafe {
        let mixer = *core::ptr::addr_of!(crate::gamecpp::globals::gConductor)
            .cast::<*mut ee_audio::sound::mixerobj::EeSoundMixer>();
        ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer)
    }
}

#[cfg(test)]
fn conductor() -> *const ee_audio::sound::conductorobj::EeSoundConductor {
    panic!("no conductor in the tests")
}

/// `EEMedia::GetCount()`: the media table's size (the area effects' capture).
#[cfg(not(test))]
pub(crate) fn media_count() -> u64 {
    media().len() as u64
}

/// `EEMedia::Get(index)`: the media table's entry, NULL past its end.
pub(crate) fn media_get(index: u64) -> P {
    if index < media().len() as u64 {
        media().at(index as usize) as P
    } else {
        0
    }
}

/// `media->LoadMedia()` (`load`) or `UnloadMedia()`: the kind's body.
pub(crate) fn media_load(media: P, load: bool) {
    // SAFETY: a live media object (its kind first)
    unsafe { ee_media_load(media as *mut c_void, load) };
}

/// `fprintf` of one line the Rust side formatted.
pub(crate) fn print(file: P, line: &[u8]) {
    extern "C" {
        fn fwrite(buffer: *const c_void, size: usize, count: usize, stream: *mut c_void) -> usize;
    }
    let line = &line[..line.iter().position(|&b| b == 0).unwrap_or(line.len())];
    // SAFETY: the caller's live, `FOpen`ed spec (its stdio stream); the bytes are live
    unsafe { fwrite(line.as_ptr().cast(), 1, line.len(), (*(file as *const ee_base::fs::spec::EeFsSpec)).stream) };
}

/// `UIsNone32`: the sound manager's "none".
fn is_none32(value: i64) -> bool {
    value as u32 == 0xffff_ffff
}

// ---- the sound objects (game core round 27: Rust allocations; `EESoundObject` is their view)

/// `EESoundObject`'s members after its records.
#[repr(C)]
#[allow(non_snake_case)]
pub struct EeGameSoundMembers {
    /// The sample's file name.
    pub mName: EeUStringObj,
    /// The sound manager's sample (0 while unloaded).
    pub mSampleID: c_ulong,
}

/// An `EESoundObject` (db\dbsounds.dat's row): its `EEMedia` kind, the record, the use count, the members.
#[repr(C)]
pub struct EeGameSound {
    pub kind: usize,
    pub fields: ee_data::tables::EeDataSoundFields,
    pub usage: EeDataMediaUse,
    pub members: EeGameSoundMembers,
}

fn sound_obj<'a>(sound: P) -> &'a mut EeGameSound {
    // SAFETY: a live sound (one of this module's allocations)
    unsafe { &mut *(sound as *mut EeGameSound) }
}

/// `new EESoundObject`: no name, no sample, unloaded.
fn sound_new() -> P {
    Box::into_raw(Box::new(EeGameSound {
        kind: EE_MEDIA_KIND_SOUND,
        fields: ee_data::tables::EeDataSoundFields::default(),
        usage: EeDataMediaUse { mMediaCount: 0, mIsLoading: 0 },
        members: EeGameSoundMembers { mName: EeUStringObj { rec: ee_ustring_new() }, mSampleID: 0 },
    })) as P
}

/// `gSoundManager` (the game's; the tests run none).
#[cfg(not(test))]
fn sound_manager() -> *const managerobj::EeSoundManager {
    crate::gamecpp::globals::get!(gSoundManager) as *const managerobj::EeSoundManager
}

#[cfg(test)]
fn sound_manager() -> *const managerobj::EeSoundManager {
    panic!("no sound manager in the tests")
}

/// A sample id as the sound manager takes it (its low 32 bits: `(uint32_t)` on LP64).
#[allow(clippy::unnecessary_cast)]
fn sample32(id: c_ulong) -> u32 {
    id as u32
}

/// `EeSoundWide`: a none (-1) or paused (-2) id keeps all bits set on LP64.
fn sound_wide(value: u32) -> c_ulong {
    if value >= 0xffff_fffe {
        value as i32 as c_long as c_ulong
    } else {
        c_ulong::from(value)
    }
}

/// `mSampleID = gSoundManager->Load(mName, mCategory, mMaxInstances)`: the sample.
fn sound_load_sample(sound: P) -> c_ulong {
    let s = sound_obj(sound);
    // SAFETY: the game's live sound manager; the name's text
    let id = unsafe {
        managerobj::ee_sound_manager_load(
            sound_manager(),
            s.members.mName.string(),
            s.fields.mCategory as u32,
            s.fields.mMaxInstances as u32,
        )
    };
    s.members.mSampleID = sound_wide(id);
    s.members.mSampleID
}

/// The sounds' and songs' use-count lock (were EESoundObject.cpp's and EEMusicObject.cpp's `sDatabaseLock`), made
/// on first use and kept.
fn rust_lock() -> *mut c_void {
    static LOCK: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *LOCK.get_or_init(|| ee_base::ts::ee_ts_section_new() as usize) as *mut c_void
}

extern "C" fn rust_lock_enter(lock: *mut c_void) {
    // SAFETY: the live Rust section
    unsafe { ee_base::ts::ee_ts_section_enter(lock as *const ee_base::ts::EeTsSection) }
}

extern "C" fn rust_lock_leave(lock: *mut c_void) {
    // SAFETY: as rust_lock_enter
    unsafe { ee_base::ts::ee_ts_section_leave(lock as *const ee_base::ts::EeTsSection) }
}

fn rust_media_lock() -> EeDataMediaLock {
    EeDataMediaLock { lock: rust_lock(), enter: rust_lock_enter, leave: rust_lock_leave, sleep: lock_sleep }
}

// ---- EEGraphicObject

/// `EEDumpGraphicObjectTable`: each graphic object still loaded, with its file name and use count.
pub fn dump_graphic_objects(file: P) {
    print(file, b"\n\n**********Graphic Object Table*********\n\n");
    for i in 0..media().len() {
        let object = media().at(i) as P;
        if object != 0 {
            let count = table::media_count(object) as c_long;
            if count > 0 {
                // SAFETY: a loaded object's `*mFileName` (its loader set every name)
                let name = unsafe { (*graphic_name_slot(object, 0)).as_ref() }.map_or(&[][..], |n| n.bytes()).to_vec();
                print(file, &media_count_line(&name, b" (filename)", count));
            }
        }
    }
}

/// "\t<name><what> has a media count of <count>\n" (the dumps' `%s ... %ld`).
pub fn media_count_line(name: &[u8], what: &[u8], count: c_long) -> Vec<u8> {
    [b"\t", name, what, format!(" has a media count of {count}\n").as_bytes()].concat()
}

/// `EEDeleteMediaTable`: every entry deleted, the table emptied.
pub fn delete_media_table() {
    for i in 0..media().len() {
        graphic_delete(media().at(i) as P);
    }
    media().resize(0);
}

/// `FindTurretPart`: the index of the turret part on `model` (0, the index out) or 3.
pub fn find_turret_part(object: P, model: P, index: &mut c_ulong) -> c_long {
    match Gobj(object).find_turret_part(model) {
        (_, Some(i)) => {
            *index = i as c_ulong;
            0
        }
        (result, None) => result as c_long,
    }
}

// ---- EEGraphicEffect

/// The follow-on effects of each effect by the table's indices (an index past the table links none).
pub fn link_effects(effects: &[P], links: &[EeDataGraphicEffectLinks]) {
    for (effect, link) in effects.iter().zip(links) {
        if *effect == 0 {
            continue;
        }
        for (k, &index) in link.linked.iter().enumerate() {
            let target = effects.get(index as usize).copied().unwrap_or(0);
            // SAFETY: a live effect's `mLinkedEffect1 + k` (k < 3)
            unsafe { *((*effect + (gfx().geffect_linked as usize) + k * PTR) as *mut P) = target };
        }
    }
}

/// `DumpIDs`: each effect used without being preloaded (its recorded id read as a table index, as the original).
pub fn dump_effect_ids(file: P) {
    // SAFETY: a count only (no room)
    let mut ids: Vec<c_ulong> = vec![0; unsafe { table::ee_gfx_geffect_ids(std::ptr::null_mut(), 0) }];
    // SAFETY: room for every id
    unsafe { table::ee_gfx_geffect_ids(ids.as_mut_ptr(), ids.len()) };
    print(file, b"\n\nMEDIA DUMP OF ALL GRAPHIC EFFECTS THAT WERE NOT LOADED CORRECTLY\n\n");
    for id in ids {
        let effect = table::ee_gfx_geffect_get(id) as P;
        let id = GraphicEffect(effect).fields().mID as c_long;
        print(
            file,
            format!(
                "The Graphic Effect {id} (name not available in release) was used without being preloaded, notify a \
                 programmer about this.\n"
            )
            .as_bytes(),
        );
    }
}

/// `EEGraphicEffect::UnloadTable`: every effect in the table dereferenced, the table emptied.
pub fn unload_effects() {
    for i in 0..table::ee_gfx_geffect_count() {
        let effect = table::ee_gfx_geffect_get(i) as P;
        if effect != 0 {
            crate::screens::obj_direct::ref_release(effect);
        }
    }
    // SAFETY: no entries
    unsafe { table::ee_gfx_geffect_table_set(std::ptr::null(), 0) };
}

/// `GetMedia`: the effect's graphic, else a random one of its kind (`kind_count`, `kind_at`: the kind's table).
pub fn effect_media(effect: P, kind_count: impl Fn(c_long) -> c_long, kind_at: impl Fn(c_long, c_long) -> P) -> P {
    let graphic = GraphicEffect(effect).object().map_or(0, |g| g.0);
    if graphic != 0 {
        return graphic;
    }
    let kind = ee_render::gfx::effect_reads::GraphicEffect(effect).fields().mKind;
    let count = kind_count(kind);
    let pick = physics_random(0, count.wrapping_sub(1));
    kind_at(kind, pick)
}

// ---- EESoundObject

/// `EESoundObject::Dump`: each sound still loaded, with its use count.
pub fn dump_sounds(file: P) {
    print(file, b"\n\n**********Sound Object Table*********\n\n");
    for i in 0..sounds().len() {
        let sound = sounds().at(i) as P;
        if sound != 0 {
            let count = sound_obj(sound).usage.mMediaCount as i64 as c_long;
            if count > 0 {
                print(file, &media_count_line(sound_obj(sound).members.mName.bytes(), b"", count));
            }
        }
    }
}

/// `EESoundObject::UnloadTable`: every sound deleted, the table emptied.
pub fn unload_sounds() {
    for i in 0..sounds().len() {
        sound_delete(sounds().at(i) as P);
    }
    sounds().resize(0);
}

/// `EESoundObject::Play(volume, pan, pitch)`: loads the sample and plays it once (registered as a one-shot; the
/// sample unloaded again when it does not play); 9 when it fails.
pub fn play_sound(sound: P, volume: f32, pan: f32, pitch: f32) -> c_long {
    let named = !sound_obj(sound).members.mName.bytes().is_empty();
    if !named || is_none32(sound_load_sample(sound) as i64) {
        return 9;
    }
    let sample = sample32(sound_obj(sound).members.mSampleID);
    // SAFETY: the game's live sound manager
    let handle = unsafe { managerobj::ee_sound_manager_play(sound_manager(), sample, volume, pan, pitch, false) };
    if is_none32(i64::from(handle)) {
        // SAFETY: as above
        unsafe { managerobj::ee_sound_manager_unload(sound_manager(), sample) };
        return 9;
    }
    // SAFETY: as above
    unsafe { managerobj::ee_sound_manager_register_one_shot(sound_manager(), sample, handle) };
    0
}

// ---- EEMusicObject

/// `ReadNewMusic`: "Data\Music\New Music.txt" (a score name and four reverb values) as a music record into `out`;
/// the result of the first failing file call, else 0.
///
/// # Safety
/// `out` has room for a music record.
pub unsafe fn read_new_music(out: *mut u8) -> c_long {
    use ee_base::fs::spec::{self as fs, TempSpec};
    let (volume, startup) = (ee_ustring_startup_path(false), ee_ustring_startup_path(true));
    let mut directory = TempSpec::new();
    // SAFETY: the spec's own strings; the startup strings are live
    unsafe {
        ee_ustring_assign(directory.0.volume.us(), (*volume).usc());
        ee_ustring_assign(directory.0.directory.us(), (*startup).usc());
        // the original's "Data\Music\\" (sic: "\M" is an M)
        ee_ustring_append_text(directory.0.directory.us(), c"DataMusic\\".as_ptr());
    }
    let mut file = TempSpec::new();
    // SAFETY: two live specs, a C string, the startup strings
    let mut result =
        unsafe { fs::ee_fs_spec_first_file(&mut directory.0, c"New Music.txt".as_ptr(), &mut file.0, volume, startup) };
    if result == 0 {
        // SAFETY: a live spec
        result = unsafe { fs::ee_fs_spec_fopen(&mut file.0, c"r".as_ptr()) };
        if result == 0 {
            // SAFETY: its stream is open
            let (name, reverb) = scan_new_music(&unsafe { fs::ee_fs_spec_read_stream(&mut file.0) });
            // SAFETY: the name is NUL-terminated (at most 255 bytes); `out` is the caller's record
            unsafe { ee_data::tables::ee_data_new_music_record(name.as_ptr().cast(), reverb.as_ptr(), out) };
            // SAFETY: a live, open spec
            result = unsafe { fs::ee_fs_spec_close(&mut file.0) };
        }
    }
    result
}

/// `fscanf(file, "%255s\n")` then four `fscanf(file, "%f\n")`: the score's name (at most 255 bytes, NUL-terminated)
/// and the reverb values (a value that does not scan stays 0, and so do the ones after it).
fn scan_new_music(text: &[u8]) -> ([u8; 0x100], [f32; 4]) {
    let mut name = [0u8; 0x100];
    let mut reverb = [0f32; 4];
    let mut words = text.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    if let Some(word) = words.next() {
        let n = word.len().min(255);
        name[..n].copy_from_slice(&word[..n]);
        for value in reverb.iter_mut() {
            match words.next().and_then(|w| std::str::from_utf8(w).ok()).and_then(|w| w.parse::<f32>().ok()) {
                Some(v) => *value = v,
                None => break,
            }
        }
    }
    (name, reverb)
}

/// Each epoch's songs from the rules' rows (rows outside `songs` skipped), each added song referenced; then the
/// table's own references dropped.
pub fn add_epoch_songs(songs: &[P]) {
    let music: Vec<Vec<i32>> = ee_data::ffi::game_rules().epochs.iter().map(|e| e.music.clone()).collect();
    for (epoch, rows) in music.iter().enumerate() {
        for &row in rows {
            if row < 0 || row as usize >= songs.len() {
                continue;
            }
            let song = songs[row as usize];
            ee_data::tables::ee_data_songs_add(epoch, song as *mut c_void);
            crate::screens::obj_direct::ref_reference(song);
        }
    }
    for &song in songs {
        crate::screens::obj_direct::ref_release(song);
    }
}

/// `EEGetRules().mEpochs.size()`.
fn epoch_count() -> usize {
    ee_data::ffi::game_rules().epochs.len()
}

/// The one song of "New Music.txt" in every epoch (referenced once per epoch, then its own reference dropped).
pub fn add_song_to_every_epoch(song: P) {
    for epoch in 0..epoch_count() {
        ee_data::tables::ee_data_songs_add(epoch, song as *mut c_void);
        crate::screens::obj_direct::ref_reference(song);
    }
    crate::screens::obj_direct::ref_release(song);
}

// ---- the tables' loads (EEDbReadLeadRecords' shape: the count, then each record after its lead strings)

/// Reads a counted table from an open file: the u32 count, `begin(count)` (false: no records), then for each record
/// `lead(index)` and `each(index, bytes)` (a failed read still hands the buffer on). Returns the last read status.
pub fn read_records<F: FsFile>(
    file: &mut F,
    size: usize,
    mut begin: impl FnMut(u32) -> bool,
    mut lead: impl FnMut(u32),
    mut each: impl FnMut(u32, &[u8]),
) -> c_long {
    let mut record = vec![0u8; size];
    let mut count = 0u32;
    let mut result = file.read_u32(&mut count) as c_long;
    if result == 0 && begin(count) {
        for i in 0..count {
            lead(i);
            result = file.read_bytes(&mut record).0 as c_long;
            each(i, &record);
        }
    }
    result
}

/// [`read_records`] over the C++ file `file`, opened for reading first and closed after.
fn read_table(
    file: P,
    size: usize,
    begin: impl FnMut(u32) -> bool,
    lead: impl FnMut(u32),
    each: impl FnMut(u32, &[u8]),
) -> c_long {
    crate::gamecpp::gameops_direct::file_open_read(file, &[], &[]);
    let result = read_records(&mut CppFile(file as *mut c_void), size, begin, lead, each);
    crate::gamecpp::gameops_direct::file_close(file, &[], &[]);
    result
}

/// `gPhysics->GetRandom(minimum, maximum)`.
#[cfg(not(test))]
fn physics_random(minimum: c_long, maximum: c_long) -> c_long {
    let physics = crate::gamecpp::globals::get!(gPhysics);
    // SAFETY: the game's live physics
    unsafe { crate::rts::physics::ee_rts_physics_random_range(physics, minimum, maximum) }
}

#[cfg(test)]
fn physics_random(_: c_long, _: c_long) -> c_long {
    panic!("no physics in the tests")
}

/// `EESoundObject::Get`: the sound at a table index, NULL past the end.
pub(crate) fn sound_get(index: c_ulong) -> P {
    if (index as u64) < sounds().len() as u64 {
        sounds().at(index as usize) as P
    } else {
        0
    }
}

/// `std::find(gSoundObjects.begin(), gSoundObjects.end(), sound) - gSoundObjects.begin()`: the sound's index, the
/// table's size when it is not in it (the calamity capture's).
pub(crate) fn sound_object_index(sound: P) -> i64 {
    let n = sounds().len();
    (0..n).find(|&i| sounds().at(i) as P == sound).unwrap_or(n) as i64
}

/// `EESoundObject::LoadTable`: each sound record after its sample's name.
pub fn load_sounds(file: P) -> c_long {
    let sound = Cell::new(0 as P);
    read_table(
        file,
        ee_data::tables::ee_data_sound_record_size(),
        |count| {
            sounds().resize(count as usize);
            true
        },
        |_| {
            sound.set(sound_new());
            // SAFETY: the new sound's own handle; the caller's open file
            unsafe { ee_ustring_load_file(sound_obj(sound.get()).members.mName.us(), file as *mut c_void) };
        },
        |index, record| {
            // SAFETY: a whole record; the fields are the new sound's
            unsafe { ee_data::tables::ee_data_sound_from_record(record.as_ptr(), &mut sound_obj(sound.get()).fields) };
            sounds().set(index as usize, sound.get() as *mut c_void);
        },
    )
}

/// The graphic object's name slots in the file's order (after one skipped name).
const GRAPHIC_NAMES: i64 = 32;

/// `EEGraphicObject::LoadTable`: each graphic record after its 33 names (a skipped one, the file, the texture, the
/// 14 parts' texture and model, the shadow's model and texture); a record with no media index is deleted again.
pub fn load_graphic_objects(file: P) -> c_long {
    let object = Cell::new(0 as P);
    let mut name = EeUStringObj { rec: ee_ustring_new() };
    let result = read_table(
        file,
        ee_data::tables::ee_data_graphic_object_record_size(),
        |count| {
            media().resize(count as usize);
            true
        },
        |index| {
            object.set(graphic_new());
            media().set(index as usize, object.get() as *mut c_void);
            // SAFETY: the scratch name's own handle (here and below); the caller's open file
            unsafe { ee_ustring_load_file(name.us(), file as *mut c_void) };
            for slot in 0..GRAPHIC_NAMES {
                unsafe { ee_ustring_load_file(name.us(), file as *mut c_void) };
                // `new UString(name)` into the slot
                // SAFETY: the new object's slot; the scratch name's text
                unsafe {
                    *graphic_name_slot(object.get(), slot) =
                        Box::into_raw(Box::new(EeUStringObj { rec: ee_ustring_new_text(name.string()) }));
                }
            }
        },
        |index, record| {
            let o = object.get();
            let fields = (o + gfx().gobj_fields as usize) as *mut ee_data::tables::EeDataGraphicObjectFields;
            // SAFETY: a whole record; the fields are the new object's base
            let sounds = unsafe { ee_data::tables::ee_data_graphic_object_from_record(record.as_ptr(), fields) };
            for k in 0..sounds.sound1.len() {
                for (which, id) in [(0, sounds.sound1[k]), (1, sounds.sound2[k])] {
                    let sound = sound_get(id);
                    let sounds = if which == 0 { gfx().gobj_sounds1 } else { gfx().gobj_sounds2 };
                    // SAFETY: the new object's `(which ? mSounds2 : mSounds1)[k]` (k < 14)
                    unsafe { *((o + sounds as usize + k * PTR) as *mut P) = sound };
                    if sound == 0 {
                        // SAFETY: the new object's record; no reference to it lives across this write
                        unsafe {
                            let f = (o + gfx().gobj_fields as usize) as *mut ee_data::tables::EeDataGraphicObjectFields;
                            if which == 0 {
                                (*f).mSound1Frames[k] = c_ulong::MAX;
                            } else {
                                (*f).mSound2Frames[k] = c_ulong::MAX;
                            }
                        }
                    }
                }
            }
            if graphic_fields(o).mMediaIndex as i64 == 0 {
                graphic_delete(media().at(index as usize) as P);
                media().set(index as usize, std::ptr::null_mut());
            }
        },
    );
    // SAFETY: its own handle
    unsafe { name.free() };
    result
}

/// `EEGraphicEffect::LoadTable`: the effects (rows that are not effects stay NULL), their follow-on links, the table.
pub fn load_effects(file: P) -> c_long {
    let effects: RefCell<Vec<P>> = RefCell::new(Vec::new());
    let links: RefCell<Vec<EeDataGraphicEffectLinks>> = RefCell::new(Vec::new());
    let result = read_table(
        file,
        ee_data::tables::ee_data_graphic_effect_record_size(),
        |count| {
            effects.borrow_mut().resize(count as usize, 0);
            links.borrow_mut().resize(count as usize, EeDataGraphicEffectLinks::default());
            true
        },
        |_| {},
        |index, record| {
            let mut fields = EeDataGraphicEffectFields::default();
            let mut links = links.borrow_mut();
            let link = &mut links[index as usize];
            // SAFETY: a whole record; the outputs are locals
            let is_effect =
                unsafe { ee_data::tables::ee_data_graphic_effect_from_record(record.as_ptr(), &mut fields, link) };
            let effect = if is_effect { effect_new(fields, link.media as u64) } else { 0 };
            effects.borrow_mut()[index as usize] = effect;
        },
    );
    let effects = effects.into_inner();
    link_effects(&effects, &links.into_inner());
    // SAFETY: `effects` holds its length of effects (or NULLs)
    unsafe { table::ee_gfx_geffect_table_set(effects.as_ptr().cast(), effects.len()) };
    result
}

/// `EEMusicObject::LoadTable`: the songs by epoch (a "New Music.txt" override plays in every epoch instead of the
/// table); the rules' per-epoch music from each row's flags (a no-op when epochs.yaml names it).
pub fn load_music(file: P) -> c_long {
    let size = ee_data::tables::ee_data_music_record_size();
    let mut record = vec![0u8; size];
    ee_data::tables::ee_data_songs_reset(epoch_count());
    music_random().seed = ee_base::time::ee_time_get();
    // SAFETY: room for a music record
    let mut result = unsafe { read_new_music(record.as_mut_ptr()) };
    if result != 0 {
        let songs: RefCell<Vec<P>> = RefCell::new(Vec::new());
        result = read_table(
            file,
            size,
            |_| true,
            |_| {},
            |index, row| {
                songs.borrow_mut().push(music_new(row.as_ptr()));
                let mut flags = [false; 14];
                // SAFETY: a whole record; room for its 14 flags
                unsafe { ee_data::tables::ee_data_music_epoch_flags(row.as_ptr(), flags.as_mut_ptr()) };
                // EEGetRules().SetMusicFromFlags(index, flags, 14), its mirror refreshed
                // SAFETY: the game's rules; the 14 flags
                unsafe {
                    ee_data::ffi::ee_data_rules_set_music_from_flags(
                        ee_data::ffi::ee_data_rules_game(),
                        index as i32,
                        flags.as_ptr(),
                        14,
                    )
                };
                ee_data::ffi::game_rules_refresh();
            },
        );
        add_epoch_songs(&songs.into_inner());
    } else {
        add_song_to_every_epoch(music_new(record.as_ptr()));
    }
    result
}

// ---- the graphic object's and the sound's destructors, the graphic's part lists

/// `~EEGraphicObject`: its media unloaded if loaded, its names freed.
pub fn graphic_free(object: P) {
    if table::media_count(object) != 0 {
        graphic_obj(object).usage.mMediaCount = 1;
        graphic_unload_media(object);
    }
    for slot in 0..GRAPHIC_NAMES {
        // `delete *slot` (the loader's `new UString`)
        // SAFETY: the object's slot, NULL or the loader's allocation, freed once
        unsafe {
            let name = std::mem::replace(&mut *graphic_name_slot(object, slot), std::ptr::null_mut());
            if !name.is_null() {
                Box::from_raw(name).free();
            }
        }
    }
}

/// A sound's record (`static_cast<EeDataSoundFields*>`, its cast case).
pub(crate) fn sound_fields(sound: P) -> *mut ee_data::tables::EeDataSoundFields {
    &mut sound_obj(sound).fields
}

/// A graphic object's record (`static_cast<EeDataGraphicObjectFields*>`, its cast case).
fn graphic_fields<'a>(o: P) -> &'a ee_data::tables::EeDataGraphicObjectFields {
    Gobj(o).fields()
}

/// The graphic object's name slot `slot` in the file's order (0 `mFileName`, 1 `mTextureName`, 2 + 2j
/// `mTextureNames[j]`, 3 + 2j `mModelNames[j]`, 30 `mShadowModelName`, 31 `mShadowTextureName`): a `UString*`.
fn graphic_name_slot(object: P, slot: i64) -> *mut *mut EeUStringObj {
    let l = gfx();
    let offset = match slot {
        0 => l.gobj_file_name,
        1 => l.gobj_texture_name,
        30 => l.gobj_shadow_model_name,
        31 => l.gobj_shadow_texture_name,
        s if s & 1 == 0 => l.gobj_texture_names + ((s - 2) / 2) as u64 * PTR as u64,
        s => l.gobj_model_names + ((s - 2) / 2) as u64 * PTR as u64,
    };
    (object + offset as usize) as *mut *mut EeUStringObj
}

const PTR: usize = std::mem::size_of::<usize>();

/// `delete sound` (was `~EESoundObject`): its sample unloaded if loaded (the count forced to its last use), its
/// name freed.
pub fn sound_delete(sound: P) {
    if sound == 0 {
        return;
    }
    if sound_obj(sound).usage.mMediaCount as i64 as c_ulong != 0 {
        sound_obj(sound).usage.mMediaCount = 1;
        sound_unload_media(sound);
    }
    // SAFETY: a sound allocation of this module no one uses again
    let mut o = unsafe { Box::from_raw(sound as *mut EeGameSound) };
    // SAFETY: its own handle
    unsafe { o.members.mName.free() };
}

/// The graphic's orbitals, turret parts and wheels deleted and their lists emptied (ee_gfx gobj_media.rs'
/// `clear_parts`).
pub extern "C" fn clear_parts(object: *mut c_void) {
    let gobj = graphic_obj(object as P);
    // SAFETY: each list holds Box-allocated elements of its type
    unsafe {
        gobj.mOrbitals.clear_with::<EeOrbital>();
        gobj.mTurretParts.clear_with::<EeTurretPart>();
        gobj.mWheels.clear_with::<EeWheel>();
    }
}

/// [`clear_parts`] for the C++ host table.
#[no_mangle]
pub extern "C" fn ee_preload_graphic_clear_parts(object: *mut c_void) {
    clear_parts(object)
}

/// # Safety
/// `object` is a live `EEGraphicObject` (its `EEMedia` address).
#[no_mangle]
pub unsafe extern "C" fn ee_preload_graphic_free(object: *mut c_void) {
    graphic_free(object as P)
}

// ---- the media uses (ee/EEMediaUse.h's acquire and release over the sounds' and songs' Rust lock)

extern "C" fn lock_sleep() {
    ee_base::plat_core::time::PlatSleep(1);
}

fn step(context: *mut c_void, call: extern "C" fn(*mut c_void) -> c_long) -> EeDataMediaStep {
    EeDataMediaStep { context, call: Some(call) }
}

const NO_STEP: EeDataMediaStep = EeDataMediaStep { context: std::ptr::null_mut(), call: None };

extern "C" fn sound_load_step(sound: *mut c_void) -> c_long {
    if sound_obj(sound as P).members.mName.bytes().is_empty() || is_none32(sound_load_sample(sound as P) as i64) {
        9
    } else {
        0
    }
}

extern "C" fn sound_unload_step(sound: *mut c_void) -> c_long {
    let s = sound_obj(sound as P);
    // SAFETY: the game's live sound manager
    unsafe { managerobj::ee_sound_manager_unload(sound_manager(), sample32(s.members.mSampleID)) };
    s.members.mSampleID = 0;
    1
}

/// `EESoundObject::LoadMedia`: the sample loaded on first use; 9 when it has no name or does not load.
pub fn sound_load_media(sound: P) -> c_long {
    let usage: *mut EeDataMediaUse = &mut sound_obj(sound).usage;
    let load = step(sound as *mut c_void, sound_load_step);
    // SAFETY: the sound's live use; the steps outlive the call
    unsafe { ee_data::media::ee_data_media_acquire(usage, &rust_media_lock(), &load, &NO_STEP, false) }
}

/// `EESoundObject::UnloadMedia`: the last use unloads the sample; 0.
pub fn sound_unload_media(sound: P) -> c_long {
    let usage: *mut EeDataMediaUse = &mut sound_obj(sound).usage;
    let unload = step(sound as *mut c_void, sound_unload_step);
    // SAFETY: as sound_load_media
    unsafe { ee_data::media::ee_data_media_release(usage, &rust_media_lock(), &unload) };
    0
}

extern "C" fn music_load_step(song: *mut c_void) -> c_long {
    let m = music_obj(song as P);
    let mut id: i32 = 0;
    // SAFETY: live conductor and song file name
    let result = unsafe {
        ee_audio::sound::conductorobj::ee_sound_conductor_load_score(
            conductor(),
            ee_base::ustring::ee_uwstring_text(m.mFileName.rec),
            &mut id,
        )
    } as c_long;
    if result == 0 {
        m.mScoreID = id as c_long;
    }
    result
}

/// The music unload's song and the conductor's answer.
struct MusicUnload {
    song: P,
    result: c_long,
}

extern "C" fn music_unload_step(context: *mut c_void) -> c_long {
    // SAFETY: `music_unload_score`'s local
    let unload = unsafe { &mut *(context as *mut MusicUnload) };
    let m = music_obj(unload.song);
    // SAFETY: live conductor
    #[allow(clippy::unnecessary_cast)]
    let score_id = m.mScoreID as i32;
    unload.result =
        unsafe { ee_audio::sound::conductorobj::ee_sound_conductor_unload_score(conductor(), score_id) } as c_long;
    if unload.result == 5 {
        return 0;
    }
    m.mScoreID = -1;
    1
}

/// `EEMusicObject::LoadScore`: the score loaded on first use (a failed load leaves the count at 0).
pub fn music_load_score(song: P) -> c_long {
    let usage: *mut EeDataMediaUse = &mut music_obj(song).usage;
    let load = step(song as *mut c_void, music_load_step);
    // SAFETY: the song's live use; the steps outlive the call
    unsafe { ee_data::media::ee_data_media_acquire(usage, &rust_media_lock(), &load, &NO_STEP, true) }
}

/// `EEMusicObject::UnloadScore`: the last use unloads the score unless the conductor is busy with it (5).
pub fn music_unload_score(song: P) -> c_long {
    let mut unload = MusicUnload { song, result: 0 };
    let context = &mut unload as *mut MusicUnload as *mut c_void;
    let usage: *mut EeDataMediaUse = &mut music_obj(song).usage;
    let step = step(context, music_unload_step);
    // SAFETY: as `music_load_score`
    unsafe { ee_data::media::ee_data_media_release(usage, &rust_media_lock(), &step) };
    unload.result
}

/// `gMusicRandom` (EEMusicObject.cpp's song shuffle generator; `URandomIntegers()`: seed 1, reseeded by the
/// music table's load).
fn music_random() -> std::sync::MutexGuard<'static, ee_base::random::EeURandom> {
    static RANDOM: std::sync::Mutex<ee_base::random::EeURandom> = std::sync::Mutex::new(ee_base::random::EeURandom {
        seed: 1,
        multiplier: 0x343fd,
        modulus: 0x8000_0000,
        increment: 0x269ec3,
    });
    RANDOM.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn music_draw(_: *mut c_void, minimum: c_long, maximum: c_long) -> c_long {
    // SAFETY: the generator, held for the draw
    unsafe { ee_base::random::ee_urandom_generate_int(&mut *music_random(), minimum, maximum) }
}

/// `EEMusicObject::GetRandom(epoch)`: the next song of the epoch's shuffled order (reshuffled when it runs out),
/// NULL when the epoch has none (the music manager's, ee_audio music_ffi.rs).
#[no_mangle]
pub extern "C" fn ee_musiccpp_random_song(epoch: i32) -> *mut c_void {
    ee_data::tables::ee_data_songs_random(c_long::from(epoch), music_draw, std::ptr::null_mut())
}

// ---- the C++ forwards

#[no_mangle]
pub extern "C" fn ee_preload_delete_media_table() {
    delete_media_table()
}

/// # Safety
/// `object` is a live `EEGraphicObject`; `index` is writable.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_find_turret_part(
    object: *mut c_void,
    model: *const c_void,
    index: *mut c_ulong,
) -> c_long {
    let mut found = 0;
    let result = find_turret_part(object as P, model as P, &mut found);
    if result == 0 {
        // SAFETY: the caller's guarantee
        unsafe { *index = found };
    }
    result
}

#[no_mangle]
pub extern "C" fn ee_preload_unload_effects() {
    unload_effects()
}

/// # Safety
/// `effect` is a live `EEGraphicEffect`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_effect_media(effect: *mut c_void) -> *mut c_void {
    effect_media(
        effect as P,
        |kind| table::ee_gfx_geffect_kind_count(kind) as c_long,
        |kind, at| table::ee_gfx_geffect_kind_at(kind, at) as P,
    ) as *mut c_void
}

#[no_mangle]
pub extern "C" fn ee_preload_unload_sounds() {
    unload_sounds()
}

/// # Safety
/// `sound` is a live `EESoundObject`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_play_sound(sound: *mut c_void, volume: f32, pan: f32, pitch: f32) -> c_long {
    play_sound(sound as P, volume, pan, pitch)
}

/// # Safety
/// `file` is a live `FSFile` (the table's).
#[no_mangle]
pub unsafe extern "C" fn ee_preload_load_sounds(file: *mut c_void) -> c_long {
    load_sounds(file as P)
}

/// # Safety
/// As [`ee_preload_load_sounds`].
#[no_mangle]
pub unsafe extern "C" fn ee_preload_load_graphic_objects(file: *mut c_void) -> c_long {
    load_graphic_objects(file as P)
}

/// # Safety
/// As [`ee_preload_load_sounds`].
#[no_mangle]
pub unsafe extern "C" fn ee_preload_load_effects(file: *mut c_void) -> c_long {
    load_effects(file as P)
}

/// # Safety
/// As [`ee_preload_load_sounds`].
#[no_mangle]
pub unsafe extern "C" fn ee_preload_load_music(file: *mut c_void) -> c_long {
    load_music(file as P)
}

/// # Safety
/// `sound` is a live `EESoundObject`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_sound_load_media(sound: *mut c_void) -> c_long {
    sound_load_media(sound as P)
}

/// # Safety
/// As [`ee_preload_sound_load_media`].
#[no_mangle]
pub unsafe extern "C" fn ee_preload_sound_unload_media(sound: *mut c_void) -> c_long {
    sound_unload_media(sound as P)
}

/// # Safety
/// `song` is a live `EEMusicObject`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_music_load_score(song: *mut c_void) -> c_long {
    music_load_score(song as P)
}

/// # Safety
/// As [`ee_preload_music_load_score`].
#[no_mangle]
pub unsafe extern "C" fn ee_preload_music_unload_score(song: *mut c_void) -> c_long {
    music_unload_score(song as P)
}

// ---- EEMedia's kinds (LLE/UI round 8: were its vtable's LoadMedia/UnloadMedia overrides)

/// `EEGraphicObject` (the media table's).
pub const EE_MEDIA_KIND_GRAPHIC: usize = 0;
/// `EESoundObject`.
pub const EE_MEDIA_KIND_SOUND: usize = 1;
/// `EEMusicObject`.
pub const EE_MEDIA_KIND_MUSIC: usize = 2;
/// `EEGraphicEffect`.
pub const EE_MEDIA_KIND_EFFECT: usize = 3;

/// `EEMedia::LoadMedia` (`load`) / `UnloadMedia`: the object's own by its kind (`mMediaKind`, the base's first
/// member); all four kinds are Rust.
///
/// # Safety
/// `media` is a live `EEMedia` of a registered kind.
#[no_mangle]
pub unsafe extern "C" fn ee_media_load(media: *mut c_void, load: bool) -> c_long {
    // SAFETY: the caller's live object: its kind first
    let kind = unsafe { *(media as *const usize) };
    match kind {
        EE_MEDIA_KIND_SOUND if load => sound_load_media(media as P),
        EE_MEDIA_KIND_SOUND => sound_unload_media(media as P),
        EE_MEDIA_KIND_GRAPHIC if load => graphic_load_media(media as P),
        EE_MEDIA_KIND_GRAPHIC => graphic_unload_media(media as P),
        EE_MEDIA_KIND_MUSIC if load => music_load_score(record_owner(media, layout::layout().music_fields)),
        EE_MEDIA_KIND_MUSIC => music_unload_score(record_owner(media, layout::layout().music_fields)),
        EE_MEDIA_KIND_EFFECT if load => {
            effect_load(record_owner(media, layout::layout().graphic_effect_fields), false);
            0
        }
        EE_MEDIA_KIND_EFFECT => {
            effect_unload(record_owner(media, layout::layout().graphic_effect_fields));
            0
        }
        _ => 0,
    }
}

/// The object whose `EEMedia` base is `media`, that base being just before its record at `record` (`EEMedia` is
/// one pointer-sized word).
fn record_owner(media: *mut c_void, record: u64) -> P {
    media as P + std::mem::size_of::<usize>() - record as usize
}

extern "C" fn geffect_media_load(media: *mut c_void) {
    // SAFETY: a live graphic object of the effect (its kind first)
    unsafe { ee_media_load(media, true) };
}

extern "C" fn geffect_media_unload(media: *mut c_void) {
    // SAFETY: as geffect_media_load
    unsafe { ee_media_load(media, false) };
}

/// The graphics' loads for geffect_table.rs (by the media kind, as `EEGraphicObject::LoadMedia`/`UnloadMedia`).
const GEFFECT_HOST: table::EeGfxGeffectHost =
    table::EeGfxGeffectHost { media_load: geffect_media_load, media_unload: geffect_media_unload };

/// `EEGraphicEffect::Load(on_demand)`: the effect's graphic (or every graphic of its kind) and its linked effects
/// loaded; on demand, the effect recorded as not preloaded.
pub fn effect_load(effect: P, on_demand: bool) {
    // SAFETY: a live effect; the host lives as long as the program
    unsafe { table::ee_gfx_geffect_load(effect as *mut c_void, on_demand, &GEFFECT_HOST) };
}

/// `EEGraphicEffect::Unload()`: the effect's graphic (or every graphic of its kind) and its linked effects unloaded.
pub fn effect_unload(effect: P) {
    // SAFETY: as effect_load
    unsafe { table::ee_gfx_geffect_unload(effect as *mut c_void, &GEFFECT_HOST) };
}

/// [`effect_load`] for C++ (`EEGraphicEffect::Load`).
///
/// # Safety
/// `effect` is a live `EEGraphicEffect`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_effect_load(effect: *mut c_void, on_demand: bool) {
    effect_load(effect as P, on_demand)
}

/// [`effect_unload`] for C++ (`EEGraphicEffect::Unload`).
///
/// # Safety
/// `effect` is a live `EEGraphicEffect`.
#[no_mangle]
pub unsafe extern "C" fn ee_preload_effect_unload(effect: *mut c_void) {
    effect_unload(effect as P)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dump_lines_are_the_printf_texts() {
        assert_eq!(media_count_line(b"a.cem", b" (filename)", 3), b"\ta.cem (filename) has a media count of 3\n");
        assert_eq!(media_count_line(b"boom", b"", -1), b"\tboom has a media count of -1\n");
    }

    #[test]
    fn none_is_all_ones_in_32_bits() {
        assert!(is_none32(0xffff_ffff));
        assert!(is_none32(-1));
        assert!(!is_none32(0));
        assert!(!is_none32(0x1_0000_0000));
    }

    #[test]
    fn effects_without_entries_link_nothing() {
        // no effect in the table: no C++ call
        let links = [
            EeDataGraphicEffectLinks { media: 0, linked: [0, 1, 2] },
            EeDataGraphicEffectLinks { media: 0, linked: [5, 5, 5] },
        ];
        link_effects(&[0, 0], &links);
        link_effects(&[], &[]);
    }

    /// A table file in memory: the count, then records (no lead strings).
    struct Mem(Vec<u8>, usize);

    impl FsFile for Mem {
        fn read_u32(&mut self, value: &mut u32) -> i32 {
            if self.1 + 4 > self.0.len() {
                return 1;
            }
            *value = u32::from_le_bytes(self.0[self.1..self.1 + 4].try_into().unwrap());
            self.1 += 4;
            0
        }
        fn read_bytes(&mut self, out: &mut [u8]) -> (i32, u32) {
            let n = out.len().min(self.0.len() - self.1);
            out[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            (if n == out.len() { 0 } else { 1 }, n as u32)
        }
    }

    #[test]
    fn a_table_is_its_count_then_each_record_after_its_lead() {
        let mut file = Mem(vec![2, 0, 0, 0, 1, 2, 3, 4, 5, 6], 0);
        let mut seen = Vec::new();
        let mut leads = Vec::new();
        let result = read_records(
            &mut file,
            3,
            |n| {
                assert_eq!(n, 2);
                true
            },
            |i| leads.push(i),
            |i, r| seen.push((i, r.to_vec())),
        );
        assert_eq!(result, 0);
        assert_eq!(leads, [0, 1]);
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 5, 6])]);
    }

    #[test]
    fn a_short_record_is_still_handed_on_and_its_status_returned() {
        let mut file = Mem(vec![2, 0, 0, 0, 1, 2, 3, 4], 0);
        let mut seen = Vec::new();
        let result = read_records(&mut file, 3, |_| true, |_| {}, |i, r| seen.push((i, r.to_vec())));
        assert_eq!(result, 1);
        // the buffer keeps the last record's bytes past a short read
        assert_eq!(seen, [(0, vec![1, 2, 3]), (1, vec![4, 2, 3])]);
    }

    #[test]
    fn no_count_or_a_refused_begin_reads_no_record() {
        let mut file = Mem(vec![1, 0], 0);
        assert_eq!(read_records(&mut file, 3, |_| panic!("no count"), |_| {}, |_, _| panic!()), 1);
        let mut file = Mem(vec![1, 0, 0, 0, 9, 9, 9], 0);
        assert_eq!(read_records(&mut file, 3, |_| false, |_| panic!(), |_, _| panic!()), 0);
        assert_eq!(file.1, 4);
    }
}

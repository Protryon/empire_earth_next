//! The scenario manager's own numbers (`class EEScenarioManager : public FSPersistent, public EeScenarioManagerFields`,
//! ee/EEScenarioManager.h: the clocks, the id counters, the cinematic and dialog flags, with their C++ names and
//! types), its timed effects' queue ([`EeScenarioTimedQueue`]), `Reset`'s numbers, and the manager's `Load` and `Save`
//! over the [`super::stream`] (the elements, media strings and dialog messages by operation).

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::scenario::stream::{SavedText, ScenarioElementKind, Seq, Stream};

/// `EEScenarioManager`'s numbers, in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioManagerFields {
    pub game_result: i32,
    /// The camera zoom `StartCinematic` saves.
    pub saved_zoom: f32,
    pub start_x: f32,
    pub start_y: f32,
    /// The scenario clock (ms).
    pub time: f32,
    /// The time since the last trigger round (ms).
    pub trigger_timer: f32,
    pub cinematic_start_time: f32,
    pub saved_camera_mode: i32,
    pub next_trigger_id: u32,
    pub next_condition_id: u32,
    pub next_effect_id: u32,
    pub next_object_id: u32,
    pub next_area_id: u32,
    /// Set by `Reset`: new pending effects are not recorded until `ApplyPendingEffects` has run.
    pub b234: bool,
    pub is_moving_camera: bool,
    pub show_debug_ids: bool,
    /// In-flight presentation, transient like the original showing flag.
    pub showing_dialog: Option<super::round::DialogId>,
    /// How long it is still shown, in a game with several people (`shared_messages`).
    pub playing: Option<super::shared_messages::Playing>,
    /// Transient request consumed after the round capture, cleared on reset.
    pub is_ending_cinematic: bool,
}

/// The manager's element lists (once its six `std::vector`s of C++ objects): by `ScenarioElementKind`
/// (lists.rs), the elements' typed generational ids in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioLists {
    pub lists: [Vec<crate::ids::ScenarioElementId>; 6],
}

impl EeScenarioLists {
    /// List `list` (`ScenarioElementKind`).
    pub fn list(&self, list: crate::scenario::lists::ScenarioElementKind) -> &Vec<crate::ids::ScenarioElementId> {
        &self.lists[list as usize]
    }
    pub fn list_mut(
        &mut self,
        list: crate::scenario::lists::ScenarioElementKind,
    ) -> &mut Vec<crate::ids::ScenarioElementId> {
        &mut self.lists[list as usize]
    }
}

/// One timed effect (`EESMTimedEffect`): an `effects` index, the scenario time it is due, the cinematic flag, and
/// whether it has run (the round erases those).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioTimedEntry {
    pub effect_index: u32,
    pub time: u32,
    pub is_in_cinematic: bool,
    pub has_run: bool,
}

/// The manager's timed effects, kept sorted by time (stably: equal times in the order they came).
#[derive(Clone, Debug, Default)]
pub struct EeScenarioTimedQueue {
    pub entries: Vec<EeScenarioTimedEntry>,
}

impl EeScenarioTimedQueue {
    /// `std::stable_sort` by `time` (`EESMTimedEffectLess`).
    fn sort(&mut self) {
        self.entries.sort_by_key(|e| e.time);
    }

    /// `AddTimedEffect(effect, time, cinematic)`: appended (`long` stored as `unsigned long`), then sorted.
    pub fn add(&mut self, effect: i32, time: u32, cinematic: bool) {
        self.entries.push(EeScenarioTimedEntry {
            effect_index: effect as u32,
            time,
            is_in_cinematic: cinematic,
            has_run: false,
        });
        self.sort();
    }

    /// `RemoveTimedEffects(effect)`: every entry of the effect (`unsigned long == long`: the C++'s conversion).
    pub fn remove_effect(&mut self, effect: i32) {
        self.entries.retain(|e| e.effect_index != effect as u32);
    }

    /// `RenumberEffects`' part: entries of `old` follow it to `new`, or go when `new` is "none" (`UIsNone32`).
    pub fn renumber(&mut self, old: u32, new: u32) {
        if new as u32 == u32::MAX {
            self.entries.retain(|e| e.effect_index != old);
        } else {
            for e in self.entries.iter_mut().filter(|e| e.effect_index == old) {
                e.effect_index = new;
            }
        }
    }

    /// `RemapEffects`' part (`EERemapID`): each index through the map (`olds[i]` -> `news[i]`), 0 when unmapped.
    pub fn remap(&mut self, olds: &[u32], news: &[u32]) {
        for e in &mut self.entries {
            e.effect_index = olds.iter().position(|&o| o == e.effect_index).map_or(0, |i| news[i]);
        }
    }

    /// `SetTimedEffectHasRun(effect, flag)`: the first entry of the effect (its `effects` index, `None` when the
    /// effect is not in the list: no entry matches) whose flag differs.
    pub fn set_has_run(&mut self, effect: Option<u32>, flag: bool) {
        let Some(effect) = effect else { return };
        if let Some(e) = self.entries.iter_mut().find(|e| e.effect_index == effect && e.has_run != flag) {
            e.has_run = flag;
        }
    }

    /// `EndCinematic`'s part: the entries outside the cinematic are delayed by `shift` (`(long)elapsed + 3000`,
    /// added to the `unsigned long`), the cinematic's unrun ones marked run; then sorted again.
    pub fn end_cinematic(&mut self, shift: i32) {
        for e in &mut self.entries {
            if !e.is_in_cinematic {
                e.time = e.time.wrapping_add(shift as u32);
            } else if !e.has_run {
                e.has_run = true;
            }
        }
        self.sort();
    }

    /// The round's end: every entry that has run is erased (from the back, as the original).
    pub fn erase_run(&mut self) {
        self.entries.retain(|e| !e.has_run);
    }
}

/// `Reset`'s numbers: the clocks, counters and flags (the camera's saved zoom and mode are left), the queue
/// emptied.
pub fn reset(f: &mut EeScenarioManagerFields, q: &mut EeScenarioTimedQueue) {
    f.is_moving_camera = false;
    f.time = 0.0;
    f.trigger_timer = 0.0;
    f.cinematic_start_time = 0.0;
    f.next_trigger_id = 0;
    f.next_condition_id = 0;
    f.next_effect_id = 0;
    f.start_x = 0.0;
    f.next_object_id = 0;
    f.next_area_id = 0;
    f.game_result = 0;
    f.start_y = 0.0;
    q.entries.clear();
    f.show_debug_ids = false;
    f.showing_dialog = None;
    f.playing = None;
    f.is_ending_cinematic = false;
    f.b234 = true;
}

/// A list of elements read as the original's: its count, then each element's `Load` (the caller creates it and keeps or
/// drops it) until one fails.
fn load_elements<S: Stream>(q: &mut Seq<S>, kind: ScenarioElementKind) {
    let mut count: u32 = 0;
    q.ulong(&mut count);
    let mut i: u32 = 0;
    while q.ok() && i < count {
        q.r = q.s.element_load(kind);
        i += 1;
    }
}

/// Load after reset, retaining each complete timed entry even if a later read fails.
/// The metadata scanner passes `None` to skip storing the queue.
pub fn load<S: Stream>(
    s: &mut S,
    f: &mut EeScenarioManagerFields,
    minor: u32,
    mut timed: Option<&mut Vec<EeScenarioTimedEntry>>,
) -> i32 {
    let mut q = Seq::new(s);
    load_elements(&mut q, ScenarioElementKind::Triggers);
    load_elements(&mut q, ScenarioElementKind::Conditions);
    load_elements(&mut q, ScenarioElementKind::Effects);
    load_elements(&mut q, ScenarioElementKind::Objects);
    load_elements(&mut q, ScenarioElementKind::Areas);
    let mut count: u32 = 0;
    q.ulong(&mut count);
    let mut i: u32 = 0;
    while q.ok() && i < count {
        let (mut effect, mut time, mut cinematic): (u32, u32, bool) = (0, 0, false);
        q.ulong(&mut effect);
        q.ulong(&mut time);
        q.bool(&mut cinematic);
        if !q.ok() {
            return q.r;
        }
        if let Some(entries) = &mut timed {
            entries.push(EeScenarioTimedEntry {
                effect_index: effect,
                time,
                is_in_cinematic: cinematic,
                has_run: false,
            });
        }
        i += 1;
    }
    load_elements(&mut q, ScenarioElementKind::Pending);
    q.ulong(&mut f.next_trigger_id);
    q.ulong(&mut f.next_condition_id);
    q.ulong(&mut f.next_effect_id);
    q.ulong(&mut f.next_object_id);
    q.ulong(&mut f.next_area_id);
    q.float(&mut f.time);
    q.float(&mut f.trigger_timer);
    if q.ok() {
        q.r = q.s.media(false);
    }
    // written only from minor version 0x14 on (Save): older files go straight on to the debug-ID flag
    if minor >= 0x14 {
        q.bool(&mut f.is_moving_camera);
        q.float(&mut f.start_x);
        q.float(&mut f.start_y);
    }
    q.bool(&mut f.show_debug_ids);
    if q.ok() {
        q.r = q.s.messages(false);
    }
    q.string(SavedText::ExportName);
    q.string(SavedText::LastChat);
    q.r
}

/// One section of the manager's save: the count (always written), then elements `first..count + first` until one
/// fails; the section's result.
fn save_elements<S: Stream>(s: &mut S, kind: ScenarioElementKind, first: u32) -> i32 {
    let count = s.element_count(kind).wrapping_sub(first);
    let mut r = s.write_ulong(count);
    if r == 0 {
        let mut i = first;
        while i < count.wrapping_add(first) {
            r = s.element_save(kind, i);
            if r != 0 {
                break;
            }
            i += 1;
        }
    }
    r
}

/// `EEScenarioManager::Save`: the elements but the built-ins (the first condition, effect and object, the first
/// two areas), the timed and pending effects, the counters, clocks, media strings, start camera and dialog
/// messages. The first error of the first five sections, else the rest's (each section's count is written whatever
/// came before; the timed effects only after a good areas section).
pub fn save<S: Stream>(s: &mut S, f: &EeScenarioManagerFields, timed: &[EeScenarioTimedEntry], minor: u32) -> i32 {
    let mut first = 0;
    let mut r = 0;
    for (kind, from) in [
        (ScenarioElementKind::Triggers, 0),
        (ScenarioElementKind::Conditions, 1),
        (ScenarioElementKind::Effects, 1),
        (ScenarioElementKind::Objects, 1),
        (ScenarioElementKind::Areas, 2),
    ] {
        r = save_elements(s, kind, from);
        if first == 0 {
            first = r;
        }
    }
    let count = timed.len() as u32;
    if r == 0 {
        r = s.write_ulong(count);
    }
    if r == 0 {
        for e in timed {
            r = s.write_ulong(e.effect_index);
            if r == 0 {
                r = s.write_ulong(e.time);
            }
            if r == 0 {
                r = s.write_bool(e.is_in_cinematic);
            }
            if r != 0 {
                break;
            }
        }
    }
    if first == 0 {
        first = r;
    }
    let count = s.element_count(ScenarioElementKind::Pending);
    r = s.write_ulong(count);
    if r == 0 {
        let mut k: u32 = 0;
        while k < count {
            r = s.element_save(ScenarioElementKind::Pending, k);
            if r != 0 {
                break;
            }
            k += 1;
        }
        let mut q = Seq { s, r };
        q.put_ulong(f.next_trigger_id);
        q.put_ulong(f.next_condition_id);
        q.put_ulong(f.next_effect_id);
        q.put_ulong(f.next_object_id);
        q.put_ulong(f.next_area_id);
        q.put_float(f.time);
        q.put_float(f.trigger_timer);
        if q.ok() {
            q.r = q.s.media(true);
        }
        if q.ok() {
            if minor >= 0x14 {
                q.put_bool(f.is_moving_camera);
                q.put_float(f.start_x);
                q.put_float(f.start_y);
            }
            q.put_bool(f.show_debug_ids);
            if q.ok() {
                q.r = q.s.messages(true);
            }
            q.put_string(SavedText::ExportName);
            q.put_string(SavedText::LastChat);
        }
        r = q.r;
    }
    if first != 0 {
        first
    } else {
        r
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)] // the tests set a few fields of a sample
mod tests {
    use super::*;
    use crate::scenario::stream::Bytes;

    fn entry(effect: u32, time: u32, cinematic: bool, run: bool) -> EeScenarioTimedEntry {
        EeScenarioTimedEntry { effect_index: effect, time, is_in_cinematic: cinematic, has_run: run }
    }

    #[test]
    fn the_queue_stays_sorted_by_time_and_stable() {
        let mut q = EeScenarioTimedQueue::default();
        q.add(1, 500, false);
        q.add(2, 100, true);
        q.add(3, 500, false);
        q.add(4, 100, false);
        q.add(-1, 0, false);
        let order: Vec<u32> = q.entries.iter().map(|e| e.effect_index).collect();
        assert_eq!(order, vec![(-1 as i32) as u32, 2, 4, 1, 3]);
        q.remove_effect(-1);
        q.remove_effect(4);
        let order: Vec<u32> = q.entries.iter().map(|e| e.effect_index).collect();
        assert_eq!(order, vec![2, 1, 3]);
    }

    #[test]
    fn renumber_moves_or_drops_and_remap_zeroes_the_unmapped() {
        let mut q = EeScenarioTimedQueue { entries: vec![entry(3, 1, false, false), entry(4, 2, false, false)] };
        q.renumber(3, 7);
        assert_eq!(q.entries[0].effect_index, 7);
        q.renumber(7, 0xffff_ffff);
        assert_eq!(q.entries, vec![entry(4, 2, false, false)]);
        q.entries.push(entry(9, 3, false, false));
        q.remap(&[4, 5], &[6, 4]);
        assert_eq!(q.entries.iter().map(|e| e.effect_index).collect::<Vec<_>>(), vec![6, 0]);
    }

    #[test]
    fn set_has_run_changes_the_first_entry_whose_flag_differs() {
        let mut q = EeScenarioTimedQueue {
            entries: vec![entry(2, 1, false, false), entry(2, 2, false, true), entry(2, 3, false, true)],
        };
        q.set_has_run(Some(2), false);
        assert_eq!(q.entries.iter().map(|e| e.has_run).collect::<Vec<_>>(), vec![false, false, true]);
        q.set_has_run(None, true);
        q.set_has_run(Some(5), true);
        assert_eq!(q.entries.iter().map(|e| e.has_run).collect::<Vec<_>>(), vec![false, false, true]);
    }

    #[test]
    fn end_cinematic_delays_the_rest_marks_the_cinematic_run_and_sorts() {
        let mut q = EeScenarioTimedQueue {
            entries: vec![entry(1, 100, false, false), entry(2, 200, true, false), entry(3, 300, true, true)],
        };
        q.end_cinematic(4000);
        assert_eq!(q.entries, vec![entry(2, 200, true, true), entry(3, 300, true, true), entry(1, 4100, false, false)]);
        // the unsigned long wraps
        let mut q = EeScenarioTimedQueue { entries: vec![entry(1, 100, false, false)] };
        q.end_cinematic(-200);
        assert_eq!(q.entries[0].time, (100 as u32).wrapping_sub(200));
        q.erase_run();
        assert_eq!(q.entries.len(), 1);
        q.entries[0].has_run = true;
        q.erase_run();
        assert!(q.entries.is_empty());
    }

    #[test]
    fn reset_zeroes_the_clocks_and_counters_and_keeps_the_camera() {
        let mut f = EeScenarioManagerFields {
            game_result: 3,
            saved_zoom: 2.5,
            time: 9.0,
            saved_camera_mode: 4,
            next_area_id: 8,
            showing_dialog: Some(super::super::round::DialogId(1)),
            is_ending_cinematic: true,
            ..Default::default()
        };
        let mut q = EeScenarioTimedQueue { entries: vec![entry(1, 1, false, false)] };
        reset(&mut f, &mut q);
        assert_eq!(
            f,
            EeScenarioManagerFields { saved_zoom: 2.5, saved_camera_mode: 4, b234: true, ..Default::default() }
        );
        assert!(q.entries.is_empty());
    }

    fn sample() -> (EeScenarioManagerFields, Vec<EeScenarioTimedEntry>, Bytes) {
        let f = EeScenarioManagerFields {
            start_x: 12.5,
            start_y: -3.0,
            time: 81500.0,
            trigger_timer: 250.0,
            next_trigger_id: 4,
            next_condition_id: 5,
            next_effect_id: 6,
            next_object_id: 7,
            next_area_id: 8,
            is_moving_camera: true,
            show_debug_ids: true,
            ..Default::default()
        };
        let timed = vec![entry(3, 90000, false, false), entry(1, 95000, true, false)];
        let mut b = Bytes::default();
        // the built-ins first: one condition, effect and object, two areas
        b.elements = [vec![10, 11], vec![0, 20], vec![0, 30, 31], vec![0], vec![0, 1, 40], vec![50]];
        b.set_strings([(SavedText::ExportName, b"export"), (SavedText::LastChat, b"chat")]);
        b.media = 0x77;
        b.messages = 0x66;
        (f, timed, b)
    }

    fn fresh() -> Bytes {
        let mut b = Bytes::default();
        b.elements = [vec![], vec![0], vec![0], vec![0], vec![0, 1], vec![]];
        b
    }

    #[test]
    fn pending_cinematic_exit_keeps_the_legacy_manager_stream() {
        let (mut f, timed, mut baseline) = sample();
        let (_, _, mut pending) = sample();
        assert_eq!(save(&mut baseline, &f, &timed, 0x14), 0);
        f.is_ending_cinematic = true;
        assert_eq!(save(&mut pending, &f, &timed, 0x14), 0);
        assert_eq!(baseline.data, pending.data);
    }

    #[test]
    fn the_manager_round_trips_without_its_built_ins() {
        let (f, timed, mut b) = sample();
        assert_eq!(save(&mut b, &f, &timed, 0x14), 0);
        // 7 counts (the timed effects' too) + 7 elements, 2 x (2 longs + bool), 5 counters, 2 clocks, media, 1 + 2 x 4 camera, 1 debug,
        // messages, two strings (size + bytes + NUL)
        assert_eq!(b.data.len(), 7 * 4 + 7 * 4 + 2 * 9 + 5 * 4 + 2 * 4 + 4 + 9 + 1 + 4 + (4 + 7) + (4 + 5));
        let mut r = fresh();
        r.data = b.data.clone();
        let mut g = EeScenarioManagerFields::default();
        let mut got = Vec::new();
        assert_eq!(load(&mut r, &mut g, 0x14, Some(&mut got)), 0);
        assert_eq!(g, f);
        assert_eq!(got, timed);
        assert_eq!(r.elements, b.elements);
        assert_eq!(r.strings, b.strings);
        assert_eq!((r.media, r.messages), (0x77, 0x66));
        assert_eq!(r.at, r.data.len());
    }

    #[test]
    fn before_minor_0x14_there_is_no_start_camera() {
        let (f, timed, mut b) = sample();
        assert_eq!(save(&mut b, &f, &timed, 0x13), 0);
        let mut r = fresh();
        r.data = b.data.clone();
        let mut g = EeScenarioManagerFields::default();
        assert_eq!(load(&mut r, &mut g, 0x13, None), 0);
        assert_eq!((g.is_moving_camera, g.start_x, g.start_y, g.show_debug_ids), (false, 0.0, 0.0, true));
        assert_eq!(r.at, r.data.len());
    }

    #[test]
    fn a_failed_element_stops_the_load_with_its_error() {
        let (f, timed, mut b) = sample();
        assert_eq!(save(&mut b, &f, &timed, 0x14), 0);
        let mut r = fresh();
        r.data = b.data.clone();
        r.fail_element_after = Some(3);
        let mut g = EeScenarioManagerFields::default();
        let mut got = Vec::new();
        assert_eq!(load(&mut r, &mut g, 0x14, Some(&mut got)), 9);
        assert_eq!(r.elements[0], vec![10, 11]);
        assert_eq!(r.elements[1], vec![0, 20]);
        assert_eq!(r.elements[2], vec![0]);
        assert!(got.is_empty());
        assert_eq!(g, EeScenarioManagerFields::default());
        // a file cut inside the timed effects: the entries read before stay, the rest is not read
        let mut r = fresh();
        // the five sections (5 counts, 6 elements), the timed count, one entry and the next one's index
        r.data = b.data[..5 * 4 + 6 * 4 + 4 + 9 + 4].to_vec();
        let mut got = Vec::new();
        assert_eq!(load(&mut r, &mut g, 0x14, Some(&mut got)), 9);
        assert_eq!(got, vec![timed[0]]);
    }
}

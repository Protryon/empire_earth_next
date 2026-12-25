//! A research command reads the selection until it can issue a queue edit.
//! The shortest queue wins for upgrades, technologies of no kind and non-scenario heroes.
//! Other orders visit every eligible building and may enqueue five times.

use crate::ids::{ClassId, PlayerHandle, SavedUnitId, TechnologyId};
use crate::tech_tree_ids::EETechKind;
use crate::unit_ids::EEUnitActionID;
use crate::units::host::{GroupRef, Host, EE_UNIT_ID_NONE};

/// the best building's queue before any (`theBestQueue`)
const NO_QUEUE: usize = 10000;

/// A technology node as the research order reads it (`player->GetTechTree()->Get(technology)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResearchNode {
    /// `None` for a number of the table that names no kind.
    pub kind: Option<EETechKind>,
    /// `mData->mUnitClass > 0 && gUnitClassTable[it] && its mAIKind == AiKind::HERO`
    pub hero: bool,
    /// Match rule sampled with the selected technology.
    pub scenario: bool,
    /// `gCivPowersManager.GetPower(kCivPowerBundeswehr, power) && power.mTechnology == mData->mPrerequisite1`
    pub bundeswehr: bool,
    /// `mData->mMakesUnit`
    pub makes_unit: bool,
    /// `EEIsEpochID(technology)`
    pub epoch: bool,
}

/// The dry sweep logs the complex id even for rejected buildings.
pub struct Candidate {
    pub complex: u32,
    pub eligible: bool,
}

impl Candidate {
    pub(super) fn check(
        complex: u32,
        selected: Option<super::store::EeUnitRecord>,
        building_type: Option<ClassId>,
        shares: impl FnOnce() -> bool,
        built: impl FnOnce() -> bool,
    ) -> Self {
        let eligible = selected
            .is_some_and(|unit| unit.hit_points > 0 && (unit.unit_type == building_type || shares()))
            && complex != EE_UNIT_ID_NONE
            && built();
        Self { complex, eligible }
    }
}

/// The live implementation borrows a World. Fixtures use their own records.
pub(super) trait ResearchRead {
    fn building(&mut self, id: u32) -> Option<ClassId>;
    fn members(&mut self, selection: GroupRef, ids: &mut Vec<u32>);
    fn research_node(&mut self, player: Option<PlayerHandle>, technology: TechnologyId) -> Option<ResearchNode>;
    fn research_candidate(&mut self, unit: u32, building_type: Option<ClassId>) -> Candidate;
    fn unit_research_state(&mut self, unit: u32) -> (usize, Option<TechnologyId>, bool);
    fn alive(&mut self, unit: u32) -> bool;
}

pub(super) enum Selection {
    Group(GroupRef),
    Ids(Vec<u32>),
}

/// Membership and the clicked technology are fixed at issue time. The
/// next candidate and any interruption depend on the most recent queue.
pub(super) struct Research {
    player: Option<PlayerHandle>,
    technology: TechnologyId,
    five: bool,
    start: Option<(Selection, SavedUnitId)>,
    building: Option<ClassId>,
    ids: std::vec::IntoIter<u32>,
    single: bool,
    power: bool,
    front: bool,
    repeat: Option<(u32, u32, u8)>,
}

pub(super) struct Queue {
    unit: u32,
    front: bool,
    interrupt: bool,
}

impl Queue {
    pub(super) fn issue(self, host: &mut impl Host, technology: TechnologyId, sim_world: &mut crate::World) {
        if self.interrupt {
            host.unit_start_action(self.unit, EEUnitActionID::kActionIdle, sim_world);
        }
        host.unit_queue_research(self.unit, technology, self.front, sim_world);
    }
}

impl Research {
    pub(super) fn new(
        player: Option<PlayerHandle>,
        selection: Selection,
        building: SavedUnitId,
        technology: TechnologyId,
        five: bool,
    ) -> Self {
        Self {
            player,
            technology,
            five,
            start: Some((selection, building)),
            building: None,
            ids: Vec::new().into_iter(),
            single: false,
            power: false,
            front: false,
            repeat: None,
        }
    }

    /// Return the next order to issue outside the read. The dry sweep records
    /// every examined candidate, including rejections, in selection order.
    pub(super) fn next(&mut self, view: &mut impl ResearchRead, mut examined: impl FnMut(u32, u32)) -> Option<Queue> {
        if let Some((selection, id)) = self.start.take() {
            self.building = Some(view.building(id.raw())?);
            let node = view.research_node(self.player, self.technology)?;
            self.single = matches!(node.kind, None | Some(EETechKind::kTechKindNone | EETechKind::kTechKindUpgrade))
                || (node.hero && !node.scenario);
            self.power = !node.hero && node.kind == Some(EETechKind::kTechKindRepeatable) && node.bundeswehr;
            self.front = node.epoch || self.power;
            self.ids = match selection {
                Selection::Group(group) => {
                    let mut ids = Vec::new();
                    if !group.is_missing() {
                        view.members(group, &mut ids);
                    }
                    ids
                }
                Selection::Ids(ids) => ids,
            }
            .into_iter();
        }
        let (other, unit, remaining) = if let Some(repeat) = self.repeat.take() {
            repeat
        } else {
            let mut best = None;
            let mut shortest = NO_QUEUE;
            for other in self.ids.by_ref() {
                let Candidate { complex, eligible } = view.research_candidate(other, self.building);
                examined(other, complex);
                if !eligible {
                    continue;
                }
                if !self.single {
                    best = Some((other, complex, if self.five { 4 } else { 0 }));
                    break;
                }
                let (queued, current, _) = view.unit_research_state(complex);
                let len = queued + usize::from(current.is_some());
                if len < shortest {
                    shortest = len;
                    best = Some((other, complex, 0));
                }
            }
            best?
        };
        if remaining > 0 {
            self.repeat = Some((other, unit, remaining - 1));
        }
        let interrupt = self.power && {
            let (_, current, disabled) = view.unit_research_state(unit);
            current.is_some_and(|current| {
                view.alive(other)
                    && !disabled
                    && view.research_node(self.player, current).is_some_and(|node| node.makes_unit)
            })
        };
        Some(Queue { unit, front: self.front, interrupt })
    }
}

#[cfg(test)]
fn research_technology(
    host: &mut super::host::tests::MockHost,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    building: u32,
    technology: TechnologyId,
    five: bool,
    sim_world: &mut crate::World,
) {
    let mut order = Research::new(player, Selection::Group(selection), SavedUnitId::new(building), technology, five);
    while let Some(queue) = order.next(host, |_, _| {}) {
        queue.issue(host, technology, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::PlayerHandle;
    use crate::units::host::tests::{Call, MockHost};
    use crate::units::kinds::ObjectKind;
    use crate::units::store::EeUnitRecord;

    const P: usize = 0x500;
    const S: usize = 0x10;
    const BARRACKS: ClassId = ClassId::new(0x30);
    const A: u32 = 0x0100_0001;
    const B: u32 = 0x0100_0002;
    const C: u32 = 0x0100_0003;

    fn r<T: crate::units::host::Numbered>(tag: usize) -> T {
        T::numbered(tag)
    }

    fn unit(id: u32, unit_type: ClassId) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: id >> 24,
            player: Some(PlayerHandle::fixture(P)),
            object_kind: ObjectKind::ComplexUnit,
            unit_type: Some(unit_type),
            hit_points: 100,
            built: true,
            goal_kind: None,
            ..Default::default()
        }
    }

    fn host(kind: Option<EETechKind>) -> MockHost {
        let mut h = MockHost::default();
        h.units.insert(A, unit(A, BARRACKS));
        h.units.insert(B, unit(B, BARRACKS));
        h.units.insert(C, unit(C, ClassId::new(0x31)));
        h.groups.insert(S, vec![A, B, C]);
        h.research_nodes.insert(77, ResearchNode { kind, ..Default::default() });
        h
    }

    fn queued(h: &MockHost) -> Vec<(u32, i32, bool)> {
        h.calls
            .iter()
            .filter_map(|c| match c {
                Call::QueueResearch(u, t, f) => Some((*u, *t, *f)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn dry_research_records_rejected_candidates_and_the_first_shortest_queue() {
        let mut records = host(None);
        let mut dry = crate::units::dry::DryHost::new(MockHost::default(), &[B, C, A], &());
        dry.research(&mut records, r(P), SavedUnitId::new(A), TechnologyId::new(77), true, &mut crate::World::new());
        assert_eq!(dry.finish(), (vec![35, B, B, 35, C, C, 35, A, A, 94, B, 77, 0], 0));
        assert!(queued(&records).is_empty());
    }

    #[test]
    fn membership_is_frozen_but_the_next_building_is_rechecked_after_a_queue_edit() {
        let mut records = host(Some(EETechKind::kTechKindUnit));
        let mut order = Research::new(r(P), Selection::Group(r(S)), SavedUnitId::new(A), TechnologyId::new(77), false);
        assert_eq!(order.next(&mut records, |_, _| {}).unwrap().unit, A);
        records.groups.get_mut(&S).unwrap().clear();
        records.units.get_mut(&B).unwrap().hit_points = 0;
        records.shares_research.push(C);
        assert_eq!(order.next(&mut records, |_, _| {}).unwrap().unit, C);
        assert!(order.next(&mut records, |_, _| {}).is_none());
    }

    #[test]
    fn candidate_checks_the_selected_object_and_the_linked_building_separately() {
        let mut h = host(Some(EETechKind::kTechKindUnit));
        h.objects.insert(C, h.units.remove(&C).unwrap());
        h.complex_of.insert(C, B);
        h.shares_research.push(C);
        let candidate = h.research_candidate(C, Some(BARRACKS));
        assert_eq!(candidate.complex, B);
        assert!(candidate.eligible);
        h.units.get_mut(&B).unwrap().built = false;
        assert!(!h.research_candidate(C, Some(BARRACKS)).eligible);
        h.complex_of.insert(C, EE_UNIT_ID_NONE);
        assert!(!h.research_candidate(C, Some(BARRACKS)).eligible);
    }

    #[test]
    fn every_building_of_the_type_queues_it_five_times_when_asked() {
        let sim_world = &mut crate::World::new();
        let mut h = host(Some(EETechKind::kTechKindUnit));
        h.shares_research.push(C);
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), false, sim_world);
        assert_eq!(queued(&h), vec![(A, 77, false), (B, 77, false), (C, 77, false)]);
        let mut h = host(Some(EETechKind::kTechKindUnit));
        h.units.get_mut(&B).unwrap().built = false;
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), true, sim_world);
        assert_eq!(queued(&h), vec![(A, 77, false); 5]);
        // a dead building, an unknown technology: nothing
        let mut h = host(Some(EETechKind::kTechKindUnit));
        h.units.get_mut(&A).unwrap().hit_points = 0;
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), false, sim_world);
        research_technology(&mut h, r(P), r(S), B, TechnologyId::new(78), false, sim_world);
        assert!(queued(&h).is_empty());
    }

    #[test]
    fn upgrades_and_technologies_of_no_kind_go_to_the_shortest_queue() {
        let sim_world = &mut crate::World::new();
        for kind in [None, Some(EETechKind::kTechKindNone), Some(EETechKind::kTechKindUpgrade)] {
            let mut h = host(kind);
            h.research_states.insert(A, (2, None, false));
            h.research_states.insert(B, (1, Some(TechnologyId::new(5)), false));
            research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), true, sim_world);
            // A: 2, B: 1 + the one in progress = 2: the first wins the tie
            assert_eq!(queued(&h), vec![(A, 77, false)]);
        }
        let mut h = host(Some(EETechKind::kTechKindNone));
        h.research_states.insert(A, (3, None, false));
        h.research_states.insert(B, (1, None, false));
        research_technology(&mut h, r(P), r(S), B, TechnologyId::new(77), false, sim_world);
        assert_eq!(queued(&h), vec![(B, 77, false)]);
    }

    #[test]
    fn a_hero_goes_to_one_building_outside_a_scenario() {
        let sim_world = &mut crate::World::new();
        let mut h = host(Some(EETechKind::kTechKindUnit));
        h.research_nodes.insert(
            77,
            ResearchNode { kind: Some(EETechKind::kTechKindUnit), hero: true, epoch: true, ..Default::default() },
        );
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), false, sim_world);
        assert_eq!(queued(&h), vec![(A, 77, true)]);
        h.calls.clear();
        h.scenario = true;
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), false, sim_world);
        assert_eq!(queued(&h), vec![(A, 77, true), (B, 77, true)]);
    }

    #[test]
    fn the_bundeswehr_power_interrupts_unit_making_research_and_queues_first() {
        let sim_world = &mut crate::World::new();
        let mut h = host(Some(EETechKind::kTechKindRepeatable));
        h.research_nodes.insert(
            77,
            ResearchNode { kind: Some(EETechKind::kTechKindRepeatable), bundeswehr: true, ..Default::default() },
        );
        h.research_nodes.insert(5, ResearchNode { makes_unit: true, ..Default::default() });
        h.research_nodes.insert(6, ResearchNode::default());
        h.research_states.insert(A, (0, Some(TechnologyId::new(5)), false));
        h.research_states.insert(B, (0, Some(TechnologyId::new(6)), false));
        research_technology(&mut h, r(P), r(S), A, TechnologyId::new(77), false, sim_world);
        assert_eq!(queued(&h), vec![(A, 77, true), (B, 77, true)]);
        assert!(h.calls.contains(&Call::StartAction(A, EEUnitActionID::kActionIdle)));
        assert!(!h.calls.contains(&Call::StartAction(B, EEUnitActionID::kActionIdle)));
    }
}

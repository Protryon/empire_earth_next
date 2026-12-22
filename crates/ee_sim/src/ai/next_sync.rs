//! Shared AI checksum arithmetic and diagnostic details, over the same World borrow.

/// As with synchronization, schedule slots come from the published RTS
/// header. A human occupies a slot but does not enter the computer roster.
pub(super) fn computer_players(view: Option<crate::world::view::ArenaView<'_>>) -> Vec<super::CpHandle> {
    view.into_iter().flat_map(|v| v.published_players()).filter_map(super::CpHandle::published).collect()
}

/// The unit checksum, then the physics counters, sampled before player synchronization.
pub(super) struct TraceHash {
    pub time: u32,
    pub units: [u32; 3],
    pub seed: u32,
    pub inputs: i32,
}

impl TraceHash {
    pub(super) fn line(&self, checksum: u32) -> String {
        let Self { time, units: [tick, count, units], seed, inputs } = self;
        format!(
            "EE-AI {time} p0 sim hash pt={tick} units={count}/{units:08x} rng={seed:08x} inputs={inputs} \
             ai={checksum:08x} | f=0 w=0 s=0 g=0 i=0\n"
        )
    }
}

/// Sample the published player slots and their AI state in the same arena.
/// Staged players do not participate before the roster is published.
pub fn checksum(world: &crate::World) -> u32 {
    let Some(view) = crate::world::WorldView::from_world(world) else { return 0 };
    sync_state_in(world, view.published_players().map(|p| p.handle()), None)
}

pub(crate) fn installed_checksum(world: &crate::World) -> u32 {
    sync_installed(world, None)
}

pub(super) fn sync_installed(world: &crate::World, dump: Option<&mut Vec<u8>>) -> u32 {
    sync_players(world, world.players().map(|(_, p)| p), true, dump)
}

pub(super) fn sync_state_in(w: &crate::World, players: impl Iterator<Item = u64>, dump: Option<&mut Vec<u8>>) -> u32 {
    sync_players(w, players.filter_map(|handle| w.player_by_handle(handle)), false, dump)
}

fn sync_players<'w>(
    w: &'w crate::World,
    players: impl Iterator<Item = &'w crate::world::Player>,
    installed: bool,
    mut dump: Option<&mut Vec<u8>>,
) -> u32 {
    use std::io::Write;
    let mut checksum = 0u32;
    for p in players {
        let caps = &p.saved.mResourceCaps;
        let mut sum = 0u32;
        for &v in &caps[2..7] {
            sum = sum.wrapping_mul(31).wrapping_add(v as u32);
        }
        if let Some(text) = &mut dump {
            write!(text, "AI {} res={},{},{},{},{}", p.raw_id(), caps[2], caps[3], caps[4], caps[5], caps[6]).unwrap();
        }
        // Standalone computers own their records directly. A published
        // roster still follows its link, including a staged alias.
        let cp = p.objects.mComputerPlayer.raw();
        let computer = if installed {
            p.computer()
        } else if cp != 0 {
            Some(w.player_by_handle(cp as u64).and_then(|p| p.computer()).expect("registered computer player"))
        } else {
            None
        };
        if let Some(computer) = computer {
            let cap = computer.fields.mPopulationCap;
            let town = computer.objects.placement.as_ref().map(|place| place.town_tile());
            // Micro-only standalone players need no strategy lists.
            let lists = if installed { computer.fields.mLists.as_deref() } else { Some(computer.fields.lists()) };
            let danger = lists.map_or(0, |lists| lists.zones.len());
            sum = sum.wrapping_mul(31).wrapping_add(cap as u32);
            if let Some([x, y]) = town {
                sum = sum.wrapping_mul(31).wrapping_add(x.wrapping_mul(1024).wrapping_add(y) as u32);
            }
            sum = sum.wrapping_mul(31).wrapping_add(danger as u32);
            if let Some(text) = &mut dump {
                write!(text, " popcap={cap}").unwrap();
                if let Some([x, y]) = town {
                    write!(text, " town={x},{y}").unwrap();
                }
                write!(text, " danger={danger} rc=").unwrap();
                for (k, c) in lists.into_iter().flat_map(|lists| &lists.centers).enumerate() {
                    let id = crate::units::ffi::resolve_unit_in(w, c.main).map_or(0, |u| u.rts.mUnitID);
                    write!(text, "{}{id}:{}:{}", if k > 0 { "," } else { "" }, c.active as i32, c.units.len()).unwrap();
                }
                let started = if installed {
                    computer.fields.mIsStarted
                } else {
                    w.player_id_of_addr(cp).and_then(|pid| w.computer_player(pid)).is_some_and(|c| c.fields.mIsStarted)
                };
                write!(text, " started={}", started as i64).unwrap();
            }
        }
        checksum = checksum.wrapping_add(sum.wrapping_mul(p.raw_id().wrapping_add(1)));
        if let Some(text) = &mut dump {
            text.push(b'\n');
        }
    }
    checksum
}

#[test]
fn installed_checksum_follows_owned_computer_records_without_live_links() {
    let mut w = crate::World::new();
    let id = crate::ids::PlayerId::new(2).unwrap();
    let mut p = Box::new(crate::world::Player::new_computer());
    p.rts.mPlayerID = 2;
    p.saved.mResourceCaps[6] = 5;
    let mut place =
        crate::cp::placement::EeCpPlacementObj::new(crate::ids::PlayerHandle::from_u64(w.name_player(&mut p)).unwrap());
    place.town = [2, 3];
    p.computer_mut().unwrap().fields.mPopulationCap = 12;
    w.set_player(id, p);
    assert_eq!(installed_checksum(&w), (5 * 31 + 12) * 31 * 3);
    let cp = w.player_mut(id).unwrap().computer_mut().unwrap();
    cp.fields.mIsStarted = true;
    cp.fields.mLists = Some(Box::default());
    cp.fields.lists_mut().zones.push(Default::default());
    cp.objects.placement = Some(std::sync::Arc::new(place));
    let expected = (((5 * 31 + 12) * 31 + 2051) * 31 + 1) * 3;
    assert_eq!(installed_checksum(&w), expected);
    assert_eq!(checksum(&w), 0);
    let mut dump = Vec::new();
    assert_eq!(sync_installed(&w, Some(&mut dump)), expected);
    assert_eq!(dump, b"AI 2 res=0,0,0,0,5 popcap=12 town=2,3 danger=1 rc= started=1\n");
}

#[test]
fn sync_dump_uses_rts_slot_order_and_computer_only_fields() {
    use crate::units::player_objects::ComputerPlayerHandle;
    use crate::world::player::Player;
    let mut world = crate::World::new();
    let mut ai = Box::new(Player::new_computer());
    ai.rts.mPlayerID = 3;
    ai.saved.mResourceCaps[6] = -1;
    let cp = ai.computer_mut().unwrap();
    cp.fields.mPopulationCap = 12;
    cp.fields.mLists = Some(Box::default());
    let mut center = crate::cp::lists::new_center();
    center.active = true;
    cp.fields.lists_mut().centers.push(center);
    cp.fields.mIsStarted = true;
    let a = world.name_player(&mut ai);
    ai.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(a as usize);
    world.set_player(crate::ids::PlayerId::new(3).unwrap(), ai);
    let mut human = Box::new(Player::new());
    human.rts.mPlayerID = 1;
    human.saved.mResourceCaps[6] = 5;
    let b = world.register_unplaced_player(human);
    let mut dump = Vec::new();
    let mut published = crate::world::view_tests::FakeWorld::default();
    published.rts.mNumPlayers = 3;
    published.rts.mPlayers[0] = a as usize;
    published.rts.mPlayers[2] = b as usize;
    published.rts.mPlayers[3] = published.rts.mPlayers[0];
    let view = crate::world::WorldView::fixture(&published).in_arena(&world);
    assert_eq!(computer_players(Some(view)), [super::CpHandle(crate::ids::PlayerHandle::from_u64(a).unwrap())]);
    assert!(computer_players(None).is_empty());
    let slots: Vec<_> = view.published_players().map(|p| p.handle()).collect();
    assert_eq!(slots, [a, b]);
    let expected = ((-31i32 + 12) * 31 * 4 + 5 * 2) as u32;
    assert_eq!(checksum(&world), 0);
    assert_eq!(sync_state_in(&world, slots.iter().copied(), Some(&mut dump)), expected);
    assert_eq!(sync_state_in(&world, slots.into_iter(), None), expected);
    // A stale controller link must never redirect an AI turn to another seat.
    world.player_by_handle_mut(a).unwrap().objects.mComputerPlayer = ComputerPlayerHandle::from_raw(b as usize);
    let view = crate::world::WorldView::fixture(&published).in_arena(&world);
    assert!(computer_players(Some(view)).is_empty());
    assert_eq!(dump, b"AI 3 res=0,0,0,0,-1 popcap=12 danger=0 rc=0:1:0 started=1\nAI 1 res=0,0,0,0,5\n");
}

#[test]
fn trace_preserves_counter_order_and_checksum_widths() {
    let hash = TraceHash { time: 30000, units: [607, 13, 0x9abcd], seed: 0xfedcba98, inputs: -3 };
    assert_eq!(
        hash.line(0x3a),
        "EE-AI 30000 p0 sim hash pt=607 units=13/0009abcd rng=fedcba98 inputs=-3 ai=0000003a | f=0 w=0 s=0 g=0 i=0\n"
    );
}

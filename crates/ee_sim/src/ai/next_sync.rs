//! Shared AI checksum arithmetic and diagnostic details, over the same World borrow.

pub(super) fn sync_state_in(
    w: &crate::World,
    players: impl Iterator<Item = u64>,
    mut dump: Option<&mut Vec<u8>>,
) -> u32 {
    use std::io::Write;
    let mut checksum = 0u32;
    for handle in players {
        let Some(p) = w.player_by_handle(handle) else { continue };
        let caps = &p.saved.mResourceCaps;
        let mut sum = 0u32;
        for &v in &caps[2..7] {
            sum = sum.wrapping_mul(31).wrapping_add(v as u32);
        }
        if let Some(text) = &mut dump {
            write!(text, "AI {} res={},{},{},{},{}", p.raw_id(), caps[2], caps[3], caps[4], caps[5], caps[6]).unwrap();
        }
        let cp = p.objects.mComputerPlayer.raw();
        if cp != 0 {
            let computer =
                w.player_by_handle(cp as u64).and_then(|p| p.computer()).expect("registered computer player");
            let cap = computer.fields.mPopulationCap;
            let town = computer.objects.placement.as_ref().map(|place| place.town_tile());
            let lists = computer.fields.lists();
            let danger = lists.zones.len();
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
                for (k, c) in lists.centers.iter().enumerate() {
                    let id = crate::units::ffi::resolve_unit_in(w, c.main).map_or(0, |u| u.rts.mUnitID);
                    write!(text, "{}{id}:{}:{}", if k > 0 { "," } else { "" }, c.active as i32, c.units.len()).unwrap();
                }
                let started = w
                    .player_id_of_addr(cp as usize)
                    .and_then(|pid| w.computer_player(pid))
                    .is_some_and(|c| c.fields.mIsStarted);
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
    let a = ai.as_handle();
    ai.objects.mComputerPlayer = ComputerPlayerHandle::from_raw(a as usize);
    world.set_player(crate::ids::PlayerId::new(3).unwrap(), ai);
    let mut human = Box::new(Player::new());
    human.rts.mPlayerID = 1;
    human.saved.mResourceCaps[6] = 5;
    let b = world.register_unplaced_player(human);
    let mut dump = Vec::new();
    let slots = [a, 0, b];
    let expected = ((-31i32 + 12) * 31 * 4 + 5 * 2) as u32;
    assert_eq!(sync_state_in(&world, slots.into_iter(), Some(&mut dump)), expected);
    assert_eq!(sync_state_in(&world, slots.into_iter(), None), expected);
    assert_eq!(dump, b"AI 3 res=0,0,0,0,-1 popcap=12 danger=0 rc=0:1:0 started=1\nAI 1 res=0,0,0,0,5\n");
}

use super::{CivNotice, Save};

fn file(version: &[u8; 5], extra: &str) -> Vec<u8> {
    let mut bytes = b"archive".to_vec();
    let header = format!("[[0,0,0,0,0,0,0,0],2,[1,2,3,4,5],[[2,[]]]{extra}]");
    bytes.extend(header.as_bytes());
    bytes.extend((header.len() as u32).to_le_bytes());
    bytes.extend(version);
    bytes
}

#[test]
fn old_save_readers_keep_their_original_replay_boundaries() {
    for (tag, extra, legacy) in [(b"EEWB2", "", 1), (b"EEWB3", ",0", 0)] {
        let data = file(tag, extra);
        let save = Save::read(&data).unwrap();
        assert_eq!(save.legacy_turns, legacy);
        assert_eq!(save.archive, b"archive");
        assert!(save.pending.is_empty());
        assert_eq!(save.history.len(), 1);
    }
}

#[test]
fn save_carries_ordered_civilization_notices_but_no_other_host_messages() {
    let data = file(b"EEWB4", ",0,[true,false]");
    let save = Save::read(&data).unwrap();
    assert_eq!(save.pending, [CivNotice::Warning, CivNotice::Expired]);
    assert_eq!(save.archive, b"archive");
    for extra in [",2,[]", ",0,[false,true]", ",0,[0]", ",0,[true,true,true]", ",0,[false,false]"] {
        assert!(Save::read(&file(b"EEWB4", extra)).is_err(), "{extra}");
    }
    for bytes in [&data[..2], &data[..data.len() - 1]] {
        assert!(Save::read(bytes).is_err());
    }
}

use super::*;
use crate::fs::Error;

#[test]
fn chunk_load_preserves_missing_and_failed_output_contracts() {
    let list = PersistentList::new();
    let mut chunk = EeFsChunk::new();
    let mut out = Some(99);
    let load = |value: &mut i32, major, minor, data: &mut EeFsMemFile| {
        assert_eq!((major, minor), (3, 4));
        assert_eq!(data.length(), 0);
        *value += 1;
        Err(Error::Other(7))
    };
    assert_eq!(chunk.load_persistent(&list, &mut out, load), Err(Error::AlreadyExists));
    assert_eq!(out, Some(99));
    assert_eq!(chunk.save_persistent(3, 4, |_| Ok(888)), Ok(()));
    assert_eq!((chunk.major, chunk.minor, chunk.tag), (3, 4, 888));
    assert_eq!(chunk.save_persistent(5, 6, |_| panic!("already saved")), Ok(()));
    assert_eq!(chunk.load_persistent(&list, &mut out, load), Err(Error::NotFound));
    assert_eq!(out, None);
    assert!(list.register(888, || 55));
    assert_eq!(chunk.load_persistent(&list, &mut out, load), Err(Error::Other(7)));
    assert_eq!(out, Some(56));
}

#[test]
fn failed_save_keeps_the_partial_payload_without_publishing_a_header() {
    let mut chunk = EeFsChunk::new();
    let result = chunk.save_persistent(3, 4, |data| {
        assert_eq!(data.position(), 0);
        assert_eq!(data.write(b"partial"), Ok(7));
        Err(Error::AlreadyOpen)
    });
    assert_eq!(result, Err(Error::AlreadyOpen));
    assert_eq!((chunk.major, chunk.minor, chunk.tag), (0, 0, 0));
    assert_eq!(chunk.payload().unwrap().contents(), b"partial");
    assert_eq!(chunk.save_persistent(5, 6, |_| panic!("already attempted")), Ok(()));
}

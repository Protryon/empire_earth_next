use super::*;
use crate::fs::Error;

#[test]
fn a_chunk_is_loaded_with_the_tag_and_version_it_was_saved_with() {
    let mut chunk = Chunk::new();
    assert_eq!(
        chunk.load_persistent(|_, _, _, _| -> Result<()> { panic!("nothing to load") }),
        Err(Error::AlreadyExists)
    );
    assert_eq!(chunk.save_persistent(3, 4, |_| Ok(888)), Ok(()));
    assert_eq!((chunk.major, chunk.minor, chunk.tag), (3, 4, 888));
    assert_eq!(chunk.save_persistent(5, 6, |_| panic!("already saved")), Ok(()));
    let read = chunk.load_persistent(|tag, major, minor, data| Ok((tag, major, minor, data.length())));
    assert_eq!(read, Ok((888, 3, 4, 0)));
    assert_eq!(chunk.load_persistent(|_, _, _, _| Err::<(), _>(Error::Other(7))), Err(Error::Other(7)));
}

#[test]
fn failed_save_keeps_the_partial_payload_without_publishing_a_header() {
    let mut chunk = Chunk::new();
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

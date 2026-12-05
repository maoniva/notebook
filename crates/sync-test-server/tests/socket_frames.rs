use sync_protocol::SocketEvent;

use crate::real_worker::socket::FrameReader;

fn frame(first_byte: u8, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![
        first_byte,
        u8::try_from(payload.len()).expect("a short payload"),
    ];
    bytes.extend_from_slice(payload);
    bytes
}

#[test]
fn a_pong_is_skipped_and_a_close_frame_closes() {
    let mut reader = FrameReader::default();
    let mut bytes = frame(0x81, br#"{"type":"pong"}"#);
    bytes.extend(frame(0x88, &[0x03, 0xe8]));

    let events = reader.read(&bytes);

    assert_eq!(events, [SocketEvent::Closed { code: Some(1000) }]);
}

#[test]
#[should_panic(expected = r#"a text frame the test client cannot parse: {"type":"nonsense"}"#)]
fn a_text_frame_that_is_no_server_frame_fails_the_test() {
    let mut reader = FrameReader::default();

    reader.read(&frame(0x81, br#"{"type":"nonsense"}"#));
}

#[test]
#[should_panic(expected = "a fragment, of opcode 1, which the test client does not join")]
fn a_fragment_fails_the_test() {
    let mut reader = FrameReader::default();

    reader.read(&frame(0x01, br#"{"type":"#));
}

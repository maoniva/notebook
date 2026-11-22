use host_contract::{ClipboardContent, ClipboardRepresentation};
use host_macos::Pasteboard;
use host_shared::PlatformClipboard;

const CHECK_PASTEBOARD: &str = "com.avinoam.notebook-rust.host-tests";

fn representation(format: &str, text: &str) -> ClipboardRepresentation {
    ClipboardRepresentation {
        format: format.to_owned(),
        bytes: text.as_bytes().to_vec(),
    }
}

#[test]
fn plain_text_goes_onto_the_pasteboard_as_apple_s_plain_text_beside_the_app_s_own_format() {
    let mut written = Pasteboard::named(CHECK_PASTEBOARD);
    written
        .write(&ClipboardContent {
            representations: vec![
                representation("com.avinoam.notebook-rust.fragment", "{\"blocks\":1}"),
                ClipboardRepresentation::plain_text("Bread and butter"),
            ],
        })
        .expect("the pasteboard takes both");

    let read = Pasteboard::named(CHECK_PASTEBOARD)
        .read(&[
            "public.utf8-plain-text".to_owned(),
            "text/plain;charset=utf-8".to_owned(),
            "com.avinoam.notebook-rust.fragment".to_owned(),
            "text/html".to_owned(),
        ])
        .expect("the pasteboard is read");

    assert_eq!(
        read.representations,
        [
            representation("public.utf8-plain-text", "Bread and butter"),
            ClipboardRepresentation::plain_text("Bread and butter"),
            representation("com.avinoam.notebook-rust.fragment", "{\"blocks\":1}"),
        ]
    );
}

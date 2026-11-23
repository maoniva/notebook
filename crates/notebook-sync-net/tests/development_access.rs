use notebook_sync_net::{AccessRefused, DevelopmentAccess};
use sync_protocol::{LibraryId, LibraryKey, SessionToken, SignedIn, Writer};

fn access() -> DevelopmentAccess {
    DevelopmentAccess {
        signed: SignedIn {
            library: LibraryId::new([7; 16]),
            token: SessionToken::new([9; 32]),
        },
        library_key: LibraryKey::new([5; 16]),
        writer: Writer::parse("device-1").expect("a writer"),
    }
}

#[test]
fn an_access_file_reads_back_as_written() {
    let text = access().to_text();
    assert_eq!(
        text,
        "library BwcHBwcHBwcHBwcHBwcHBw\n\
         token CQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQkJCQk\n\
         library-key BQUFBQUFBQUFBQUFBQUFBQ\n\
         writer device-1\n"
    );
    assert_eq!(DevelopmentAccess::parse(&text), Ok(access()));
}

#[test]
fn an_access_file_missing_a_line_or_with_a_short_key_is_refused() {
    let text = access().to_text();
    let without_writer = text.replace("writer device-1\n", "");
    let short_key = text.replace("BQUFBQUFBQUFBQUFBQUFBQ", "BQUF");
    assert_eq!(
        (
            DevelopmentAccess::parse(&without_writer),
            DevelopmentAccess::parse(&short_key),
        ),
        (
            Err(AccessRefused("the access has no line `writer`".to_owned())),
            Err(AccessRefused(
                "the access's `library-key` does not read".to_owned()
            )),
        )
    );
}

#[test]
fn an_access_prints_neither_its_token_nor_its_key() {
    let printed = format!("{:?}", access());
    assert!(!printed.contains("CQkJ") && !printed.contains("BQUF") && printed.contains("device-1"));
}

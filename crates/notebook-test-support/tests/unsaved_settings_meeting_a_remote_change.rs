use notebook_library::OpenLibrary;
use notebook_model::{Id, NotebookId, SettingValue, SyncedEntry, SyncedSettings, Time};
use notebook_settings::{
    FONT, Font, SettingChange, SettingsDeviceFacts, SettingsHolder, SettingsPlatform,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, FingerprintedTextLayoutEnvironment, LaunchRequest,
    NotebookToPut, PartTransaction, RemoteChange, RemoteChangeReceipt, RemoteItem, Save,
    StoreError, SyncedNotebook,
};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{ScratchFolder, make_library_file};

struct NoReceipt;

impl RemoteChangeReceipt for NoReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        _written: &[ContentId],
    ) -> Result<(), StoreError> {
        Ok(())
    }
}

fn journal() -> NotebookToPut {
    NotebookToPut {
        id: NotebookId::new(Id::from_bytes([1; 16])),
        name: "Journal".to_owned(),
        created: Time::from_unix_millis(1),
    }
}

fn opened(folder: &ScratchFolder) -> OpenLibrary {
    let path = folder.path().join("library.sqlite");
    let library_content = Save {
        notebooks: vec![journal()],
        ..Save::default()
    };
    make_library_file(library_content, &path).expect("the library file");
    let mut library = OpenLibrary::open(start_storage_thread().expect("storage"), path);
    library.read_at_launch(LaunchRequest {
        notebook: None,
        note_order: None,
        environment: FingerprintedTextLayoutEnvironment {
            text_width: 640,
            text_size: 17,
            layout_fingerprint: *b"settings",
        },
        blocks_before: 1,
        blocks_after: 1,
        now: Time::from_unix_millis(2),
    });
    library.wait_for_replies();
    library.hold_settings(SettingsDeviceFacts {
        settings_platform: SettingsPlatform::new("linux"),
        body_text_size: 17,
    });
    library
}

fn font(name: &str, changed: i64) -> SyncedSettings {
    SyncedSettings::from_entries(vec![SyncedEntry {
        setting: "font".to_owned(),
        platform: String::new(),
        value: Some(SettingValue::Text(name.to_owned())),
        changed: Time::from_unix_millis(changed),
    }])
}

fn change_of(content: Content, read_change_number: Option<ChangeNumber>) -> RemoteChange {
    let id = match &content {
        Content::Notebook(synced) => ContentId::Notebook(synced.notebook.id),
        _ => ContentId::LibrarySettings,
    };
    RemoteChange {
        items: vec![RemoteItem::alone(
            id,
            Some(content),
            read_change_number,
            false,
        )],
        receipt: Box::new(NoReceipt),
    }
}

fn font_in_effect(library: &OpenLibrary) -> Font {
    let settings = library.settings().expect("the settings are held");
    settings.in_effect(journal().id).font
}

fn assert_an_unsaved_font_is_saved_before(
    folder: &str,
    holder: SettingsHolder,
    content_with: impl Fn(SyncedSettings) -> Content,
) {
    let folder = ScratchFolder::new(folder).expect("a folder");
    let mut library = opened(&folder);
    let set_here = SettingChange::Set {
        holder,
        setting: &FONT,
        value: SettingValue::Text("system".to_owned()),
        settled: true,
    };
    library.change_setting(set_here, Time::from_unix_millis(10));
    let now = Time::from_unix_millis(11);

    let met = change_of(content_with(font("eb_garamond", 5)), None);
    let refused = library.write_remote_change(met, None, now);
    library.apply_remote(&refused, None);

    assert_eq!(refused.refused.len(), 1);
    assert_eq!(library.save_due(), None);
    assert_eq!(font_in_effect(&library), Font::System);

    let merged_with_the_saved =
        change_of(content_with(font("eb_garamond", 20)), Some(ChangeNumber(2)));
    let written = library.write_remote_change(merged_with_the_saved, None, now);
    library.apply_remote(&written, None);

    assert_eq!(written.refused, []);
    assert_eq!(library.save_due(), None);
    assert_eq!(font_in_effect(&library), Font::EbGaramond);
}

#[test]
fn an_unsaved_setting_of_the_library_is_saved_before_a_change_of_its_settings_which_is_refused() {
    assert_an_unsaved_font_is_saved_before(
        "tests/unsaved-library-setting",
        SettingsHolder::Library,
        Content::LibrarySettings,
    );
}

#[test]
fn an_unsaved_setting_of_a_notebook_is_saved_before_a_change_naming_it_which_is_refused() {
    assert_an_unsaved_font_is_saved_before(
        "tests/unsaved-notebook-setting",
        SettingsHolder::Notebook(journal().id),
        |settings| {
            Content::Notebook(SyncedNotebook {
                notebook: journal(),
                settings,
            })
        },
    );
}

use notebook_library::OpenLibrary;
use notebook_model::{Id, NotebookId, SettingValue, SyncedEntry, SyncedSettings, Time};
use notebook_settings::{
    FONT, Font, SettingChange, SettingsDeviceFacts, SettingsHolder, SettingsPlatform, TEXT_SIZE,
};
use notebook_store::{
    ChangeNumber, Content, ContentId, FingerprintedTextLayoutEnvironment, LaunchRequest,
    NotebookToPut, RemoteChange, RemoteItem, Save, SyncedNotebook,
};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{NoReceipt, ScratchFolder, make_library_file};

fn journal() -> NotebookToPut {
    NotebookToPut {
        id: NotebookId::new(Id::from_bytes([1; 16])),
        name: "Journal".to_owned(),
        created: Time::from_unix_millis(1),
    }
}

fn work() -> NotebookToPut {
    NotebookToPut {
        id: NotebookId::new(Id::from_bytes([2; 16])),
        name: "Work".to_owned(),
        created: Time::from_unix_millis(2),
    }
}

fn opened(folder: &ScratchFolder, notebooks: Vec<NotebookToPut>) -> OpenLibrary {
    let path = folder.path().join("library.sqlite");
    let library_content = Save {
        notebooks,
        ..Save::default()
    };
    make_library_file(library_content, &path).expect("the library file");
    launched(folder)
}

fn launched(folder: &ScratchFolder) -> OpenLibrary {
    let path = folder.path().join("library.sqlite");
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
    let mut library = opened(&folder, vec![journal()]);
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

#[test]
fn a_notebook_deleted_elsewhere_and_brought_back_holds_no_value_of_this_device_until_set_again() {
    let folder = ScratchFolder::new("tests/settings-of-a-notebook-brought-back").expect("a folder");
    let mut library = opened(&folder, vec![journal(), work()]);
    let holder = SettingsHolder::Notebook(work().id);
    let set_text_size = SettingChange::Set {
        holder,
        setting: &TEXT_SIZE,
        value: SettingValue::Number(24),
        settled: true,
    };
    let text_size_in_effect = |library: &OpenLibrary| {
        let settings = library.settings().expect("the settings are held");
        settings.in_effect(work().id).text_size
    };
    let now = Time::from_unix_millis(11);
    library.change_setting(set_text_size.clone(), now);
    library.save(None, now);
    library.wait_for_replies();
    assert_eq!(text_size_in_effect(&library), 24);
    let change_of_work = |value| RemoteChange {
        items: vec![RemoteItem::alone(
            ContentId::Notebook(work().id),
            value,
            Some(ChangeNumber(2)),
            false,
        )],
        receipt: Box::new(NoReceipt),
    };

    let deleted = library.write_remote_change(change_of_work(None), None, now);
    library.apply_remote(&deleted, None);
    let mut coming_back = change_of_work(Some(Content::Notebook(SyncedNotebook {
        notebook: work(),
        settings: SyncedSettings::default(),
    })));
    coming_back.items[0].read_change_number = None;
    let brought_back = library.write_remote_change(coming_back, None, now);
    library.apply_remote(&brought_back, None);

    assert_eq!(deleted.refused, []);
    assert_eq!(brought_back.refused, []);
    assert_eq!(text_size_in_effect(&library), 17);

    library.change_setting(set_text_size, now);
    library.save(None, now);
    library.wait_for_replies();
    drop(library);
    let reopened = launched(&folder);
    assert_eq!(text_size_in_effect(&reopened), 24);
}

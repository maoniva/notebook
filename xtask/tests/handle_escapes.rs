use crate::fixture::{ALLOW_HINT, CheckOutcome, small_workspace};

const LAYERS_WITH_SCREEN_CRATES: &str = r#"
adapters = ["drawing-skia"]
test-only = ["notebook-test-support"]
tools = ["xtask"]
kit = ["geometry", "drawing", "drawing-skia"]
screen-crates = ["notebook-view", "notebook-app"]

[layers]
0 = ["geometry", "notebook-model"]
1 = ["drawing", "notebook-view"]
2 = ["notebook-app"]
3 = ["notebook-desktop", "xtask"]

[[heavy]]
kind = "graphics"
libraries = ["winit", "skia-*"]
crates = ["drawing-skia"]
"#;

const NOT_CHECKED: &str = "  not checked: a handle whose type is inferred or behind a type alias or a renamed \
                           import, a handle inside a type of the crate's own held in a holder, a holder in a return \
                           type, and code inside a macro's body other than thread_local! (docs/not-yet.md)\n";

const AT: &str =
    "handle-escapes | crates/notebook-app/src/lib.rs | rule 27: crates/notebook-app/src/lib.rs:";

const RULE_WORDS: &str = "; screen code keeps a handle only in its own scope's closures, its props and its \
                          children, and screen code is functions\n";

fn check_screen_file(fixture_name: &str, text: &str) -> CheckOutcome {
    small_workspace(fixture_name)
        .layers(LAYERS_WITH_SCREEN_CRATES)
        .file("crates/notebook-app/src/lib.rs", text)
        .check(&["handle-escapes"])
}

#[test]
fn handles_in_props_closures_callbacks_and_the_handles_a_helper_returns_pass() {
    let outcome = small_workspace("handle_escapes_kept")
        .layers(LAYERS_WITH_SCREEN_CRATES)
        .file(
            "crates/notebook-app/src/lib.rs",
            "pub struct RowProps {\n    \
             pub marked: Reactive<bool>,\n    \
             pub shown: Option<Derived<String>>,\n    \
             pub title: Mapped<Reactive<Note>, Note, String>,\n    \
             pub on_pick: Rc<dyn Fn(Reactive<u32>)>,\n    \
             pub on_rows: Vec<Box<dyn Fn(Vec<Reactive<u32>>)>>,\n}\n\
             pub fn shown_rows(search: Reactive<String>) -> (Reactive<Vec<u32>>, Derived<usize>) {\n    \
             let rows = Reactive::new(\"rows\", Vec::new());\n    \
             let count = derived(\"count\", move || rows.with(Vec::len) + search.with(String::len));\n    \
             (rows, count)\n}\n\
             pub fn rows() -> Vec<Reactive<u32>> {\n    vec![Reactive::new(\"row\", 1)]\n}\n\
             pub fn title(note: Reactive<Note>) -> Mapped<Reactive<Note>, Note, String> {\n    \
             note.map(Note::title)\n}\n",
        )
        .file(
            "crates/notebook-app/tests/main.rs",
            "thread_local! {\n    static KEPT: RefCell<Vec<Reactive<u32>>> = RefCell::new(Vec::new());\n}\n",
        )
        .file(
            "crates/drawing/src/lib.rs",
            "pub struct Kept {\n    pub drawn: RefCell<Vec<Reactive<u32>>>,\n}\n\
             pub fn made() -> Reactive<u32> {\n    Reactive::new_for_kit(\"made\", 1)\n}\n",
        )
        .check(&["handle-escapes"]);

    assert_eq!(
        outcome.output,
        ["handle-escapes: ok\n", NOT_CHECKED].concat()
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_handle_inside_a_cell_a_shared_pointer_a_lock_a_collection_or_another_handle_fails() {
    let outcome = check_screen_file(
        "handle_escapes_holders",
        "pub struct Kept {\n    \
         pub shared: Rc<RefCell<Reactive<u32>>>,\n    \
         pub cell: RefCell<Reactive<u32>>,\n    \
         pub once: OnceCell<Derived<u32>>,\n    \
         pub swapped: Cell<Option<Reactive<u32>>>,\n    \
         pub across: Arc<Derived<u32>>,\n    \
         pub locked: Mutex<Worker<u32>>,\n    \
         pub rows: Vec<Reactive<u32>>,\n    \
         pub by_key: HashMap<u32, Mapped<Reactive<u32>, u32, bool>>,\n    \
         pub inner: Reactive<Derived<u32>>,\n    \
         pub fixed: [Reactive<u32>; 3],\n}\n\
         pub fn kept() -> usize {\n    \
         RefCell::<Vec<Reactive<u32>>>::new(Vec::new()).borrow().len()\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 keeps a handle inside `Rc`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "3 keeps a handle inside `RefCell`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "4 keeps a handle inside `OnceCell`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "5 keeps a handle inside `Cell`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "6 keeps a handle inside `Arc`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "7 keeps a handle inside `Mutex`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "8 keeps a handle inside `Vec`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "9 keeps a handle inside `HashMap`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "10 keeps a handle inside `Reactive`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "11 keeps a handle inside an array, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "14 keeps a handle inside `RefCell`, which can outlive the handle's scope",
            RULE_WORDS,
            "handle-escapes: 11 failures\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_store_kept_in_a_cell_or_held_in_a_store_model_or_its_action_fails() {
    let outcome = check_screen_file(
        "handle_escapes_store",
        "pub struct Kept {\n    pub form: RefCell<Option<Store<FormModel, FormValues, FormAction, Action>>>,\n}\n\
         pub struct FormModel {\n    pub draft: Reactive<String>,\n}\n\
         pub enum FormAction {\n    Opened(Store<FormModel, FormValues, FormAction, Action>),\n}\n\
         pub struct FormProps {\n    pub form: Store<FormModel, FormValues, FormAction, Action>,\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 keeps a handle inside `RefCell`, which can outlive the handle's scope",
            RULE_WORDS,
            AT,
            "5 `FormModel` holds a handle; a model or an action holds plain data",
            RULE_WORDS,
            AT,
            "8 `FormAction` holds a handle; a model or an action holds plain data",
            RULE_WORDS,
            "handle-escapes: 3 failures\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_handle_in_a_field_of_a_model_or_an_action_fails() {
    let outcome = check_screen_file(
        "handle_escapes_model_and_action",
        "pub struct NoteListModel {\n    pub search: Reactive<String>,\n}\n\
         pub enum Action {\n    Searched(Derived<String>),\n    Marked(u32),\n}\n\
         pub enum RowAction {\n    Shown(Reactive<bool>),\n}\n\
         pub struct NoteListView {\n    pub search: Reactive<String>,\n}\n\
         pub struct ActionSheetProps {\n    pub shown: Reactive<bool>,\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 `NoteListModel` holds a handle; a model or an action holds plain data",
            RULE_WORDS,
            AT,
            "5 `Action` holds a handle; a model or an action holds plain data",
            RULE_WORDS,
            AT,
            "9 `RowAction` holds a handle; a model or an action holds plain data",
            RULE_WORDS,
            "handle-escapes: 3 failures\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_handle_in_a_static_or_a_thread_local_fails_once() {
    let outcome = check_screen_file(
        "handle_escapes_statics",
        "static SHOWN: Option<Reactive<u32>> = None;\n\
         thread_local! {\n    static MARKED: Option<Derived<bool>> = const { None };\n}\n\
         static COUNT: u32 = 0;\n\
         static KEPT: RefCell<Reactive<u32>> = todo!();\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "1 the static `SHOWN` holds a handle",
            RULE_WORDS,
            AT,
            "2 a thread_local! holds a handle",
            RULE_WORDS,
            AT,
            "6 the static `KEPT` holds a handle",
            RULE_WORDS,
            "handle-escapes: 3 failures\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_type_that_implements_the_kits_leaf_trait_fails() {
    let outcome = check_screen_file(
        "handle_escapes_leaf",
        "pub struct NoteRow;\n\
         impl Leaf<Action> for NoteRow {\n    fn measure(&self) -> u32 {\n        0\n    }\n}\n\
         impl Default for NoteRow {\n    fn default() -> Self {\n        Self\n    }\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 `NoteRow` implements the kit's leaf trait, `Leaf`",
            RULE_WORDS,
            "handle-escapes: 1 failure\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_call_of_the_kits_later_set_up_in_a_scope_fails() {
    let outcome = check_screen_file(
        "handle_escapes_kit_set_up",
        "pub fn set_up(scope: ScopeId) -> u32 {\n    \
         reactive_values::set_up_in_scope_for_kit(scope, || 1)\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 calls `set_up_in_scope_for_kit`, which only the kit calls",
            RULE_WORDS,
            "handle-escapes: 1 failure\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_call_of_the_kits_key_function_that_reads_other_values_fails() {
    let outcome = check_screen_file(
        "handle_escapes_kit_on_key",
        "pub fn set_up(view: View<u8>) -> View<u8> {\n    \
         view.on_key_for_kit(|_| None)\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 calls `on_key_for_kit`, which only the kit calls",
            RULE_WORDS,
            "handle-escapes: 1 failure\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_call_of_the_kits_own_constructors_or_its_untracked_read_fails() {
    let outcome = check_screen_file(
        "handle_escapes_kit_constructors",
        "pub fn set_up() -> u32 {\n    \
         let drawn = Reactive::new_for_kit(\"drawn\", 0);\n    \
         let laid_out = reactive_values::derived_for_kit(\"laid out\", move || 1);\n    \
         drawn.get_untracked_for_kit()\n}\n",
    );

    assert_eq!(
        outcome.output,
        [
            AT,
            "2 calls `new_for_kit`, which only the kit calls",
            RULE_WORDS,
            AT,
            "3 calls `derived_for_kit`, which only the kit calls",
            RULE_WORDS,
            AT,
            "4 calls `get_untracked_for_kit`, which only the kit calls",
            RULE_WORDS,
            "handle-escapes: 3 failures\n",
            NOT_CHECKED,
            ALLOW_HINT,
        ]
        .concat()
    );
    assert!(!outcome.succeeded);
}

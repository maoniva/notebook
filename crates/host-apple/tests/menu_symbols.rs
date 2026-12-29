use host_apple::menu_symbol_name;
use host_contract::MenuPicture;

#[test]
fn each_picture_is_a_symbol_of_the_system_s() {
    assert_eq!(
        [
            MenuPicture::Plus,
            MenuPicture::Pencil,
            MenuPicture::TrashCan
        ]
        .map(menu_symbol_name),
        ["plus", "pencil", "trash"]
    );
}

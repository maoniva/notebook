use host_contract::MenuPicture;

/// The name of the system's symbol that draws `picture`.
#[must_use]
pub const fn symbol_name(picture: MenuPicture) -> &'static str {
    match picture {
        MenuPicture::Plus => "plus",
        MenuPicture::Pencil => "pencil",
        MenuPicture::TrashCan => "trash",
    }
}

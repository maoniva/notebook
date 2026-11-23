/// The text typed in a generated run that every library must hold in a live note at the end: each piece typed, but
/// for one a device removed while it could see it, by editing it or by deleting its note.
///
/// A piece removed by a device that never saw it, such as one typed in a note another device deleted before it
/// synced, stays owed, so the run checks that an edit that met a delete is present.
#[derive(Debug, Default)]
pub struct OwedText {
    tokens: Vec<String>,
}

impl OwedText {
    /// Owes `token`, which a device typed and shows.
    pub fn typed(&mut self, token: String) {
        self.tokens.push(token);
    }

    /// Forgives each owed token that a device saw in `before` and no longer sees in `after`, its own doing.
    pub fn removed_where_seen(&mut self, before: &str, after: &str) {
        self.tokens
            .retain(|token| !before.contains(token.as_str()) || after.contains(token.as_str()));
    }

    /// Every token owed, in the order typed.
    pub fn tokens(&self) -> Vec<String> {
        self.tokens.clone()
    }
}

use crate::identifiers::LibraryId;

/// An HTTP method the server answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// `DELETE`.
    Delete,
}

impl Method {
    /// The method's name in a request.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Delete => "DELETE",
        }
    }
}

/// What a request to a library asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryAction {
    /// Claim a new library.
    Claim,
    /// Delete the library, whose id is refused for ever after.
    Delete,
    /// Learn the library, generation and device before a round.
    Prepare,
    /// Ask for a challenge to sign in with.
    Challenge,
    /// Sign in with a signed challenge.
    Session,
    /// Pull a page of changes.
    Pull,
    /// Fetch records by name.
    FetchRecords,
    /// Push saves and deletions.
    Push,
    /// Read the admission counter.
    RecoveryCounter,
    /// Admit a device by proof.
    Recover,
    /// Open the socket.
    Socket,
}

const LIBRARY_ACTIONS: [LibraryAction; 11] = [
    LibraryAction::Claim,
    LibraryAction::Delete,
    LibraryAction::Prepare,
    LibraryAction::Challenge,
    LibraryAction::Session,
    LibraryAction::Pull,
    LibraryAction::FetchRecords,
    LibraryAction::Push,
    LibraryAction::RecoveryCounter,
    LibraryAction::Recover,
    LibraryAction::Socket,
];

impl LibraryAction {
    /// The action's method, and its path after `/lib/:id/`, empty for the library itself.
    #[must_use]
    pub const fn method_and_path(self) -> (Method, &'static str) {
        match self {
            Self::Claim => (Method::Post, "claim"),
            Self::Delete => (Method::Delete, ""),
            Self::Prepare => (Method::Get, "prepare"),
            Self::Challenge => (Method::Post, "auth/challenge"),
            Self::Session => (Method::Post, "auth/session"),
            Self::Pull => (Method::Post, "pull"),
            Self::FetchRecords => (Method::Post, "records"),
            Self::Push => (Method::Post, "push"),
            Self::RecoveryCounter => (Method::Get, "recovery"),
            Self::Recover => (Method::Post, "recover"),
            Self::Socket => (Method::Get, "socket"),
        }
    }
}

/// A request the server answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Whether the server is up.
    Health,
    /// A request to one library.
    Library {
        /// The library.
        library: LibraryId,
        /// What it asks.
        action: LibraryAction,
    },
}

/// A route's method and path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// The method.
    pub method: Method,
    /// The path, from the server's root.
    pub path: String,
}

impl Route {
    /// The route's method and path.
    #[must_use]
    pub fn endpoint(&self) -> Endpoint {
        match self {
            Self::Health => Endpoint {
                method: Method::Get,
                path: "/health".to_owned(),
            },
            Self::Library { library, action } => {
                let (method, rest) = action.method_and_path();
                let library = library.to_text();
                let path = if rest.is_empty() {
                    format!("/lib/{library}")
                } else {
                    format!("/lib/{library}/{rest}")
                };
                Endpoint { method, path }
            }
        }
    }

    /// The route a request with `method` to `path` asks for, or `None` when the server answers none.
    #[must_use]
    pub fn parse(method: &str, path: &str) -> Option<Self> {
        if method == "GET" && path == "/health" {
            return Some(Self::Health);
        }
        let after_lib = path.strip_prefix("/lib/")?;
        let (library, rest) = match after_lib.split_once('/') {
            Some((_, "")) => return None,
            Some(split) => split,
            None => (after_lib, ""),
        };
        let library = LibraryId::parse(library)?;
        LIBRARY_ACTIONS
            .into_iter()
            .find(|action| {
                let (known_method, known_rest) = action.method_and_path();
                known_method.as_str() == method && known_rest == rest
            })
            .map(|action| Self::Library { library, action })
    }
}

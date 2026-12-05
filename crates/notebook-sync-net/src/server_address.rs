use std::fmt;

/// The environment variable a developer build reads the sync server's address from at launch.
///
/// It comes before the one built in, such as `http://127.0.0.1:8787` for the Worker that
/// `livetree task sync-worker-dev` starts.
pub const SERVER_ADDRESS_VARIABLE: &str = "NOTEBOOK_SYNC_SERVER";

/// The environment variable a build reads the address to build in from.
///
/// `tools/built-in-sync-server.sh` sets it from `config/sync-server` only for a build asked for it with
/// `--with-sync-server` (`docs/installing.md`).
pub const BUILT_IN_ADDRESS_VARIABLE: &str = "NOTEBOOK_BUILT_IN_SYNC_SERVER";

const BUILT_IN_ADDRESS: Option<&str> = option_env!("NOTEBOOK_BUILT_IN_SYNC_SERVER");

/// Where a program's sync server address came from.
///
/// A program syncs through the app's own key stores only with the address built in. An address from the
/// environment is a developer's, such as a local Worker's, and its program syncs through the test key stores, so that
/// a developer's run never reads or writes the person's real library key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressSource {
    /// [`SERVER_ADDRESS_VARIABLE`], read at launch by a developer build.
    TheEnvironment,
    /// The address built in from [`BUILT_IN_ADDRESS_VARIABLE`].
    BuiltIn,
}

/// Where the sync server answers: `http://` or `https://`, a host and a port, with no path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncServerAddress {
    secure: bool,
    host: String,
    port: u16,
}

/// Why a text is not a sync server's address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotAnAddress(pub String);

impl fmt::Display for NotAnAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a sync server's address", self.0)
    }
}

impl std::error::Error for NotAnAddress {}

impl SyncServerAddress {
    /// The address `text` gives, such as `https://notebook-sync.example.workers.dev` or `http://127.0.0.1:8787`,
    /// with or without a closing `/`, and with white space around it as a file holds it.
    ///
    /// # Errors
    ///
    /// Refuses a text with another scheme, a path, a query, a user, no host or a port that is not a number.
    pub fn parse(text: &str) -> Result<Self, NotAnAddress> {
        let refused = || NotAnAddress(text.to_owned());
        let trimmed = text.trim();
        let (secure, rest) = if let Some(rest) = trimmed.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = trimmed.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err(refused());
        };
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        if authority.is_empty() || authority.contains(['/', '?', '#', '@', ' ']) {
            return Err(refused());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().map_err(|_not_a_port| refused())?),
            None => (authority, if secure { 443 } else { 80 }),
        };
        if host.is_empty() {
            return Err(refused());
        }
        Ok(Self {
            secure,
            host: host.to_owned(),
            port,
        })
    }

    /// The address a program syncs with, and where it came from, as [`Self::for_build`] chooses it with the
    /// address built in from [`BUILT_IN_ADDRESS_VARIABLE`] and whether this is a debug build.
    ///
    /// # Errors
    ///
    /// Refuses an address that does not parse, rather than syncing with another.
    pub fn for_program(
        developer_address: Option<&str>,
    ) -> Result<Option<(Self, AddressSource)>, NotAnAddress> {
        Self::for_build(developer_address, BUILT_IN_ADDRESS, cfg!(debug_assertions))
    }

    /// The address a program syncs with, and where it came from: in a debug build, the one `developer_address`
    /// gives, which is [`SERVER_ADDRESS_VARIABLE`] read at launch; otherwise, or when it is missing or blank,
    /// `built_in_address`; or `None` when neither gives one, and the program syncs nothing.
    ///
    /// # Errors
    ///
    /// Refuses an address that does not parse, rather than syncing with another.
    pub fn for_build(
        developer_address: Option<&str>,
        built_in_address: Option<&str>,
        debug_build: bool,
    ) -> Result<Option<(Self, AddressSource)>, NotAnAddress> {
        non_blank(developer_address)
            .filter(|_| debug_build)
            .map(|address| (address, AddressSource::TheEnvironment))
            .or_else(|| {
                non_blank(built_in_address).map(|address| (address, AddressSource::BuiltIn))
            })
            .map(|(address, source)| Self::parse(address).map(|parsed| (parsed, source)))
            .transpose()
    }

    /// Whether requests go over TLS.
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.secure
    }

    /// The server's host name or address.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The server's port.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The address of a request to `path`, which starts with `/`.
    #[must_use]
    pub fn request_url(&self, path: &str) -> String {
        let scheme = if self.secure { "https" } else { "http" };
        format!("{scheme}://{}{path}", self.authority())
    }

    /// The address of the socket at `path`, which starts with `/`.
    #[must_use]
    pub fn socket_url(&self, path: &str) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        format!("{scheme}://{}{path}", self.authority())
    }

    fn authority(&self) -> String {
        let usual_port = if self.secure { 443 } else { 80 };
        if self.port == usual_port {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

fn non_blank(address: Option<&str>) -> Option<&str> {
    address.filter(|text| !text.trim().is_empty())
}

impl fmt::Display for SyncServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.request_url(""))
    }
}

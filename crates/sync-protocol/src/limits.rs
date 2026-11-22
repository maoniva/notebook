/// The most records one push saves and deletes together.
pub const PUSH_RECORDS: usize = 400;

/// The most bytes of sealed payloads the server takes in one push.
pub const SERVER_PUSH_PAYLOAD_BYTES: usize = 2_097_152;

/// The most bytes of sealed payloads the client sends in one push, below the server's limit.
pub const CLIENT_PUSH_PAYLOAD_BYTES: usize = 2_000_000;

/// The most records and deletions a page of a pull holds, each.
pub const PULL_PAGE_RECORDS: usize = 400;

/// The most bytes of payloads a page of a pull holds.
pub const PULL_PAGE_BYTES: usize = 2_000_000;

/// The most records one fetch by name asks for.
pub const FETCH_NAMES: usize = 64;

/// The most bytes of one sealed payload.
pub const PAYLOAD_BYTES: usize = 1_048_576;

/// The most bytes of a push's body, as the server reads it.
pub const PUSH_BODY_BYTES: usize = 4_194_304;

/// The most bytes of any other request's body, as the server reads it.
pub const REQUEST_BODY_BYTES: usize = 16_384;

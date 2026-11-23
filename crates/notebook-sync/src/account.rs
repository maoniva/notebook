use sync_protocol::{
    AdmissionCounterReply, AdmissionRequest, ChallengeReply, ChallengeRequest, ClaimRequest,
    LibraryId, LibraryReply, PrepareReply, ServerAnswer, SessionReply, SessionRequest, SignedIn,
    SyncServer,
};

/// A request of joining: starting a library, admitting the device, signing in, and deleting a library left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountRequest {
    /// `POST /lib/:id/claim`.
    Claim(LibraryId, ClaimRequest),
    /// `GET /lib/:id/recovery`.
    ReadAdmissionCounter(LibraryId),
    /// `POST /lib/:id/recover`.
    Admit(LibraryId, AdmissionRequest),
    /// `POST /lib/:id/auth/challenge`.
    Challenge(LibraryId, ChallengeRequest),
    /// `POST /lib/:id/auth/session`.
    Session(LibraryId, SessionRequest),
    /// `GET /lib/:id/prepare`.
    Prepare(SignedIn),
    /// `DELETE /lib/:id`.
    DeleteLibrary(SignedIn),
}

/// The reply to an [`AccountRequest`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountReply {
    /// To a claim.
    Library(LibraryReply),
    /// To reading the admission counter, or to an admission.
    AdmissionCounter(AdmissionCounterReply),
    /// To asking for a challenge.
    Challenge(ChallengeReply),
    /// To signing in.
    Session(SessionReply),
    /// To `prepare`.
    Prepared(PrepareReply),
    /// To deleting a library.
    Deleted,
}

impl AccountRequest {
    /// Asks `server`, as the sync thread and the multi-device harness both do.
    ///
    /// # Errors
    ///
    /// The failure the request met.
    pub fn ask(&self, server: &mut dyn SyncServer) -> ServerAnswer<AccountReply> {
        match self {
            Self::Claim(library, request) => {
                server.claim(*library, request).map(AccountReply::Library)
            }
            Self::ReadAdmissionCounter(library) => server
                .admission_counter(*library)
                .map(AccountReply::AdmissionCounter),
            Self::Admit(library, request) => server
                .admit(*library, request)
                .map(AccountReply::AdmissionCounter),
            Self::Challenge(library, request) => server
                .challenge(*library, request)
                .map(AccountReply::Challenge),
            Self::Session(library, request) => {
                server.session(*library, request).map(AccountReply::Session)
            }
            Self::Prepare(signed) => server.prepare(*signed).map(AccountReply::Prepared),
            Self::DeleteLibrary(signed) => server
                .delete_library(*signed)
                .map(|_ok| AccountReply::Deleted),
        }
    }
}

use std::collections::HashMap;

use sync_protocol::{
    AdmissionCounter, AdmissionCounterReply, AdmissionRequest, AdmissionVerifier,
    CHALLENGE_LIFETIME, ChallengeNonce, ChallengeReply, ChallengeRequest, DeviceId,
    DeviceRegistration, ErrorReply, LibraryId, RefusalMessage, RetryAfter, SESSION_LIFETIME,
    SessionReply, SessionRequest, SessionToken, SignPub, Timestamp, auth_message,
};

use crate::memory::entropy::Entropy;
use crate::memory::settings::ServerSettings;

const OUTSTANDING_CHALLENGES: usize = 8;

#[derive(Debug)]
struct Challenge {
    nonce: ChallengeNonce,
    device: DeviceId,
    expires_at: Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct Session {
    pub device: DeviceId,
    pub expires_at: Timestamp,
}

#[derive(Clone, Copy, Debug)]
struct ThrottleWindow {
    start: u64,
    count: u64,
}

#[derive(Debug)]
pub struct Access {
    library: LibraryId,
    devices: HashMap<DeviceId, SignPub>,
    challenges: Vec<Challenge>,
    sessions: HashMap<SessionToken, Session>,
    admission_counter: AdmissionCounter,
    verifier: AdmissionVerifier,
    throttle: HashMap<DeviceId, ThrottleWindow>,
}

pub fn registration_refusal(device: &DeviceRegistration) -> Option<ErrorReply> {
    let problem = device.problem()?;
    RefusalMessage::parse(problem.message()).map(|message| ErrorReply::BadRequest { message })
}

impl Access {
    pub fn founded(
        library: LibraryId,
        device: &DeviceRegistration,
        verifier: AdmissionVerifier,
    ) -> Self {
        Self {
            library,
            devices: HashMap::from([(device.device_id, device.sign_pub)]),
            challenges: Vec::new(),
            sessions: HashMap::new(),
            admission_counter: AdmissionCounter::SMALLEST,
            verifier,
            throttle: HashMap::new(),
        }
    }

    pub fn knows(&self, device: DeviceId) -> bool {
        self.devices.contains_key(&device)
    }

    pub fn challenge(
        &mut self,
        request: &ChallengeRequest,
        now: Timestamp,
        entropy: &mut Entropy,
    ) -> ChallengeReply {
        let nonce = ChallengeNonce::new(entropy.bytes());
        let expires_at = CHALLENGE_LIFETIME.expiry(now);
        self.challenges
            .retain(|challenge| !challenge.expires_at.has_passed(now));
        let of_device = self
            .challenges
            .iter()
            .filter(|challenge| challenge.device == request.device_id)
            .count();
        let mut to_drop = of_device.saturating_sub(OUTSTANDING_CHALLENGES - 1);
        self.challenges.retain(|challenge| {
            let dropped = to_drop > 0 && challenge.device == request.device_id;
            to_drop -= usize::from(dropped);
            !dropped
        });
        self.challenges.push(Challenge {
            nonce,
            device: request.device_id,
            expires_at,
        });
        ChallengeReply { nonce, expires_at }
    }

    pub fn session(
        &mut self,
        request: &SessionRequest,
        now: Timestamp,
        entropy: &mut Entropy,
    ) -> Result<SessionReply, ErrorReply> {
        let found = self
            .challenges
            .iter()
            .position(|challenge| challenge.nonce == request.nonce);
        let challenge = found.map(|index| self.challenges.remove(index));
        if !challenge.is_some_and(|challenge| {
            challenge.device == request.device_id && !challenge.expires_at.has_passed(now)
        }) {
            return Err(ErrorReply::Unauthorized);
        }
        let sign_pub = self
            .devices
            .get(&request.device_id)
            .ok_or(ErrorReply::NotLinked)?;
        let message = auth_message(self.library, &request.nonce);
        if !sign_pub
            .public_key()
            .is_some_and(|key| key.verifies(&message, &request.signature))
        {
            return Err(ErrorReply::Unauthorized);
        }
        let token = SessionToken::new(entropy.bytes());
        let expires_at = SESSION_LIFETIME.expiry(now);
        self.sessions
            .retain(|_, session| !session.expires_at.has_passed(now));
        self.sessions.insert(
            token,
            Session {
                device: request.device_id,
                expires_at,
            },
        );
        Ok(SessionReply { token, expires_at })
    }

    pub fn session_for(&self, token: SessionToken, now: Timestamp) -> Option<Session> {
        self.sessions
            .get(&token)
            .filter(|session| !session.expires_at.has_passed(now) && self.knows(session.device))
            .copied()
    }

    pub const fn admission_counter(&self) -> AdmissionCounterReply {
        AdmissionCounterReply {
            counter: self.admission_counter,
        }
    }

    pub fn admit(
        &mut self,
        request: &AdmissionRequest,
    ) -> Result<AdmissionCounterReply, ErrorReply> {
        if !self.verifier.admits(&request.proof) {
            return Err(ErrorReply::NotFound);
        }
        let counter = self.admission_counter.next().ok_or(ErrorReply::Internal)?;
        self.devices
            .insert(request.device.device_id, request.device.sign_pub);
        self.admission_counter = counter;
        self.verifier = request.next_verifier;
        Ok(AdmissionCounterReply { counter })
    }

    pub fn throttled(
        &mut self,
        device: DeviceId,
        now: Timestamp,
        settings: &ServerSettings,
    ) -> Option<ErrorReply> {
        let now = now.get();
        let window = self.throttle.get_mut(&device);
        match window {
            Some(window) if now.saturating_sub(window.start) < settings.rate_limit_window_ms => {
                if window.count < settings.rate_limit_requests {
                    window.count += 1;
                    return None;
                }
                let wait_ms = (window.start + settings.rate_limit_window_ms).saturating_sub(now);
                let retry_after =
                    RetryAfter::new(wait_ms.div_ceil(1000).max(1)).unwrap_or(RetryAfter::LARGEST);
                Some(ErrorReply::Retry { retry_after })
            }
            _ => {
                self.throttle.insert(
                    device,
                    ThrottleWindow {
                        start: now,
                        count: 1,
                    },
                );
                None
            }
        }
    }
}

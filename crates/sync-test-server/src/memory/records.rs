use std::collections::BTreeMap;

use sync_protocol::{
    Cursor, ErrorReply, FetchReply, FetchRequest, FetchResult, Generation, PULL_PAGE_BYTES,
    PULL_PAGE_RECORDS, PullReply, PushReply, PushRequest, PushResult, RecordDeletion, RecordKind,
    RecordName, RecordPayload, RecordSave, SealedParent, Sequence, ServerRecord, Timestamp,
    Version, Writer,
};

use crate::memory::settings::ServerSettings;

#[derive(Clone, Debug)]
struct StoredRecord {
    kind: RecordKind,
    parent: Option<SealedParent>,
    writer: Writer,
    version: u64,
    payload: RecordPayload,
    deleted: bool,
    changed_at: u64,
}

#[derive(Debug)]
enum Write {
    Save(RecordSave),
    Delete(RecordName),
}

#[derive(Debug)]
pub struct Records {
    generation: Generation,
    next_seq: u64,
    tombstone_floor: u64,
    used_bytes: u64,
    by_name: BTreeMap<RecordName, StoredRecord>,
    by_seq: BTreeMap<u64, RecordName>,
}

fn version(seq: u64) -> Version {
    Version::new(seq).unwrap_or(Version::LARGEST)
}

fn sequence(seq: u64) -> Sequence {
    Sequence::new(seq).unwrap_or(Sequence::LARGEST)
}


fn server_record(name: &RecordName, stored: &StoredRecord) -> ServerRecord {
    ServerRecord {
        name: name.clone(),
        kind: stored.kind.clone(),
        parent: stored.parent.clone(),
        writer: stored.writer.clone(),
        version: version(stored.version),
        payload: stored.payload.clone(),
    }
}

fn payload_bytes(stored: Option<&StoredRecord>) -> u64 {
    stored.map_or(0, |stored| stored.payload.bytes().len() as u64)
}

struct PushPlan {
    results: Vec<PushResult>,
    writes: Vec<(u64, Write)>,
    added_bytes: i128,
}

impl Records {
    pub const fn new() -> Self {
        Self {
            generation: Generation::SMALLEST,
            next_seq: 1,
            tombstone_floor: 0,
            used_bytes: 0,
            by_name: BTreeMap::new(),
            by_seq: BTreeMap::new(),
        }
    }

    pub const fn set_used_bytes(&mut self, bytes: u64) {
        self.used_bytes = bytes;
    }

    pub const fn generation(&self) -> Generation {
        self.generation
    }

    pub fn start_next_generation(&mut self) {
        self.generation = Generation::new(self.generation.get() + 1).unwrap_or(Generation::LARGEST);
    }

    const fn generation_mismatch(&self) -> ErrorReply {
        ErrorReply::GenerationMismatch {
            generation: self.generation,
        }
    }

    fn cursor(&self, seq: u64) -> Cursor {
        Cursor {
            generation: self.generation,
            seq: sequence(seq),
            floor: sequence(self.tombstone_floor),
        }
    }

    fn planned_save(&self, save: &RecordSave, plan: &mut PushPlan) -> PushResult {
        let current = self.by_name.get(&save.name);
        let expected = save.expected_version.map(Version::get);
        match current {
            None if expected.is_some() => {
                return PushResult::NotFound {
                    name: save.name.clone(),
                };
            }
            Some(current) if expected != Some(current.version) => {
                return if current.deleted {
                    PushResult::Tombstone {
                        name: save.name.clone(),
                        version: version(current.version),
                    }
                } else {
                    PushResult::Conflict {
                        name: save.name.clone(),
                        server: server_record(&save.name, current),
                    }
                };
            }
            _ => {}
        }
        let seq = self.next_seq + plan.writes.len() as u64;
        plan.added_bytes +=
            i128::from(save.payload.bytes().len() as u64) - i128::from(payload_bytes(current));
        plan.writes.push((seq, Write::Save(save.clone())));
        PushResult::Saved {
            name: save.name.clone(),
            version: version(seq),
        }
    }

    fn planned_deletion(&self, deletion: &RecordDeletion, plan: &mut PushPlan) -> PushResult {
        let name = deletion.name.clone();
        let Some(current) = self.by_name.get(&name).filter(|current| !current.deleted) else {
            return PushResult::Deleted { name };
        };
        if deletion
            .expected_version
            .is_some_and(|expected| expected.get() != current.version)
        {
            let server = server_record(&name, current);
            return PushResult::Conflict { name, server };
        }
        let seq = self.next_seq + plan.writes.len() as u64;
        plan.added_bytes -= i128::from(payload_bytes(Some(current)));
        plan.writes.push((seq, Write::Delete(name.clone())));
        PushResult::Deleted { name }
    }

    fn keep(&mut self, seq: u64, write: Write, now: u64) {
        let (name, stored) = match write {
            Write::Save(save) => (
                save.name,
                StoredRecord {
                    kind: save.kind,
                    parent: save.parent,
                    writer: save.writer,
                    version: seq,
                    payload: save.payload,
                    deleted: false,
                    changed_at: now,
                },
            ),
            Write::Delete(name) => {
                let Some(current) = self.by_name.get(&name).cloned() else {
                    return;
                };
                let tombstone = StoredRecord {
                    parent: None,
                    version: seq,
                    payload: RecordPayload::new(Vec::new())
                        .unwrap_or_else(|| current.payload.clone()),
                    deleted: true,
                    changed_at: now,
                    ..current
                };
                (name, tombstone)
            }
        };
        if let Some(previous) = self.by_name.insert(name.clone(), stored) {
            self.by_seq.remove(&previous.version);
        }
        self.by_seq.insert(seq, name);
    }

    fn prune_tombstones(&mut self, before: u64) {
        let pruned: Vec<(RecordName, u64)> = self
            .by_name
            .iter()
            .filter(|(_, stored)| stored.deleted && stored.changed_at < before)
            .map(|(name, stored)| (name.clone(), stored.version))
            .collect();
        for (name, seq) in pruned {
            self.by_name.remove(&name);
            self.by_seq.remove(&seq);
            self.tombstone_floor = self.tombstone_floor.max(seq);
        }
    }

    /// The push's results and, when it wrote, the cursor after its writes; or the refusal of the whole push, which
    /// keeps nothing.
    pub fn push(
        &mut self,
        request: &PushRequest,
        now: Timestamp,
        settings: &ServerSettings,
    ) -> Result<(PushReply, Option<Cursor>), ErrorReply> {
        if request.generation() != self.generation {
            return Err(self.generation_mismatch());
        }
        let mut plan = PushPlan {
            results: Vec::new(),
            writes: Vec::new(),
            added_bytes: 0,
        };
        for save in request.saves() {
            let result = self.planned_save(save, &mut plan);
            plan.results.push(result);
        }
        for deletion in request.deletions() {
            let result = self.planned_deletion(deletion, &mut plan);
            plan.results.push(result);
        }
        if plan.added_bytes > 0
            && i128::from(self.used_bytes) + plan.added_bytes > i128::from(settings.quota_bytes)
        {
            return Err(ErrorReply::QuotaExceeded);
        }
        let written = !plan.writes.is_empty();
        for (seq, write) in plan.writes {
            self.keep(seq, write, now.get());
            self.next_seq = seq + 1;
        }
        self.prune_tombstones(now.get().saturating_sub(settings.tombstone_retention_ms));
        let used = i128::from(self.used_bytes) + plan.added_bytes;
        self.used_bytes = u64::try_from(used.max(0)).unwrap_or(u64::MAX);
        let cursor = written.then(|| self.cursor(self.next_seq - 1));
        Ok((
            PushReply {
                results: plan.results,
            },
            cursor,
        ))
    }

    fn page_end(&self, after: u64) -> (Option<u64>, bool) {
        let mut last = None;
        let mut total = 0;
        for (count, (seq, name)) in self.by_seq.range(after + 1..).enumerate() {
            let bytes = self
                .by_name
                .get(name)
                .map_or(0, |stored| stored.payload.bytes().len());
            if count == PULL_PAGE_RECORDS || (count > 0 && total + bytes > PULL_PAGE_BYTES) {
                return (last, true);
            }
            last = Some(*seq);
            total += bytes;
        }
        (last, false)
    }

    /// The page of changes after the cursor, or why there is none.
    pub fn pull(&self, cursor: Cursor) -> Result<PullReply, ErrorReply> {
        if cursor.generation != self.generation {
            return Err(self.generation_mismatch());
        }
        let seq = cursor.seq.get();
        let behind_floor = seq < self.tombstone_floor && cursor.floor.get() != self.tombstone_floor;
        if seq > 0 && (behind_floor || seq >= self.next_seq) {
            return Err(ErrorReply::CursorExpired);
        }
        let (last, more_coming) = self.page_end(seq);
        let mut records = Vec::new();
        let mut deletions = Vec::new();
        let page = last.map_or_else(Vec::new, |last| {
            self.by_seq
                .range(seq + 1..=last)
                .map(|(_, name)| name)
                .collect()
        });
        for name in page {
            match self.by_name.get(name) {
                Some(stored) if stored.deleted => deletions.push(name.clone()),
                Some(stored) => records.push(server_record(name, stored)),
                None => {}
            }
        }
        Ok(PullReply {
            records,
            deletions,
            cursor: self.cursor(last.unwrap_or(seq)),
            more_coming,
        })
    }

    /// What is held under each name asked for, until the page's bytes are reached.
    pub fn fetch(&self, request: &FetchRequest) -> Result<FetchReply, ErrorReply> {
        if request.generation() != self.generation {
            return Err(self.generation_mismatch());
        }
        let mut results = Vec::new();
        let mut total = 0;
        for name in request.names() {
            let (result, bytes) = match self.by_name.get(name) {
                None => (FetchResult::NotFound { name: name.clone() }, 0),
                Some(stored) if stored.deleted => (FetchResult::Deleted { name: name.clone() }, 0),
                Some(stored) => (
                    FetchResult::Current {
                        record: server_record(name, stored),
                    },
                    stored.payload.bytes().len(),
                ),
            };
            if !results.is_empty() && total + bytes > PULL_PAGE_BYTES {
                break;
            }
            results.push(result);
            total += bytes;
        }
        Ok(FetchReply { results })
    }
}

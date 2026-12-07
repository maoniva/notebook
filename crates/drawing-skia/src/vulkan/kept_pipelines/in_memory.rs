use std::collections::{HashMap, VecDeque};

/// The programs kept in memory for the session: how many, how many bytes they take, and how many times Ganesh built
/// a program again from one in place of compiling it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgramsInMemory {
    /// How many programs are kept.
    pub kept: usize,
    /// The bytes of their keys and compiled shaders.
    pub bytes: usize,
    /// How many times Ganesh read one in place of compiling it.
    pub read: usize,
}

/// The most programs kept in memory, and the most bytes they take, past either of which the oldest kept is dropped
/// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramsInMemoryBound {
    /// The most programs.
    pub programs: usize,
    /// The most bytes of their keys and compiled shaders.
    pub bytes: usize,
}

impl ProgramsInMemoryBound {
    /// The bound a warm-up keeps its programs within: about ten times the most programs and bytes one of the scripts
    /// on Linux kept, 35 programs of 156,688 bytes.
    pub const FOR_WARM_UP: Self = Self {
        programs: 512,
        bytes: 4 * 1024 * 1024,
    };
}

/// The programs Ganesh built again from memory since this was last asked, with how many are kept and their bytes,
/// written as the frame log's line says it: `count=<built> kept=<programs> bytes=<bytes>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramsBuiltFromMemory {
    /// How many were built from memory.
    pub count: usize,
    /// How many programs are kept.
    pub kept: usize,
    /// The bytes they take.
    pub bytes: usize,
}

impl ProgramsBuiltFromMemory {
    /// What the frame log names the line with.
    pub const FRAME_LOG_NAME: &str = "programs built from memory";
}

impl std::fmt::Display for ProgramsBuiltFromMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "count={} kept={} bytes={}",
            self.count, self.kept, self.bytes
        )
    }
}

#[derive(Debug)]
pub(super) struct KeptInMemory {
    bound: ProgramsInMemoryBound,
    programs: HashMap<Vec<u8>, Vec<u8>>,
    oldest_first: VecDeque<Vec<u8>>,
    bytes: usize,
    read: usize,
    read_not_taken: usize,
    changed_since_taken: bool,
}

impl KeptInMemory {
    pub(super) fn within(bound: ProgramsInMemoryBound) -> Self {
        Self {
            bound,
            programs: HashMap::new(),
            oldest_first: VecDeque::new(),
            bytes: 0,
            read: 0,
            read_not_taken: 0,
            changed_since_taken: false,
        }
    }

    pub(super) fn read(&mut self, key: &[u8]) -> Option<Vec<u8>> {
        let program = self.programs.get(key)?.clone();
        self.read += 1;
        self.read_not_taken += 1;
        self.changed_since_taken = true;
        Some(program)
    }

    pub(super) fn keep(&mut self, key: &[u8], program: &[u8]) {
        self.changed_since_taken = true;
        if let Some(replaced) = self.programs.insert(key.to_vec(), program.to_vec()) {
            self.bytes -= key.len() + replaced.len();
        } else {
            self.oldest_first.push_back(key.to_vec());
        }
        self.bytes += key.len() + program.len();
        while self.programs.len() > self.bound.programs || self.bytes > self.bound.bytes {
            let Some(oldest) = self.oldest_first.pop_front() else {
                break;
            };
            if let Some(dropped) = self.programs.remove(&oldest) {
                self.bytes -= oldest.len() + dropped.len();
            }
        }
    }

    pub(super) fn programs_in_memory(&self) -> ProgramsInMemory {
        ProgramsInMemory {
            kept: self.programs.len(),
            bytes: self.bytes,
            read: self.read,
        }
    }

    pub(super) fn take_built(&mut self) -> Option<ProgramsBuiltFromMemory> {
        if !std::mem::take(&mut self.changed_since_taken) {
            return None;
        }
        Some(ProgramsBuiltFromMemory {
            count: std::mem::take(&mut self.read_not_taken),
            kept: self.programs.len(),
            bytes: self.bytes,
        })
    }
}

use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use skia_bindings::{GrContextOptions, GrContextOptions_PersistentCache, SkData, SkString};
use skia_safe::gpu::ContextOptions;

#[repr(C)]
struct VirtualMethods {
    complete_destructor: unsafe extern "C" fn(*mut KeptPipelines),
    deleting_destructor: unsafe extern "C" fn(*mut KeptPipelines),
    load: unsafe extern "C" fn(
        *mut *mut SkData,
        *mut KeptPipelines,
        *const SkData,
    ) -> *mut *mut SkData,
    store_without_description:
        unsafe extern "C" fn(*mut KeptPipelines, *const SkData, *const SkData),
    store: unsafe extern "C" fn(*mut KeptPipelines, *const SkData, *const SkData, *const SkString),
}

static VIRTUAL_METHODS: VirtualMethods = VirtualMethods {
    complete_destructor: destroyed,
    deleting_destructor: destroyed,
    load,
    store_without_description,
    store,
};

/// The pipelines Ganesh compiles, kept in a folder between launches: each in a file named after its key, which holds
/// the key and then the pipeline. Ganesh reads one when it would otherwise compile it, and writes each it compiles,
/// and Vulkan's own pipeline cache when asked to.
///
/// It is handed to Ganesh as its `GrContextOptions::PersistentCache`, a C++ class with virtual methods that skia-safe
/// 0.157 leaves unwrapped (rust-skia/rust-skia#1400). The object is laid out as the Itanium C++ ABI lays out such a
/// class on x86-64: a pointer to a table of the class's virtual methods in the order the header declares them, the
/// two destructors first, with `load`'s `sk_sp<SkData>` returned through a pointer passed before `this`. Other
/// targets pass that pointer elsewhere, so pipelines are kept on x86-64 only (`docs/not-yet.md`).
/// A program Ganesh compiled and stored: its description, and a hash of the key it is stored under, which Ganesh
/// gives every program built from the same shaders, whatever the clip, batch or render pass it is built for.
#[derive(Debug)]
pub struct StoredProgram {
    /// Ganesh's description of the program.
    pub description: String,
    /// A hash of the key it is stored under.
    pub key: u64,
}

/// The programs kept in memory for the session ([`KeptPipelines::keeping_in_memory`]): how many, how many bytes
/// they take, and how many times Ganesh built a program again from one in place of compiling it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgramsInMemory {
    /// How many programs are kept.
    pub kept: usize,
    /// The bytes of their keys and compiled shaders.
    pub bytes: usize,
    /// How many times Ganesh read one in place of compiling it.
    pub read: usize,
}

#[repr(C)]
pub struct KeptPipelines {
    virtual_methods: *const VirtualMethods,
    folder: Option<PathBuf>,
    read: AtomicUsize,
    written: AtomicUsize,
    compiled: Mutex<Vec<StoredProgram>>,
    not_written: Mutex<Vec<String>>,
    in_memory: Option<Mutex<HashMap<Vec<u8>, Vec<u8>>>>,
    read_from_memory: AtomicUsize,
}

impl std::fmt::Debug for KeptPipelines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptPipelines")
            .field("folder", &self.folder)
            .field("read", &self.read)
            .finish_non_exhaustive()
    }
}

impl KeptPipelines {
    /// Pipelines kept in `folder`, which is made when the first is written, on x86-64, where the object is laid out
    /// as Ganesh reads it, and none elsewhere.
    #[must_use]
    pub fn in_folder(folder: PathBuf) -> Option<Box<Self>> {
        Self::kept_in(Some(folder))
    }

    /// Pipelines kept nowhere, which only take the descriptions of the programs Ganesh compiles, on x86-64 alone as
    /// [`Self::in_folder`].
    #[must_use]
    pub fn naming_only() -> Option<Box<Self>> {
        Self::kept_in(None)
    }

    fn kept_in(folder: Option<PathBuf>) -> Option<Box<Self>> {
        cfg!(target_arch = "x86_64").then(|| {
            Box::new(Self {
                virtual_methods: &raw const VIRTUAL_METHODS,
                folder,
                read: AtomicUsize::new(0),
                written: AtomicUsize::new(0),
                compiled: Mutex::new(Vec::new()),
                not_written: Mutex::new(Vec::new()),
                in_memory: None,
                read_from_memory: AtomicUsize::new(0),
            })
        })
    }

    /// The same pipelines, which also keep each program Ganesh compiles in memory for the session, so that a
    /// program Ganesh builds again for another clip, batch or render pass is built from its compiled shaders in
    /// place of compiling them again. Ganesh still makes the pipeline.
    #[must_use]
    pub fn keeping_in_memory(mut self: Box<Self>) -> Box<Self> {
        self.in_memory = Some(Mutex::new(HashMap::new()));
        self
    }

    /// The programs kept in memory, none when they are not kept there.
    pub fn programs_in_memory(&self) -> ProgramsInMemory {
        let read = self.read_from_memory.load(Ordering::Relaxed);
        let Some(in_memory) = self
            .in_memory
            .as_ref()
            .and_then(|in_memory| in_memory.lock().ok())
        else {
            return ProgramsInMemory {
                read,
                ..ProgramsInMemory::default()
            };
        };
        ProgramsInMemory {
            kept: in_memory.len(),
            bytes: in_memory
                .iter()
                .map(|(key, program)| key.len() + program.len())
                .sum(),
            read,
        }
    }

    fn program_in_memory(&self, key: &[u8]) -> Option<Vec<u8>> {
        let program = self.in_memory.as_ref()?.lock().ok()?.get(key).cloned()?;
        self.read_from_memory.fetch_add(1, Ordering::Relaxed);
        Some(program)
    }

    fn keep_in_memory(&self, key: &[u8], pipeline: &[u8]) {
        if let Some(mut in_memory) = self
            .in_memory
            .as_ref()
            .and_then(|in_memory| in_memory.lock().ok())
        {
            in_memory.insert(key.to_vec(), pipeline.to_vec());
        }
    }

    /// How many kept pipelines Ganesh has read from the folder.
    pub fn read(&self) -> usize {
        self.read.load(Ordering::Relaxed)
    }

    /// Why each pipeline Ganesh compiled since the last call could not be written to the folder, whose half-written
    /// file was removed.
    pub fn take_not_written(&self) -> Vec<String> {
        self.not_written
            .lock()
            .map(|mut not_written| std::mem::take(&mut *not_written))
            .unwrap_or_default()
    }

    /// How many pipelines Ganesh has written to the folder.
    pub fn written(&self) -> usize {
        self.written.load(Ordering::Relaxed)
    }

    /// The programs Ganesh compiled and stored since this was last asked, oldest first.
    pub fn take_compiled(&self) -> Vec<StoredProgram> {
        self.compiled
            .lock()
            .map(|mut compiled| std::mem::take(&mut *compiled))
            .unwrap_or_default()
    }

    /// Hands these kept pipelines to the context made with `options`.
    ///
    /// # Safety
    ///
    /// Ganesh calls them for as long as the context lives, so they must outlive it.
    pub unsafe fn hand_to(self: &mut Box<Self>, options: &mut ContextOptions) {
        let cache: *mut Self = &raw mut **self;
        // SAFETY: skia-safe declares `ContextOptions` as `GrContextOptions` itself, of the same layout, checked by
        // its own assertions; only the field skia-safe keeps private is written.
        let native = unsafe { &mut *std::ptr::from_mut(options).cast::<GrContextOptions>() };
        native.fPersistentCache = cache.cast::<GrContextOptions_PersistentCache>();
    }

    fn file_of(folder: &std::path::Path, key: &[u8]) -> PathBuf {
        folder.join(format!("{:016x}", fnv1a(key)))
    }

    fn pipeline_of(&self, key: &[u8]) -> Option<Vec<u8>> {
        let file = std::fs::read(Self::file_of(self.folder.as_deref()?, key)).ok()?;
        let key_length =
            usize::try_from(u64::from_le_bytes(file.get(..8)?.try_into().ok()?)).ok()?;
        let key_end = key_length.checked_add(8)?;
        let kept_key = file.get(8..key_end)?;
        (kept_key == key).then(|| file[key_end..].to_vec())
    }

    fn keep(&self, key: &[u8], pipeline: &[u8]) {
        self.keep_in_memory(key, pipeline);
        let Some(folder) = self.folder.as_deref() else {
            return;
        };
        let mut file = Vec::with_capacity(8 + key.len() + pipeline.len());
        file.extend_from_slice(&(key.len() as u64).to_le_bytes());
        file.extend_from_slice(key);
        file.extend_from_slice(pipeline);
        let path = Self::file_of(folder, key);
        let written = path.with_extension(format!("writing-{}", std::process::id()));
        let kept = std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&written, &file))
            .and_then(|()| std::fs::rename(&written, &path));
        match kept {
            Ok(()) => {
                self.written.fetch_add(1, Ordering::Relaxed);
            }
            Err(error) => {
                let _ = std::fs::remove_file(&written);
                if let Ok(mut not_written) = self.not_written.lock() {
                    not_written.push(format!("{} is not written: {error}", path.display()));
                }
            }
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

const unsafe fn bytes_of<'a>(data: *const SkData) -> &'a [u8] {
    // SAFETY: every caller passes a live `SkData` that Ganesh lends for the call; an empty one may hold a null
    // pointer, checked before its bytes are read.
    let span = unsafe { &(*data).fSpan };
    if span.fPtr.is_null() {
        return &[];
    }
    // SAFETY: an `SkData` holds `fSize` bytes at `fPtr` while it lives.
    unsafe { std::slice::from_raw_parts(span.fPtr.cast::<u8>(), span.fSize) }
}

const unsafe extern "C" fn destroyed(_cache: *mut KeptPipelines) {}

unsafe extern "C" fn load(
    loaded: *mut *mut SkData,
    cache: *mut KeptPipelines,
    key: *const SkData,
) -> *mut *mut SkData {
    // SAFETY: Ganesh calls with the cache handed to it, which outlives its context, and a live key.
    let (cache, key) = unsafe { (&*cache, bytes_of(key)) };
    let data = cache
        .program_in_memory(key)
        .or_else(|| {
            let pipeline = cache.pipeline_of(key)?;
            cache.read.fetch_add(1, Ordering::Relaxed);
            Some(pipeline)
        })
        .map_or(std::ptr::null_mut(), |pipeline| {
            // SAFETY: Skia copies the bytes into data it owns, with one reference, which the returned `sk_sp` takes.
            unsafe {
                skia_bindings::C_SkData_MakeWithCopy(
                    pipeline.as_ptr().cast::<c_void>(),
                    pipeline.len(),
                )
            }
        });
    // SAFETY: `loaded` is the caller's room for the returned `sk_sp<SkData>`, one pointer wide.
    unsafe { loaded.write(data) };
    loaded
}

unsafe extern "C" fn store_without_description(
    cache: *mut KeptPipelines,
    key: *const SkData,
    pipeline: *const SkData,
) {
    // SAFETY: Ganesh calls with the cache handed to it and a live key and pipeline.
    unsafe { (*cache).keep(bytes_of(key), bytes_of(pipeline)) };
}

unsafe extern "C" fn store(
    cache: *mut KeptPipelines,
    key: *const SkData,
    pipeline: *const SkData,
    description: *const SkString,
) {
    // SAFETY: as in `store_without_description`, and Ganesh lends a live description for the call.
    let (cache, description) = unsafe { (&*cache, text_of(description)) };
    if let Ok(mut compiled) = cache.compiled.lock() {
        let mut key_hasher = DefaultHasher::new();
        // SAFETY: as in `store_without_description`.
        unsafe { bytes_of(key) }.hash(&mut key_hasher);
        compiled.push(StoredProgram {
            description,
            key: key_hasher.finish(),
        });
    }
    // SAFETY: as in `store_without_description`.
    unsafe { store_without_description(std::ptr::from_ref(cache).cast_mut(), key, pipeline) };
}

unsafe fn text_of(string: *const SkString) -> String {
    let mut size = 0;
    // SAFETY: the caller passes a live `SkString`, whose characters stay put while it lives.
    let characters = unsafe { skia_bindings::C_SkString_c_str_size(string, &raw mut size) };
    if characters.is_null() {
        return String::new();
    }
    // SAFETY: an `SkString` holds `size` bytes at the pointer it gives.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(characters.cast::<u8>(), size) })
        .into_owned()
}

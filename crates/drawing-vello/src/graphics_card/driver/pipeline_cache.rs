use std::io::Write;
use std::path::{Path, PathBuf};

use super::super::KeptPipelines;

/// The file one adapter's compiled pipelines are kept in between launches.
pub struct PipelineCacheFile {
    path: PathBuf,
}

/// A pipeline cache handed to the device, with what it was made from.
pub struct OpenedPipelineCache {
    pub cache: wgpu::PipelineCache,
    file: PipelineCacheFile,
    found: Option<Vec<u8>>,
}

impl PipelineCacheFile {
    /// The file for `adapter` in `folder`, or `None` when the graphics library cannot keep its pipelines.
    pub fn for_adapter(folder: &Path, adapter: &wgpu::Adapter) -> Option<Self> {
        if !adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let name = wgpu::util::pipeline_cache_key(&adapter.get_info())?;
        Some(Self {
            path: folder.join(name),
        })
    }

    /// Hands the pipelines kept in the file, if any, to `device`, which made with `PIPELINE_CACHE`.
    pub fn open(self, device: &wgpu::Device) -> OpenedPipelineCache {
        let found = std::fs::read(&self.path).ok();
        // SAFETY: the data was written by `OpenedPipelineCache::keep` from `PipelineCache::get_data`, into a file
        // named by `pipeline_cache_key` for this adapter, which is what `create_pipeline_cache` asks of it. wgpu
        // checks the header it wrote, with the adapter's vendor, device and driver, before handing the rest to the
        // driver, and with `fallback` an unusable file gives an empty cache instead of an error.
        let cache = unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("kept pipelines"),
                data: found.as_deref(),
                fallback: true,
            })
        };
        OpenedPipelineCache {
            cache,
            file: self,
            found,
        }
    }
}

impl OpenedPipelineCache {
    /// Writes the cache's pipelines to the file for the next launch, when they differ from what was found there,
    /// and says whether any were found.
    pub fn keep(self) -> KeptPipelines {
        let Some(data) = self.cache.get_data() else {
            return KeptPipelines::NotWritten("the driver gave no data".to_owned());
        };
        if self.found.as_ref() != Some(&data)
            && let Err(error) = write_whole(&self.file.path, &data)
        {
            return KeptPipelines::NotWritten(format!("{}: {error}", self.file.path.display()));
        }
        if self.found.is_some() {
            KeptPipelines::Found
        } else {
            KeptPipelines::Written
        }
    }
}

fn write_whole(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let written = path.with_extension(format!("{}.part", std::process::id()));
    let mut file = std::fs::File::create(&written)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(&written, path)
}

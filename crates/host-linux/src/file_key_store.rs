use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use host_contract::{Secret, SecretBytes, SecretStore, ServiceFailure};
use host_shared::{PlatformKeyStore, SecretWrite};

const FOLDER_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

/// The key store of the Linux host: a file for each secret, which only the user can read, in the app's data folder.
///
/// A store is the folder named by the last part of its service after a `.`, followed by `s`, such as
/// `library-keys` for `com.avinoam.notebook-rust.library-key`, and each secret is the file named by its account. The
/// folder is the user's alone (0700) and each file too (0600). A secret is written to a new name and linked into
/// place, which fails when the account is there already, so a secret is never overwritten, even by another program
/// writing at once. Nothing leaves this device: a shared store is kept like any other.
#[derive(Debug)]
pub struct FileKeyStore {
    data_folder: PathBuf,
}

impl FileKeyStore {
    /// The key store whose stores are folders in `data_folder`, which it makes as they are first written.
    #[must_use]
    pub const fn in_data_folder(data_folder: PathBuf) -> Self {
        Self { data_folder }
    }

    fn store_folder(&self, store: &SecretStore) -> Result<PathBuf, ServiceFailure> {
        let name = store
            .service
            .rsplit('.')
            .next()
            .filter(|name| is_plain_file_name(name))
            .ok_or(ServiceFailure::Refused)?;
        Ok(self.data_folder.join(format!("{name}s")))
    }

    fn secret_file(&self, store: &SecretStore, account: &str) -> Result<PathBuf, ServiceFailure> {
        if !is_plain_file_name(account) {
            return Err(ServiceFailure::Refused);
        }
        Ok(self.store_folder(store)?.join(account))
    }
}

impl PlatformKeyStore for FileKeyStore {
    fn read_all(&mut self, store: &SecretStore) -> Result<Vec<Secret>, ServiceFailure> {
        let folder = self.store_folder(store)?;
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(ServiceFailure::Refused),
        };
        let mut secrets = Vec::new();
        for entry in entries {
            let entry = entry.map_err(refused)?;
            let Some(account) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !is_plain_file_name(&account) || !entry.file_type().map_err(refused)?.is_file() {
                continue;
            }
            let bytes = fs::read(entry.path()).map_err(refused)?;
            secrets.push(Secret {
                account,
                bytes: SecretBytes(bytes),
            });
        }
        secrets.sort_by(|first, second| first.account.cmp(&second.account));
        Ok(secrets)
    }

    fn write_new(
        &mut self,
        store: &SecretStore,
        account: &str,
        bytes: &SecretBytes,
    ) -> Result<SecretWrite, ServiceFailure> {
        let file = self.secret_file(store, account)?;
        let folder = self.store_folder(store)?;
        make_user_only_folder(&folder).map_err(refused)?;
        let new_file = folder.join(format!(".{account}.{}.new", std::process::id()));
        let linked =
            write_new_file(&new_file, &bytes.0).and_then(|()| fs::hard_link(&new_file, &file));
        let removed = fs::remove_file(&new_file);
        let write = match linked {
            Ok(()) => SecretWrite::Written,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                SecretWrite::AlreadyThere(SecretBytes(fs::read(&file).map_err(refused)?))
            }
            Err(_) => return Err(ServiceFailure::Refused),
        };
        removed.map_err(refused)?;
        sync_folder(&folder).map_err(refused)?;
        Ok(write)
    }

    fn delete(&mut self, store: &SecretStore, account: &str) -> Result<(), ServiceFailure> {
        let file = self.secret_file(store, account)?;
        match fs::remove_file(&file) {
            Ok(()) => sync_folder(&self.store_folder(store)?).map_err(refused),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(_) => Err(ServiceFailure::Refused),
        }
    }
}

fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\0'])
}

fn refused(_: io::Error) -> ServiceFailure {
    ServiceFailure::Refused
}

fn make_user_only_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(FOLDER_MODE)
        .create(folder)?;
    fs::set_permissions(folder, Permissions::from_mode(FOLDER_MODE))
}

fn write_new_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

use super::super::{
    selected::multi::import::safe_component,
    storage::{
        directory_identity, evaluation_id, pin_directory, pin_existing_path, reject_managed_root,
        DatabaseIdentity, RootStorage, TrialDatabase, TrialStorage,
    },
};
use crate::generation2::Generation2Store;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use uuid::Uuid;
const MARKER: &str = ".mederium-local-evaluation-cli.json";
const CATALOG: &str = "catalog";
const CONTROL: &str = "control";
const RESULTS: &str = "results";
type Identity = (u32, u32, u32);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Binding {
    format_version: u8,
    workspace_id: String,
    offline_fixture: bool,
    workspace: Identity,
    catalog: Identity,
    catalog_db: DatabaseIdentity,
    control: Identity,
    results: Identity,
}

pub(super) struct Workspace {
    pub root: PathBuf,
    binding: Binding,
    _pins: Vec<File>,
}

pub(super) fn absolute(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path)
}

fn unsafe_workspace() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "unsafe CLI workspace")
}

const PROTECTED: &[&str] = &[
    "dev.mederium.desktop",
    "dev.mederium.development",
    "dev.mederium.simulation",
    "dev.mederium.memory-inspector",
    "dev.mederium.experiment",
    "local-evaluation",
    "generation-2",
];

fn allowed_path(path: &Path, init: bool) -> io::Result<()> {
    for component in path.components() {
        if let Component::Normal(name) = component {
            let name = name.to_str().ok_or_else(unsafe_workspace)?;
            if !safe_component(name)
                || PROTECTED
                    .iter()
                    .any(|value| value.eq_ignore_ascii_case(name))
            {
                return Err(unsafe_workspace());
            }
        }
    }
    for ancestor in path.ancestors() {
        reject_managed_root(ancestor)?;
        if !init && ancestor == path {
            continue;
        }
        for marker in [
            MARKER,
            "comparison-started.json",
            "selected-started.json",
            "started.json",
            "comparison-open.json",
            "mederium.db",
        ] {
            match fs::symlink_metadata(ancestor.join(marker)) {
                Ok(_) => return Err(unsafe_workspace()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}

fn physical_path(path: &Path) -> io::Result<PathBuf> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let canonical = path.canonicalize()?;
    let units: Vec<_> = canonical.as_os_str().encode_wide().collect();
    let prefix: Vec<_> = r"\\?\".encode_utf16().collect();
    let disk_path = units
        .strip_prefix(&prefix[..])
        .ok_or_else(unsafe_workspace)?;
    Ok(std::ffi::OsString::from_wide(disk_path).into())
}

async fn initialize(path: &Path) -> io::Result<Binding> {
    let leaf = path.file_name().ok_or_else(unsafe_workspace)?;
    let parent = path.parent().ok_or_else(unsafe_workspace)?;
    let _pins = pin_existing_path(parent)?;
    let physical = physical_path(parent)?.join(leaf);
    allowed_path(&physical, true)?;
    // A fresh, nonexisting destination is required, even for an empty directory.
    fs::create_dir(path)?;
    let workspace = pin_directory(path)?;
    for dir in [CATALOG, CONTROL, RESULTS] {
        fs::create_dir(path.join(dir))?;
    }
    let catalog_path = path.join(CATALOG);
    let generation = catalog_path.join("generation-2");
    let _catalog = pin_directory(&catalog_path)?;
    fs::create_dir(&generation)?;
    let database = TrialDatabase::pin_fresh(&generation)?;
    let store = database
        .open_catalog()
        .await
        .map_err(|_| io::Error::other("catalog unavailable"))?;
    store.close().await;
    let binding = Binding {
        format_version: 1,
        workspace_id: Uuid::new_v4().to_string(),
        offline_fixture: cfg!(feature = "local-evaluation-fixture"),
        workspace: directory_identity(&workspace)?,
        catalog: directory_identity(&pin_directory(&generation)?)?,
        catalog_db: database.identity()?,
        control: directory_identity(&pin_directory(&path.join(CONTROL))?)?,
        results: directory_identity(&pin_directory(&path.join(RESULTS))?)?,
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path.join(MARKER))?;
    serde_json::to_writer(&mut file, &binding)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(binding)
}

impl Workspace {
    pub(super) async fn init(path: &Path) -> Result<String, &'static str> {
        initialize(path)
            .await
            .map(|binding| binding.workspace_id)
            .map_err(|_| "EvaluationWorkspaceInitFailed")
    }

    pub(super) fn open(path: PathBuf) -> Result<Self, &'static str> {
        Self::open_checked(path).map_err(|_| "EvaluationWorkspaceUnavailable")
    }

    fn open_checked(path: PathBuf) -> io::Result<Self> {
        let mut pins = pin_existing_path(&path)?;
        let physical = physical_path(&path)?;
        allowed_path(&physical, false)?;
        let binding: Binding = TrialStorage::read_published(&path.join(MARKER), 2048, |file| {
            serde_json::from_reader(file).map_err(io::Error::from)
        })?;
        if binding.format_version != 1
            || binding.offline_fixture != cfg!(feature = "local-evaluation-fixture")
            || !evaluation_id(&binding.workspace_id)
            || directory_identity(pins.last().ok_or_else(unsafe_workspace)?)? != binding.workspace
        {
            return Err(unsafe_workspace());
        }
        pins.push(pin_directory(&path.join(CATALOG))?);
        for (name, expected) in [(CONTROL, binding.control), (RESULTS, binding.results)] {
            let directory = pin_directory(&path.join(name))?;
            if directory_identity(&directory)? != expected {
                return Err(unsafe_workspace());
            }
            pins.push(directory);
        }
        Ok(Self {
            root: path,
            binding,
            _pins: pins,
        })
    }

    pub(super) fn lock(&self) -> Result<Arc<RootStorage>, &'static str> {
        RootStorage::lock_existing(&self.root).map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                "EvaluationWorkspaceBusy"
            } else {
                "EvaluationWorkspaceUnavailable"
            }
        })
    }

    pub(super) fn id(&self) -> &str {
        &self.binding.workspace_id
    }

    pub(super) fn control(&self) -> PathBuf {
        self.root.join(CONTROL)
    }

    pub(super) fn results(&self) -> PathBuf {
        self.root.join(RESULTS)
    }

    pub(super) async fn open_catalog(
        &self,
    ) -> Result<(Generation2Store, TrialDatabase), &'static str> {
        let base = self.root.join(CATALOG);
        let generation = pin_directory(&base.join("generation-2"))
            .map_err(|_| "EvaluationCatalogUnavailable")?;
        if directory_identity(&generation).ok() != Some(self.binding.catalog) {
            return Err("EvaluationCatalogUnavailable");
        }
        let database = TrialDatabase::pin_existing(&base, self.binding.catalog_db)
            .map_err(|_| "EvaluationCatalogUnavailable")?;
        let store = database
            .open_catalog()
            .await
            .map_err(|_| "EvaluationCatalogUnavailable")?;
        Ok((store, database))
    }
}

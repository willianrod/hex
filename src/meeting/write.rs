//! Process-local write ownership and manifest-lock coordination for
//! recording, finalization, and finished-meeting writers.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use color_eyre::eyre::{Result, eyre};

use super::notes::InProgress;
use super::{MeetingManifest, read_manifest};

pub(super) mod markdown;

/// Serializes manifest read-modify-write transactions that take this lock:
/// recorder/final-pass adoption, [`MeetingWrite::update`], and
/// [`update_manifest`]. Finished-meeting writers that edit through their
/// process-local [`InProgress`] claim still take this lock for their writes.
static MANIFEST_LOCK: Mutex<()> = Mutex::new(());

pub(super) fn lock_manifest() -> MutexGuard<'static, ()> {
    MANIFEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn write_manifest_unlocked(directory: &Path, manifest: &MeetingManifest) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(manifest)?;
    data.push(b'\n');
    Ok(crate::durable::write_private(
        &directory.join("manifest.json"),
        &data,
    )?)
}

/// Runs one locked manifest read-modify-write. The caller is responsible for
/// any writer claim that distinguishes busy finished-meeting authors.
pub(super) fn update_manifest<T>(
    directory: &Path,
    edit: impl FnOnce(&mut MeetingManifest) -> Result<T>,
) -> Result<(MeetingManifest, T)> {
    let _guard = lock_manifest();
    let mut manifest = read_manifest(directory)?;
    let result = edit(&mut manifest)?;
    write_manifest_unlocked(directory, &manifest)?;
    Ok((manifest, result))
}

pub(super) struct MeetingWrite<'a> {
    directory: &'a Path,
    _claim: InProgress,
}

impl<'a> MeetingWrite<'a> {
    /// Claim before reading: otherwise a just-finished writer can be lost.
    /// This is the same process-local slot used by notes and transcript edits,
    /// not a filesystem lock against another process or the active recorder.
    pub(super) fn claim(directory: &'a Path) -> Result<Self> {
        let id = directory
            .file_name()
            .ok_or_else(|| eyre!("the meeting has no id"))?
            .to_string_lossy();
        let claim = InProgress::claim(&id)
            .ok_or_else(|| eyre!("the meeting is busy writing notes or edits"))?;
        Ok(Self::claimed(directory, claim))
    }

    pub(super) fn claimed(directory: &'a Path, claim: InProgress) -> Self {
        Self {
            directory,
            _claim: claim,
        }
    }

    pub(super) fn update<T>(
        &mut self,
        edit: impl FnOnce(&mut MeetingManifest) -> Result<T>,
    ) -> Result<(MeetingManifest, T)> {
        let _guard = lock_manifest();
        let mut manifest = read_manifest(self.directory)?;
        #[cfg(test)]
        tests::publication_window(self.directory, tests::Window::Read);
        let result = edit(&mut manifest)?;
        #[cfg(test)]
        tests::publication_window(self.directory, tests::Window::Publish);
        write_manifest_unlocked(self.directory, &manifest)?;
        Ok((manifest, result))
    }
}

pub(super) fn rename(
    directory: &Path,
    title: &str,
    descriptive_filenames: bool,
) -> Result<MeetingManifest> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(eyre!("The title is empty"));
    }
    // This short-lived claim also permits the existing active-recording
    // rename path; it is never held for the lifetime of the recording.
    let (manifest, markdown_error) = MeetingWrite::claim(directory)?.update(|manifest| {
        let previous = super::display_title(manifest);
        manifest.title = title;
        super::set_title_source(manifest, super::TitleSource::User);
        let next = super::display_title(manifest);
        let mut markdown_error = None;
        let title_changed = previous != next;
        let mut heading_updated = title_changed;
        if heading_updated
            && let Some(path) = manifest.export_path.clone().filter(|path| path.exists())
            && let Err(error) = super::notes::retitle_markdown_file(
                &path,
                &mut manifest.export_sha256,
                &previous,
                &next,
                &manifest.saved_research,
            )
        {
            tracing::warn!(%error, meeting = manifest.id, "could not retitle meeting Markdown");
            markdown_error = Some(error);
            heading_updated = false;
        }
        // A failed heading update keeps the old name, as notes do. The
        // separate notes file follows independently while still Hex-owned.
        if heading_updated {
            super::export_name::rename_to_title(manifest, &next, descriptive_filenames);
        }
        if title_changed {
            super::notes_file::refresh(manifest);
        }
        Ok(markdown_error)
    })?;
    match markdown_error {
        Some(error) => Err(error.wrap_err("Renamed, but the Markdown heading was not updated")),
        None => Ok(manifest),
    }
}

#[cfg(test)]
mod tests;

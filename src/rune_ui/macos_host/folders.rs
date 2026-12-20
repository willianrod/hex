//! The macOS host's meeting folder pickers and their saved settings.

use std::path::PathBuf;

use super::{Request, tr};

/// Opens the folder panel beside the window, starting at the current
/// meetings folder.
pub(super) fn choose_folder() -> crate::desktop::file_dialog::Pending {
    use crate::desktop::file_dialog::{Dialog, Target};
    crate::desktop::file_dialog::open(
        Dialog {
            title: tr("Transcript folder").into(),
            target: Target::Folder,
            directory: Some(crate::app_settings::meeting_output_folder()),
        },
        || crate::macos_rune::on_main_thread(|| {}),
    )
}

/// Opens the research workspace folder panel, starting at the pinned folder
/// when it still exists and the home folder otherwise.
pub(super) fn choose_research_folder() -> crate::desktop::file_dialog::Pending {
    use crate::desktop::file_dialog::{Dialog, Target};
    let directory = crate::app_settings::meeting_research_workspace()
        .filter(|folder| folder.is_dir())
        .or_else(crate::app_paths::home_dir);
    crate::desktop::file_dialog::open(
        Dialog {
            title: tr("Research workspace").into(),
            target: Target::Folder,
            directory,
        },
        || crate::macos_rune::on_main_thread(|| {}),
    )
}

/// Saves the chosen meetings folder; the runtime publishes it to the window.
pub(super) fn save_meetings_folder(folder: PathBuf) -> Result<(), String> {
    save_meeting_settings(|settings| settings.meetings.output_folder = Some(folder))
}

/// Saves the chosen research workspace; the runtime publishes it to the
/// window.
pub(super) fn save_research_workspace(folder: PathBuf) -> Result<(), String> {
    save_meeting_settings(|settings| settings.meetings.research_workspace = Some(folder))
}

fn save_meeting_settings(
    change: impl FnOnce(&mut crate::app_settings::AppSettings),
) -> Result<(), String> {
    let mut settings =
        crate::app_settings::AppSettings::load().map_err(|error| format!("{error:#}"))?;
    let base = settings.clone();
    change(&mut settings);
    base.update(&settings)
        .map_err(|error| format!("{error:#}"))?;
    if let Some(runtime) = crate::macos_rune::runtime() {
        runtime
            .send(Request::ReloadSettings)
            .map_err(|error| format!("{error:#}"))?;
    }
    Ok(())
}

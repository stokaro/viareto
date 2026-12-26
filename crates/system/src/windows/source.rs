//! The app a link came from, see [`crate::programs`]. Where the parent says
//! nothing, the window in front is a guess. The title of a window belongs to
//! the program that shows it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use viareto_core::browsers;
use viareto_core::ports::{App, Availability, PortError, SourceApps, TitleAccess, WindowTitles};
use viareto_core::request::{Confidence, Source, SourceApp};
use viareto_core::target::{AppId, Workspaces};

use super::{System, as_app, ffi, web_app};
use crate::programs::{self, Program};

/// How long ago somebody typed a command that they still wait for. An agent
/// that has been running for longer opens links on its own.
const JUST: Duration = Duration::from_secs(3);

impl System {
    /// An app from a package has an identity, and one that is registered for
    /// links has the name of its registration. The rest is known by the name
    /// of its file.
    fn identify(&self, program: &Program) -> (AppId, String) {
        if let Some(package) = &program.package {
            let name = ffi::installed_app(package).map(|item| item.name);
            let name = name.unwrap_or_else(|| program.file());
            return (AppId::new(package.as_str()), name);
        }
        let path = program.path.as_os_str();
        let registered = self.registered().into_iter();
        if let Some(app) = registered
            .map(as_app)
            .find(|app| app.path.as_os_str().eq_ignore_ascii_case(path))
        {
            return (app.id, app.name);
        }
        let name = ffi::description(&program.path).unwrap_or_else(|| program.file());
        (AppId::new(program.file()), name)
    }

    fn named(&self, program: &Program, confidence: Confidence) -> Option<SourceApp> {
        let (id, name) = self.identify(program);
        (!browsers::is_own(&id) && !is_this(program)).then_some(SourceApp {
            id,
            name,
            confidence,
        })
    }
}

/// Viareto opens pages of its own.
fn is_this(program: &Program) -> bool {
    std::env::current_exe().is_ok_and(|own| {
        own.as_os_str()
            .eq_ignore_ascii_case(program.path.as_os_str())
    })
}

impl WindowTitles for System {
    /// The window in front, when it is one of the app. Otherwise the click was
    /// in the window of the app that is next.
    fn title(&self, source: &Source) -> Availability<String> {
        let Source::Known(app) = source else {
            return Availability::unavailable("nobody knows the app that the link came from");
        };
        // The look for the identity of a program reads the registry.
        let mut known: HashMap<PathBuf, bool> = HashMap::new();
        let mut titles = ffi::titles(&programs::is_desktop);
        let window = titles.find(|(program, _)| {
            let is_it = || self.identify(program).0 == app.id;
            *known.entry(program.path.clone()).or_insert_with(is_it)
        });
        window.filter(|(_, title)| !title.is_empty()).map_or(
            Availability::unavailable("the app has no window with a title"),
            |(_, title)| Availability::Available(title),
        )
    }

    fn access(&self) -> TitleAccess {
        TitleAccess::Open
    }

    fn ask_for_access(&self) -> Result<(), PortError> {
        Ok(())
    }
}

impl SourceApps for System {
    fn source(&self, process: Option<u32>) -> Source {
        let start = process.or_else(ffi::parent_of_this);
        if let Some(program) = programs::sender(start, &ffi::process)
            && let Some(app) = self.named(&program, Confidence::Certain)
        {
            return Source::Known(app);
        }
        let front = ffi::program_in_front(&programs::is_desktop);
        front
            .and_then(|program| self.named(&program, Confidence::Likely))
            .map_or_else(
                || Source::Unknown("Windows does not say which app opened the link".to_owned()),
                Source::Known,
            )
    }

    /// The process that asked for the link can have ended by now. An app with
    /// a window has not, so it was a command that some program ran.
    fn is_awaited(&self, process: Option<u32>, _: &Source) -> bool {
        let Some(start) = process.or_else(ffi::parent_of_this) else {
            return false;
        };
        if let Some(console) = ffi::console_of(start) {
            let command = programs::command(start, &console.processes, &ffi::process);
            let is_new = command.and_then(ffi::age).is_none_or(|age| age < JUST);
            return console.is_in_front && is_new;
        }
        // Nobody types on the desktop.
        let Some(front) = ffi::program_in_front(&programs::is_desktop) else {
            return true;
        };
        programs::is_from(&front.path, start, &ffi::process).unwrap_or(true)
    }

    fn source_at(&self, path: &Path) -> Option<App> {
        let item = ffi::app_item(path)?;
        let id = item.id.map(AppId::new);
        // A page that is an app opens its links in the process of the browser.
        if id.as_ref().is_some_and(|id| web_app(id).is_some()) {
            return None;
        }
        let package = id
            .filter(|id| item.program.is_none() && id.as_str().contains('!'))
            .map(|id| id.to_string());
        let program = Program {
            path: item.program.unwrap_or_else(|| path.to_owned()),
            package,
            parent: None,
        };
        if let Some(file) = programs::behind_updater(&program.file(), &item.arguments) {
            return Some(App {
                id: AppId::new(file),
                name: item.name,
                path: path.to_owned(),
                is_web_app: false,
                workspaces: Workspaces::None,
            });
        }
        let (id, name) = self.identify(&program);
        Some(App {
            id,
            name,
            path: program.path,
            is_web_app: false,
            workspaces: Workspaces::None,
        })
    }
}

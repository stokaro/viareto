//! A read-only view of the user's choices for one store-edition request.
//! This is an experiment. It does not write settings or ask the store.

use super::{Desktop, FakeSystem, Request, Router, Rules, Target, UNIX_EPOCH, Utc};
use viareto_core::route::{Question, Report};

use crate::edition::{Choices, Edition};

impl Desktop {
    fn with_router<T>(
        &self,
        system: &FakeSystem,
        use_router: impl FnOnce(&Router<'_>, &Choices) -> T,
    ) -> T {
        let browsers = system.browsers.borrow();
        let edition = Edition::preview(self.platform, !self.access.unlocked());
        let choices = edition.choices(&self.settings, &browsers);
        let settings = choices.view(&self.settings, &browsers);
        drop(browsers);
        let now = settings.in_force(UNIX_EPOCH, &Utc);
        let router = Router {
            settings: &settings,
            now: &now,
            rules: &Rules::compile(&settings.rules),
            ports: system.ports(),
            platform: self.platform,
            listener: None,
        };
        use_router(&router, &choices)
    }

    pub(super) fn deliver(&self, system: &FakeSystem, click: Request) -> Report {
        self.with_router(system, |router, choices| {
            let mut report = choices.deliver(router, &self.settings, click);
            if let Some(question) = &mut report.question {
                choices.restrict(question, &self.settings, &system.browsers.borrow());
            }
            report
        })
    }

    fn answer(&self, system: &FakeSystem, mut pending: Question, target: &Target) -> Report {
        // The purchase may have been revoked since the window opened.
        // Keep the original decisions and ask again with the current choices.
        self.with_router(system, |router, choices| {
            if !choices.allows(target) {
                let browsers = system.browsers.borrow();
                pending.choices = choices.shown(router.settings, &browsers);
                choices.restrict(&mut pending, router.settings, &browsers);
                return Report {
                    question: Some(pending),
                    ..Report::default()
                };
            }
            Router {
                settings: &self.settings,
                ..*router
            }
            .answer(pending, target, Default::default())
        })
    }
}

mod tests;

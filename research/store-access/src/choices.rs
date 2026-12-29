//! A read-only view of the user's choices for one store-edition request.
//! This is an experiment. It does not write settings or ask the store.

use super::{Desktop, FakeSystem, Request, Router, Rules, Settings, Target, UNIX_EPOCH, Utc};
use viareto_core::choice;
use viareto_core::route::{Question, Report};
use viareto_core::settings::Use;
use viareto_core::target::Browser;

enum Choices {
    Full,
    Free(Vec<Target>),
}

impl Choices {
    fn free(settings: &Settings, browsers: &[Browser]) -> Self {
        let mut allowed = Vec::<Target>::new();
        // Start from the user's order, before a search or a filter for
        // running browsers. If all rows are hidden, fall back to ordinary
        // destinations without turning on private browsing by accident.
        for entry in choice::shown(settings, browsers) {
            let target = entry.place.target();
            if !entry.shown && matches!(target, Target::Private(_)) {
                continue;
            }
            if !allowed.iter().any(|other| other.is_same(&target)) {
                allowed.push(target);
            }
            if allowed.len() == 2 {
                break;
            }
        }
        Self::Free(allowed)
    }

    fn allows(&self, target: &Target) -> bool {
        let Self::Free(allowed) = self else {
            return true;
        };
        if let Some((_, group)) = target.several() {
            // An implicit running or last-used group selects applications,
            // not profiles. Do not silently substitute an unselected default
            // profile for the user's work or personal profile.
            if group.among.is_empty()
                && allowed.iter().any(|entry| {
                    matches!(entry,
                    Target::Browser(browser) if browser.profile.is_some()
                        && !self.allows(&Target::browser(browser.browser.clone())))
                })
            {
                return false;
            }
            return group.among.iter().all(|member| self.allows(member))
                && group
                    .otherwise
                    .as_deref()
                    .is_none_or(|other| self.allows(other));
        }
        !matches!(target, Target::Browser(_) | Target::Private(_))
            || allowed.iter().any(|item| item.is_same(target))
    }

    fn limit_picker(&self, pending: &mut Question, settings: &Settings, system: &FakeSystem) {
        if matches!(self, Self::Full) {
            return;
        }
        let allowed = |choice: &choice::Choice| self.allows(&choice.place.target());
        for decision in &mut pending.decisions {
            // A shortlist can outlive the purchase too.
            decision.among.retain(allowed);
        }
        pending.choices.retain(allowed);
        if pending.choices.is_empty() {
            // A running-only filter may have selected an unavailable third
            // browser. Show the two choices that are usable now.
            pending.choices = choice::shown(settings, &system.browsers.borrow());
        }
    }

    fn apply(&self, settings: &mut Settings, browsers: &[Browser]) {
        if matches!(self, Self::Full) {
            return;
        }
        // A managed rule originates in a separate organization policy.
        // Reading a user settings file always clears this flag.
        settings.rules.retain(|rule| rule.managed);
        for entry in choice::all(settings, browsers) {
            let target = entry.place.target();
            choice::set_shown(settings, browsers, &target, self.allows(&target));
        }
        for policy in settings.apps.values_mut() {
            if let Use::Target(target) = policy
                && !self.allows(target)
            {
                *policy = Use::Off;
            }
        }
    }
}

impl Desktop {
    fn with_router<T>(
        &self,
        system: &FakeSystem,
        use_router: impl FnOnce(&Router<'_>, &Choices) -> T,
    ) -> T {
        let browsers = system.browsers.borrow();
        let choices = if self.access.unlocked() {
            Choices::Full
        } else {
            Choices::free(&self.settings, &browsers)
        };
        let mut settings = self.settings.clone();
        choices.apply(&mut settings, &browsers);
        drop(browsers);
        // Check the targets in effect, including a mode or a Focus override.
        let mut now = settings.in_force(UNIX_EPOCH, &Utc);
        if !settings.is_locked("primary") {
            // Removing the primary entirely would silently open the link in
            // the first browser. Ask before changing browser or profile.
            if now.primary.is_some_and(|target| !choices.allows(target)) {
                now.primary = Some(&Target::Prompt);
            }
            if now.own.is_some_and(|target| !choices.allows(target)) {
                now.own = Some(&Target::Prompt);
            }
        }
        if !settings.is_locked("alternative") && !choices.allows(now.alternative) {
            now.alternative = &Target::Prompt;
        }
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

    pub(super) fn deliver(&self, system: &FakeSystem, mut click: Request) -> Report {
        self.with_router(system, |router, choices| {
            if click
                .force
                .target
                .as_ref()
                .is_some_and(|target| !choices.allows(target))
            {
                click.force.target = None;
                click.force.prompt = true;
            }
            // Decide with the free choices. Keep the user's ordinary fallback
            // list for a launch failure. Both choices might be profiles of
            // the same browser, and that browser may not start at all.
            let decisions = router.decide(&click);
            let mut report = Router {
                settings: &self.settings,
                ..*router
            }
            .open(decisions);
            if let Some(pending) = &mut report.question {
                choices.limit_picker(pending, router.settings, system);
            }
            report
        })
    }

    fn answer(&self, system: &FakeSystem, mut pending: Question, target: &Target) -> Report {
        // The purchase may have been revoked since the window opened.
        // Keep the original decisions and ask again with the current choices.
        self.with_router(system, |router, choices| {
            if !choices.allows(target) {
                pending.choices = choice::shown(router.settings, &system.browsers.borrow());
                choices.limit_picker(&mut pending, router.settings, system);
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

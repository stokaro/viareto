//! Which browser destinations the desktop can offer right now. The ordinary
//! application is unrestricted. A test desktop can supply the free edition.
//! No receipt or access state forms part of the user's settings.

use std::borrow::Cow;

use viareto_core::choice::{self, Choice};
#[cfg(test)]
use viareto_core::feature::Platform;
use viareto_core::request::Request;
use viareto_core::route::{Question, Report, Router};
use viareto_core::settings::{Settings, Use};
use viareto_core::target::{Browser, Target};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Edition {
    #[default]
    Full,
    #[cfg(test)]
    Store { free: bool },
}

impl Edition {
    #[cfg(test)]
    pub(crate) fn preview(platform: Platform, free: bool) -> Self {
        match (platform, free) {
            (Platform::Macos | Platform::Windows, free) => Self::Store { free },
            (Platform::Linux, _) => Self::Full,
        }
    }

    pub(crate) fn limited(self) -> bool {
        match self {
            Self::Full => false,
            #[cfg(test)]
            Self::Store { free } => free,
        }
    }

    pub(crate) fn choices(self, settings: &Settings, browsers: &[Browser]) -> Choices {
        if self.limited() {
            Choices::free(settings, browsers)
        } else {
            Choices::Full
        }
    }
}

#[derive(Debug)]
pub(crate) enum Choices {
    Full,
    Free(Vec<Target>),
}

impl Choices {
    pub(crate) fn free(settings: &Settings, browsers: &[Browser]) -> Self {
        let mut allowed = Vec::<Target>::new();
        // Take the user's order before a search or a running-only filter.
        // When everything is hidden, never introduce a private window.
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

    pub(crate) fn allows(&self, target: &Target) -> bool {
        let Self::Free(allowed) = self else {
            return true;
        };
        if let Some((_, group)) = target.several() {
            // Implicit running and last-used groups name applications. A
            // profile alone never grants its browser's default profile.
            if group.among.is_empty()
                && allowed.iter().any(|entry| {
                    matches!(entry, Target::Browser(browser) if browser.profile.is_some()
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

    pub(crate) fn shown(&self, settings: &Settings, browsers: &[Browser]) -> Vec<Choice> {
        let mut shown = choice::shown(settings, browsers);
        if matches!(self, Self::Free(_)) {
            shown.retain(|entry| self.allows(&entry.place.target()));
        }
        shown
    }

    pub(crate) fn restrict(
        &self,
        question: &mut Question,
        settings: &Settings,
        browsers: &[Browser],
    ) {
        if matches!(self, Self::Full) {
            return;
        }
        let allowed = |choice: &Choice| self.allows(&choice.place.target());
        for decision in &mut question.decisions {
            decision.among.retain(allowed);
        }
        question.choices.retain(allowed);
        if question.choices.is_empty() {
            // The only running browser may have been outside the pair.
            question.choices = self.shown(settings, browsers);
        }
    }

    /// Apply the same limit to an ordinary click and to a URL command.
    /// Deciding and asking use the current view. An automatic fallback may
    /// need another browser if both choices belong to one failed program.
    pub(crate) fn deliver(
        &self,
        router: &Router<'_>,
        saved: &Settings,
        mut request: Request,
    ) -> Report {
        if matches!(self, Self::Full) {
            return router.route(&request);
        }
        if request
            .force
            .target
            .as_ref()
            .is_some_and(|target| !self.allows(target))
        {
            request.force.target = None;
            request.force.prompt = true;
        }
        // Leave the original offer intact until the window is ready.
        // Store access may change while this request is running.
        Router {
            settings: saved,
            ..*router
        }
        .open(router.decide(&request))
    }

    /// The caller can change or save the original settings separately.
    pub(crate) fn view<'a>(
        &self,
        original: &'a Settings,
        browsers: &[Browser],
    ) -> Cow<'a, Settings> {
        let Self::Free(allowed) = self else {
            return Cow::Borrowed(original);
        };
        let mut settings = original.clone();
        settings.rules.retain(|rule| rule.managed);
        choice::show_only(&mut settings, browsers, allowed);
        for policy in settings.apps.values_mut() {
            if let Use::Target(target) = policy
                && !self.allows(target)
            {
                *policy = Use::Off;
            }
        }
        let check = |target: &mut Target| {
            if !self.allows(target) {
                *target = Target::Prompt;
            }
        };
        if !original.is_locked("primary") {
            if let Some(primary) = settings.primary.as_mut() {
                check(primary);
            }
            if let Some(target) = settings.for_now.as_mut() {
                check(&mut target.target);
            }
            if let Some(primary) = settings.focus.as_mut().and_then(|f| f.primary.as_mut()) {
                check(primary);
            }
            for primary in settings.modes.iter_mut().filter_map(|m| m.primary.as_mut()) {
                check(primary);
            }
        }
        if !original.is_locked("alternative") {
            check(&mut settings.alternative);
            for alt in settings
                .modes
                .iter_mut()
                .filter_map(|m| m.alternative.as_mut())
            {
                check(alt);
            }
        }
        Cow::Owned(settings)
    }
}

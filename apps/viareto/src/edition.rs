//! Which browser destinations the desktop can offer right now. The ordinary
//! application is unrestricted. The one that a store sells has a free mode, and
//! only its build and the tests have that code (`sells`, see `build.rs`).
//! No receipt or access state forms part of the user's settings.

use std::borrow::Cow;

use viareto_core::browsers;
use viareto_core::choice::{self, Choice};
use viareto_core::request::Request;
use viareto_core::route::{Question, Report, Router};
use viareto_core::settings::{Settings, Use};
use viareto_core::target::{Browser, Target};

#[cfg(any(test, sells))]
#[path = "trial.rs"]
pub(crate) mod trial;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Edition {
    #[default]
    Full,
    #[cfg(any(test, sells))]
    Store { free: bool, trial: trial::Trial },
}

impl Edition {
    /// Before the store has said anything. A purchase of an earlier day is
    /// known at once, see the adapter in `crates/platform-macos/store`.
    #[cfg(any(test, sells))]
    pub(crate) const SOLD: Edition = Edition::Store {
        free: true,
        trial: trial::Trial::Unused,
    };

    pub(crate) fn limited(self) -> bool {
        match self {
            Self::Full => false,
            #[cfg(any(test, sells))]
            Self::Store { free, trial } => free && trial.deadline().is_none(),
        }
    }

    pub(crate) fn choices<'a>(self, settings: &Settings, browsers: &'a [Browser]) -> Choices<'a> {
        Choices {
            browsers,
            allowed: self.limited().then(|| Choices::free(settings, browsers)),
        }
    }
}

/// Keep the same inventory for the pair and for resolving saved applications.
#[derive(Debug)]
pub(crate) struct Choices<'a> {
    browsers: &'a [Browser],
    allowed: Option<Vec<Target>>,
}

impl Choices<'_> {
    fn free(settings: &Settings, browsers: &[Browser]) -> Vec<Target> {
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
        allowed
    }

    pub(crate) fn allows(&self, target: &Target) -> bool {
        let Some(allowed) = &self.allowed else {
            return true;
        };
        // Like route::resolve, an application that names a browser opens
        // its default profile, even for an ID saved on another platform.
        if let Target::App(app) = target
            && let Some((browser, _)) = browsers::find(self.browsers, &app.app)
        {
            return self.allows(&Target::browser(browser.id.clone()));
        }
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

    pub(crate) fn shown(&self, settings: &Settings) -> Vec<Choice> {
        let mut shown = choice::shown(settings, self.browsers);
        if self.allowed.is_some() {
            shown.retain(|entry| self.allows(&entry.place.target()));
        }
        shown
    }

    pub(crate) fn restrict(&self, question: &mut Question, settings: &Settings) {
        if self.allowed.is_none() {
            return;
        }
        // The waiting list intersects the original shortlists with the
        // current offer. Keep those shortlists intact for restoration.
        question
            .choices
            .retain(|choice| self.allows(&choice.place.target()));
        if question.choices.is_empty() {
            // The only running browser may have been outside the pair.
            question.choices = self.shown(settings);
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
        if self.allowed.is_none() {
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
    pub(crate) fn view<'a>(&self, original: &'a Settings) -> Cow<'a, Settings> {
        let Some(allowed) = &self.allowed else {
            return Cow::Borrowed(original);
        };
        let mut settings = original.clone();
        settings.rules.retain(|rule| rule.managed);
        choice::show_only(&mut settings, self.browsers, allowed);
        for policy in settings.apps.values_mut() {
            if let Use::Target(target) = policy
                && !self.allows(target)
            {
                // A disabled service would open in the default browser.
                *target = Target::Prompt;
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

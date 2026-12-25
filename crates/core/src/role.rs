//! Who gets the links that the user clicks. Another app, or an update of the
//! system, can take them from Viareto at any time, and then no link arrives
//! that could show it.

use serde::{Deserialize, Serialize};

use crate::browsers;
use crate::ports::{Catalog, DefaultBrowser};
use crate::target::{AppId, Browser, Target};

/// What became of the links with one scheme.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hold {
    /// They never came to Viareto, or the user gave them away.
    #[default]
    None,
    Held,
    /// They came to Viareto until another app took them.
    Lost,
}

/// What Viareto remembers about the links with one scheme.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Role {
    pub hold: Hold,
    /// The app that had them before Viareto. No system tells it afterwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<AppId>,
}

impl Role {
    /// Returns whether another app has taken the links since the last time.
    fn see(&mut self, app: Option<&AppId>) -> bool {
        if app.is_some_and(browsers::is_own) {
            self.hold = Hold::Held;
            return false;
        }
        if let Some(another) = app {
            self.before = Some(another.clone());
        }
        let is_lost = self.hold == Hold::Held;
        if is_lost {
            self.hold = Hold::Lost;
        }
        is_lost
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Roles {
    pub http: Role,
    pub https: Role,
}

impl Roles {
    /// Compares what the system says with the last time, and remembers it.
    /// Returns whether another app has taken links from Viareto. It says so
    /// once for each loss, also when Viareto did not run meanwhile.
    pub fn see(&mut self, now: &DefaultBrowser) -> bool {
        let http = self.http.see(now.http.as_ref());
        let https = self.https.see(now.https.as_ref());
        http || https
    }

    /// Links went to another app and did not come back.
    pub fn are_lost(&self) -> bool {
        [&self.http, &self.https]
            .into_iter()
            .any(|role| role.hold == Hold::Lost)
    }

    /// The user gives the links to another app. That is no loss.
    pub fn give_up(&mut self) {
        self.http.hold = Hold::None;
        self.https.hold = Hold::None;
    }

    /// The browser from before Viareto, for a question that knows only one.
    pub fn before(&self) -> Option<&AppId> {
        self.https.before.as_ref().or(self.http.before.as_ref())
    }

    /// Who gets the links when Viareto gives them back: the browser that had
    /// them, or else the primary one. Neither may be there any more.
    pub fn successors(&self, primary: Option<&Target>, browsers: &[Browser]) -> DefaultBrowser {
        let primary = primary.and_then(Target::app_id);
        let find = |role: &Role| {
            let wanted = [role.before.as_ref(), self.before(), primary];
            let mut wanted = wanted.into_iter().flatten();
            wanted
                .find(|id| browsers.iter().any(|browser| browser.id == **id))
                .cloned()
        };
        DefaultBrowser {
            http: find(&self.http),
            https: find(&self.https),
        }
    }
}

/// The names of the browsers that get links, each once.
pub fn names(now: &DefaultBrowser, browsers: &[Browser]) -> Vec<String> {
    let mut names = Vec::new();
    for id in [&now.http, &now.https].into_iter().flatten() {
        let browser = browsers.iter().find(|browser| browser.id == *id);
        names.extend(browser.map(|browser| browser.name.clone()));
    }
    names.dedup();
    names
}

/// Says who gets the links instead of Viareto. `None` when Viareto gets all.
pub fn others(now: &DefaultBrowser, catalog: &dyn Catalog) -> Option<String> {
    if now.is_viareto() {
        return None;
    }
    let browsers = catalog.browsers().unwrap_or_default();
    let name = |app: &Option<AppId>| {
        let app = app.as_ref()?;
        let browser = browsers.iter().find(|browser| browser.id == *app);
        let name = browser.map(|browser| browser.name.clone());
        name.or_else(|| Some(catalog.app(app)?.name))
    };
    let another = |app: &Option<AppId>| name(app).unwrap_or_else(|| "another app".to_owned());
    Some(match (now.has_http(), now.has_https()) {
        (true, _) => format!(
            "Viareto gets the links with http, and {} those with https, which are nearly all.",
            another(&now.https)
        ),
        (_, true) => format!(
            "Viareto gets the links with https, and {} those with http.",
            another(&now.http)
        ),
        _ => match (name(&now.http), name(&now.https)) {
            (Some(http), Some(https)) if http != https => format!(
                "{https} is the default browser, and {http} gets the links with http. The links \
                 that you click do not come to Viareto."
            ),
            (_, Some(name)) => format!(
                "{name} is the default browser, so the links that you click do not come to \
                 Viareto."
            ),
            (_, None) => "Viareto is not the default browser, so the links that you click do not \
                          come to it."
                .to_owned(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeSystem;

    fn now(http: &str, https: &str) -> DefaultBrowser {
        let app = |id: &str| (!id.is_empty()).then(|| AppId::new(id));
        DefaultBrowser {
            http: app(http),
            https: app(https),
        }
    }

    #[test]
    fn a_loss_is_reported_once() {
        let mut roles = Roles::default();
        // Viareto was never the default browser, so nobody took anything.
        assert!(!roles.see(&now("safari", "safari")));
        assert!(!roles.are_lost());
        assert!(!roles.see(&now("viareto", "viareto")));
        assert!(roles.see(&now("firefox", "firefox")));
        assert!(!roles.see(&now("firefox", "firefox")));
        assert!(!roles.see(&now("safari", "safari")));
        assert!(roles.are_lost());
        // It came back, and the next loss is another one.
        assert!(!roles.see(&now("viareto", "viareto")));
        assert!(!roles.are_lost());
        assert!(roles.see(&now("", "")));
        assert!(roles.are_lost());
    }

    #[test]
    fn a_part_can_be_lost_first() {
        let mut roles = Roles::default();
        roles.see(&now("viareto", "viareto"));
        assert!(roles.see(&now("firefox", "viareto")));
        assert!(!roles.see(&now("firefox", "viareto")));
        assert_eq!(roles.https.hold, Hold::Held);
        assert!(roles.see(&now("firefox", "firefox")));
        assert!(!roles.see(&now("viareto", "firefox")));
        assert!(roles.are_lost());
    }

    #[test]
    fn what_the_user_gives_away_is_no_loss() {
        let mut roles = Roles::default();
        roles.see(&now("viareto", "viareto"));
        roles.give_up();
        assert!(!roles.see(&now("firefox", "firefox")));
        assert!(!roles.are_lost());
    }

    #[test]
    fn the_browser_before_viareto_stays_known() {
        let mut roles = Roles::default();
        roles.see(&now("viareto", "com.stokaro.viareto"));
        assert_eq!(roles.before(), None);
        roles.see(&now("firefox", ""));
        assert_eq!(roles.before(), Some(&AppId::new("firefox")));
        roles.see(&now("firefox", "safari"));
        roles.see(&now("viareto", "viareto"));
        roles.see(&now("", ""));
        assert_eq!(roles.http.before, Some(AppId::new("firefox")));
        assert_eq!(roles.https.before, Some(AppId::new("safari")));
    }

    #[test]
    fn the_links_go_back_where_they_came_from() {
        let browsers = FakeSystem::with_browsers().browsers.take();
        let primary = Target::browser("chrome");
        let mut roles = Roles::default();
        let nobody = DefaultBrowser::default();
        assert_eq!(roles.successors(None, &browsers), nobody);
        let to = |http, https| now(http, https);
        assert_eq!(
            roles.successors(Some(&primary), &browsers),
            to("chrome", "chrome")
        );
        roles.see(&now("gone", "firefox"));
        roles.see(&now("viareto", "viareto"));
        assert_eq!(
            roles.successors(Some(&primary), &browsers),
            to("firefox", "firefox")
        );
        roles.see(&now("chrome", "firefox"));
        let successors = roles.successors(None, &browsers);
        assert_eq!(successors, to("chrome", "firefox"));
        assert_eq!(names(&successors, &browsers), ["Chrome", "Firefox"]);
        assert_eq!(names(&to("firefox", "firefox"), &browsers), ["Firefox"]);
        assert!(names(&to("gone", ""), &browsers).is_empty());
    }

    #[test]
    fn the_app_with_the_links_is_named() {
        let system = FakeSystem::with_browsers();
        let others = |http, https| others(&now(http, https), &system);
        assert_eq!(others("viareto", "viareto"), None);
        for (http, https, words) in [
            ("firefox", "firefox", "Firefox is the default browser, so"),
            ("", "firefox", "Firefox is the default browser, so"),
            ("chrome", "firefox", "and Chrome gets the links with http."),
            ("gone", "gone", "Viareto is not the default browser"),
            ("firefox", "", "Viareto is not the default browser"),
            ("viareto", "firefox", "and Firefox those with https"),
            ("viareto", "", "and another app those with https"),
            ("firefox", "viareto", "and Firefox those with http."),
        ] {
            let text = others(http, https).unwrap();
            assert!(text.contains(words), "{http}, {https}: {text}");
        }
    }
}

//! What the application does about a new version of itself: it tells the user,
//! and passes on what the user wants. It never installs anything.

use viareto_core::say;
use viareto_ui_model::{Command, Icon, Key, Notice, Symbol};

use super::{App, Effect};
use crate::updates::{News, Updates, Wish};
use viareto_core::ports::Store;

/// The entry of the menu, the switch in General and the notice.
pub const UPDATES: &str = "updates";

/// At its usual place the entry looks for a version. Above everything else it
/// stands for one that is there.
pub fn found(updates: Option<&Updates>) -> Option<Command> {
    let version = updates?.available.as_ref()?;
    let label = say!("menu-update-available", version = version);
    Some(Command::new(UPDATES, label).icon(Icon::Symbol(Symbol::Info)))
}

pub fn look(updates: Option<&Updates>) -> Option<Command> {
    let updates = updates?;
    (updates.available.is_none() && updates.problem.is_none())
        .then(|| Command::new(UPDATES, say!("menu-updates")))
}

impl<S: Store> App<S> {
    /// For the edition that no store updates.
    pub fn update_itself(&mut self) {
        self.seen.updates = Some(Box::default());
    }

    pub(super) fn updater_says(&mut self, news: News) {
        let Some(updates) = &mut self.seen.updates else {
            return;
        };
        let before = updates.available.clone();
        updates.hear(news.clone());
        let found = updates.available.clone();
        if let News::Failed(why) = news {
            let message = say!("updates-problem", why = why);
            self.effects.push(Effect::Tell(message));
        }
        if found != before {
            self.effects.push(match &found {
                Some(version) => Effect::Notify(Notice {
                    key: UPDATES.into(),
                    action: say!("notice-show"),
                    title: say!("updates-available", version = version),
                    text: say!("updates-notice"),
                    buttons: Vec::new(),
                }),
                None => Effect::Withdraw(UPDATES.into()),
            });
            self.draw_tray();
        }
        self.draw_options();
    }

    /// Only the user causes one of these.
    pub(super) fn ask_updater(&mut self, wish: Wish) {
        if self.seen.updates.is_some() && !self.leaving {
            self.effects.push(Effect::AskUpdater(wish));
        }
    }

    pub(super) fn is_update_notice(&self, notice: &Key) -> bool {
        self.seen.updates.is_some() && notice.as_str() == UPDATES
    }
}

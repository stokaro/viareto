//! What General shows of the store: the price, and what came of the last
//! request. It decides nothing about a link. [`crate::edition`] does.

use std::time::SystemTime;

/// What the user asks the store for, always with a button in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// The price. Opening the settings asks too.
    Price,
    Trial,
    Buy,
    /// Restore through the store or apply a copied key in a direct download.
    Restore,
}

/// What the store says, by itself or as an answer.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// What the account has. An answer to a request comes after it.
    Access {
        owns: bool,
        /// When the trial began, if it ever did.
        trial: Option<SystemTime>,
    },
    /// The price of everything, as the store writes it.
    Price(String),
    /// Why there is none. Without a reason the store does not know the product.
    NoPrice(Option<String>),
    Answer(Answer),
}

/// What came of [`Wish::Trial`], [`Wish::Buy`] or [`Wish::Restore`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Done,
    /// The user has closed the window of the store.
    Canceled,
    /// Somebody else has to approve it. That can take days.
    Approval,
    /// The account has no purchase to restore.
    Nothing,
    /// Without a reason the store does not know the product.
    Failed(Option<String>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Price {
    #[default]
    Asked,
    Known(String),
    Unknown(Option<String>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shop {
    /// Fixed at build time. The App Store package has no checkout destination.
    #[cfg(any(test, paddle))]
    pub checkout: Option<&'static str>,
    /// Show a local trial error beside Start, away from license activation.
    #[cfg(any(test, paddle))]
    pub trial_failed: bool,
    pub price: Price,
    /// The store has not answered this one yet.
    pub waits: Option<Wish>,
    /// The last answer that the user has to know about.
    pub last: Option<Answer>,
}

impl Shop {
    fn can_start_trial(&self) -> bool {
        // A download can start offline. Only StoreKit needs a price first.
        #[cfg(any(test, paddle))]
        if self.checkout.is_some() {
            return true;
        }
        matches!(self.price, Price::Known(_))
    }

    /// Returns whether the purchase adapter has to be asked.
    pub fn ask(&mut self, wish: Wish) -> bool {
        if self.waits.is_some() {
            return false;
        }
        if wish == Wish::Price {
            // The old one stays until there is another.
            if !matches!(self.price, Price::Known(_)) {
                self.price = Price::Asked;
            }
            return true;
        }
        if wish == Wish::Trial && !self.can_start_trial() {
            return false;
        }
        #[cfg(any(test, paddle))]
        {
            self.trial_failed = false;
        }
        self.waits = Some(wish);
        self.last = None;
        true
    }

    pub fn hear(&mut self, news: &News) {
        match news {
            // The application compares it with what the account had before.
            News::Access { .. } => {}
            News::Price(price) if price.trim().is_empty() => self.price = Price::Unknown(None),
            News::Price(price) => self.price = Price::Known(price.clone()),
            News::NoPrice(why) if !matches!(self.price, Price::Known(_)) => {
                self.price = Price::Unknown(why.clone());
            }
            News::NoPrice(_) => {}
            News::Answer(answer) => {
                #[cfg(any(test, paddle))]
                if self.checkout.is_some()
                    && self.waits == Some(Wish::Trial)
                    && matches!(answer, Answer::Failed(_))
                {
                    self.trial_failed = true;
                    self.waits = None;
                    return;
                }
                self.waits = None;
                self.last = match answer {
                    Answer::Done | Answer::Canceled => None,
                    answer => Some(answer.clone()),
                };
            }
        }
    }
}

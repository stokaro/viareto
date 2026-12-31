//! The App Store, for the edition that it sells.
//!
//! StoreKit speaks Swift only. The adapter is `store/Store.swift` in this crate,
//! and `cargo xtask store-package` links it into the application. A program
//! without it says that the store offers nothing, and stays in the free mode.

use std::time::SystemTime;

use crate::native;

/// What the user can ask for. All but the price can open a window of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Price,
    Trial,
    Buy,
    Restore,
}

/// What the store says.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// By itself, and before [`Heard::Done`].
    Access {
        owns: bool,
        /// When the trial began.
        trial: Option<SystemTime>,
    },
    /// The price of the full version, as the store writes it.
    Price(String),
    /// Without a reason the store does not know the product.
    NoPrice(Option<String>),
    /// One of these answers each wish but the one for the price.
    Done,
    Canceled,
    Approval,
    Nothing,
    Failed(Option<String>),
}

/// Listens to the store until the program ends. To be called once on the main
/// thread. `hear` gets what was known the last time before this returns.
pub fn open(hear: impl Fn(Heard) + 'static) {
    native::store::open(hear);
}

/// Can be called from any thread. The answer goes to the closure of [`open`].
pub fn ask(wish: Wish) {
    native::on_main(move |mtm| native::store::ask(wish, mtm));
}

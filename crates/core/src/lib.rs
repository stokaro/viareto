//! Viareto's portable core.
//!
//! Everything that decides where a link goes belongs here: the link pipeline,
//! rules, the catalogs of browsers, apps and tracking parameters, settings,
//! history and the event log. The core knows no toolkit and makes no system
//! call. It asks the operating system through ports that `viareto-system`
//! implements, and the desktop shells draw what `viareto-ui-model` describes.
//!
//! The repository starts with the [feature ledger](feature): the list of what
//! Viareto has to do on each platform to match the reference application, and
//! what is built so far. `docs/parity.md` is generated from it.

pub mod automation;
pub mod browsers;
pub mod catalog;
pub mod checks;
pub mod choice;
pub mod copied;
pub mod event;
pub mod feature;
pub mod held;
pub mod history;
pub mod import;
pub mod link;
pub mod links;
pub mod managed;
pub mod memory;
pub mod modes;
pub mod named;
pub mod ports;
pub mod report;
pub mod request;
pub mod role;
pub mod route;
pub mod rules;
pub mod scheme;
pub mod script;
pub mod senders;
pub mod services;
pub mod settings;
pub mod shortcuts;
pub mod sync;
pub mod target;
pub mod text;
pub mod trial;
pub mod waiting;
pub mod went;

/// The name users see.
pub const PRODUCT_NAME: &str = "Viareto";

/// The version of this build, from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

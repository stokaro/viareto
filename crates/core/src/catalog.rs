//! The records of the [feature ledger](crate::feature).
//!
//! Each record is one behavior of the reference application, described in
//! Viareto's own words. `docs/reference/velja.md` has the evidence for it.
//! Change a record in the same pull request that changes the behavior, then
//! run `cargo xtask parity-sync`.

use crate::feature::{
    Area, Feature, Platform, Support, built, each, everywhere, planned, shared, unavailable,
};

/// How each platform notices a change of the clipboard.
const CLIPBOARD_MACOS: &str = "Pasteboard change observation";
const CLIPBOARD_WINDOWS: &str = "Clipboard format listener";
const CLIPBOARD_LINUX: &str =
    "Selection events on X11 and XWayland; the data-control protocol on Wayland";

/// Whether a feature is built on a platform. The interface has no control for
/// one that is not.
pub fn is_built(key: &str, platform: Platform) -> bool {
    let mut records = FEATURES.iter().chain(BEYOND);
    let record = records.find(|feature| feature.key == key);
    debug_assert!(record.is_some(), "{key} is in the ledger");
    record.is_some_and(|feature| matches!(feature.support(platform), Support::Implemented { .. }))
}

/// What Viareto does and the reference does not. It is no part of parity.
pub const BEYOND: &[Feature] = &[
    Feature {
        key: "routing.notices",
        area: Area::Routing,
        title: "Say where a link went",
        reference: "A notice says where a link went and why. The user chooses whether it comes never, when a link could not open where it should, for links that a rule opened, or for every link, and a rule can be left out. From the notice the user opens the link in another browser too, or edits the rule. The menu has the last links with the same two commands. Links of the same moment share a notice, and it names the host unless the user wants the whole address.",
        platforms: [
            built("A notification of the system"),
            built("A notification of the system"),
            built("A notification of the desktop"),
        ],
    },
    Feature {
        key: "routing.default-lost",
        area: Area::Routing,
        title: "Notice when another app becomes the default browser",
        reference: "When another app takes the links, or only those of http or https, one notice says which app it is, and the icon has a mark until the links are back. The user can turn the warning off. Viareto never takes the links back by itself. Before the user removes Viareto, it gives the links back to the browser from before.",
        platforms: [
            built(
                "Looks every five seconds, because the system does not tell it; a notification of the system; macOS asks before it gives the links back",
            ),
            built(
                "Waits for a change of the user's choice in the registry; a notification of the system; Windows asks which browser gets the links",
            ),
            built(
                "Waits for a change of the lists of default apps; a notification of the desktop; writes the browser from before back",
            ),
        ],
    },
    Feature {
        key: "routing.running-browser",
        area: Area::Routing,
        title: "Open in the browser that runs",
        reference: "The primary browser, the alternative one and the destination of a rule can be the running browser: the first one of a list that has a window. The user chooses the list, its order, and where the link goes when none of them has a window. An entry can name a profile; Viareto does not guess which profile is in use. The log and the notice say why it was this browser.",
        platforms: [
            built(
                "By the windows that the system lists. macOS 26 keeps a closed window of some browsers in that list, so such a browser counts until it quits",
            ),
            built("By the windows on the screen and in the task bar"),
            built(
                "By the windows on X11, on Plasma and on compositors with wlr-foreign-toplevel. GNOME under Wayland does not tell them, so a browser counts there while its program runs",
            ),
        ],
    },
    Feature {
        key: "routing.last-used-browser",
        area: Area::Routing,
        title: "Open in the browser that was used last",
        reference: "The same places can be the browser that was in front last, out of a list of the user. Viareto hears from the system which app comes to the front, keeps that in memory while it runs and writes it nowhere. Until one of the browsers was in front, the link goes where the user wants it in that case.",
        platforms: [
            built("The system reports each app that comes to the front"),
            built("The system reports each window that comes to the front"),
            built(
                "The active window on X11 and on Plasma, and the activated one on compositors with wlr-foreign-toplevel. GNOME under Wayland does not tell it, and the settings do not offer it there",
            ),
        ],
    },
    Feature {
        key: "routing.short-list",
        area: Area::Routing,
        title: "Ask with a short list",
        reference: "The same places can be a list for the picker, which then shows only those browsers and apps in the order of the user. When only one of them is installed, it opens the link without a question.",
        platforms: everywhere(shared(64)),
    },
    Feature {
        key: "routing.modes",
        area: Area::Routing,
        title: "Switch browsers and rules by mode",
        reference: "The user defines modes such as Work, each with its own primary and alternative browser, and limits rules to modes. One mode is in force. The menu, a shortcut and viareto-cli switch it, and the menu says which one it is and why. The log names the mode of each link. A link cannot switch the mode.",
        platforms: [
            built("The filter of a Focus can choose the mode, from macOS 13 on"),
            built("A focus session can choose the mode, from Windows 11 on"),
            built(""),
        ],
    },
    Feature {
        key: "routing.mode-schedule",
        area: Area::Routing,
        title: "Switch the mode by the time",
        reference: "A mode can have times: days of the week with a beginning and an end, also past midnight. What the user switches by hand holds until the next of these times.",
        platforms: everywhere(shared(54)),
    },
    Feature {
        key: "routing.for-a-while",
        area: Area::Routing,
        title: "Use one browser for a while",
        reference: "The menu and viareto-cli set the primary browser for 30 minutes, two hours or another time. Then it is the one from before again. The menu shows the time that is left and offers more time or the end.",
        platforms: everywhere(shared(54)),
    },
    Feature {
        key: "picker.waiting-links",
        area: Area::Picker,
        title: "Answer all waiting links in one window",
        reference: "Links that arrive before the first one has an answer stand in one list with check marks. One choice opens all of them or a part, and another window gives each link a destination of its own. What has no answer yet is in the menu, also after a restart.",
        platforms: everywhere(shared(185)),
    },
    Feature {
        key: "picker.unasked",
        area: Area::Picker,
        title: "Leave the keyboard to a user who types",
        reference: "When a program opens a link that nobody has clicked, the picker appears without the keyboard, so the text that the user types goes on to their window and chooses no browser. A click or the menu gives the picker the keyboard.",
        platforms: [
            built(
                "A panel that is not the key window; Viareto gives the front back to the app that had it",
            ),
            built("A window that is shown without activation"),
            built(
                "A window with no user time on X11, a surface without a keyboard on Wayland. GNOME gives every new window the keyboard, so the picker takes no key there until nobody has typed for a second, and that text is lost",
            ),
        ],
    },
    Feature {
        key: "picker.list-layout",
        area: Area::Picker,
        title: "Show the browsers as a list",
        reference: "The picker can have a list in the place of the row of icons: a line for each browser, profile and app with its icon, its name and its keys. A long list scrolls, and the keyboard scrolls with it. Everything that the row does works in the list.",
        platforms: [
            built("Buttons without a border in an NSScrollView"),
            built("Subtle buttons in a ScrollViewer"),
            built(
                "Flat buttons in a GtkScrolledWindow with GTK or item delegates in a single column of a Qt Quick GridView on Plasma",
            ),
        ],
    },
    Feature {
        key: "picker.filter",
        area: Area::Picker,
        title: "Find a browser by typing",
        reference: "Typing in the picker leaves the browsers, profiles and apps with these words in their name. Return opens the first one, and the digits belong to those that are left. A letter that the user gave to a browser opens it as long as nothing has been typed, and Control or Command with F goes into the field at once. A screen reader says how many are left.",
        platforms: [
            built("NSSearchField"),
            built("AutoSuggestBox"),
            built("GtkSearchEntry with GTK or Kirigami SearchField on Plasma"),
        ],
    },
    Feature {
        key: "picker.always-control",
        area: Area::Picker,
        title: "Make a rule with a check box",
        reference: "A check box with the name of the site makes a rule of the choice, for those who do not know the key and the menu for it. When a rule for the site exists, the picker says where it opens the links, and another choice changes it.",
        platforms: everywhere(shared(58)),
    },
    Feature {
        key: "picker.last-choice",
        area: Area::Picker,
        title: "Mark the last choice for a site",
        reference: "With the option on, the picker marks the browser that the user chose the last time for the site, and Return opens it. It never opens by itself. With the option off, nothing about the choices is stored.",
        platforms: everywhere(shared(58)),
    },
    Feature {
        key: "picker.edit-link",
        area: Area::Picker,
        title: "Change the link before it opens",
        reference: "A button and a key put the link of the picker into a text field. The link opens as it was typed, and the log has it before and after. A text that is no link opens nowhere, and the field says why.",
        platforms: everywhere(shared(71)),
    },
    Feature {
        key: "picker.qr-code",
        area: Area::Picker,
        title: "Show the link as a QR code",
        reference: "A button and a key show the link of the picker as a code for the camera of a phone. The computer makes the code itself, and the link goes to no service.",
        platforms: everywhere(shared(71)),
    },
    Feature {
        key: "picker.not-encrypted",
        area: Area::Picker,
        title: "Mark a link that is not encrypted",
        reference: "The picker says with a sign and a word that a link is not encrypted, or that it is no web page.",
        platforms: everywhere(shared(71)),
    },
    Feature {
        key: "browsers.own-file",
        area: Area::Browsers,
        title: "Add a browser that Viareto does not know",
        reference: "What Viareto knows about browsers is data: the names of each one, its family and the folder with its profiles, and how that was checked on each system. A file of the user with the same form adds browsers and replaces entries. The diagnostics say what the file changes, or which mistake it has. A browser without an entry opens links, without profiles and private windows.",
        platforms: [
            built("`browsers.json` beside the settings, read at the start"),
            built("`browsers.json` beside the settings, read at the start"),
            built("`browsers.json` beside the settings, read at the start"),
        ],
    },
    Feature {
        key: "browsers.safari-profiles",
        area: Area::Browsers,
        title: "Open links in profiles and private windows of Safari",
        reference: "A profile of Safari and its private window are destinations like those of other browsers. A link opens in a tab of a window of the profile, or in a new window. Viareto uses the menu of Safari for that, after the user has asked for it and macOS has allowed it. When a step fails before Safari has the link, it opens in Safari without the profile, with a message.",
        platforms: [
            built(
                "The accessibility interface; the identifiers of Safari's menu are the same in every language, and a new version of Safari can change them. An edition in the App Sandbox cannot do it",
            ),
            unavailable("There is no Safari"),
            unavailable("There is no Safari"),
        ],
    },
    Feature {
        key: "rules.checks",
        area: Area::Rules,
        title: "Find rules that do not do what they should",
        reference: "Viareto says when no link can match a rule, when an earlier rule takes its links or does the same, and when its browser, profile or app is gone. The editor shows it while the user types and offers the correction or the place above the other rule. It asks before it saves a rule that never matches, that covers an ending such as co.uk, or that looks for a very short text. The list of the rules, the diagnostics and viareto-cli rules check have the findings too. The order of the rules stays the user's.",
        platforms: everywhere(shared(70)),
    },
    Feature {
        key: "rules.joins",
        area: Area::Rules,
        title: "Combine conditions and leave links out",
        reference: "The conditions of a rule are needed one of each kind, all of them or any of them. Exceptions leave out links that the rule would match, by the same conditions and by the app. The editor explains the choice and tries it with a link.",
        platforms: everywhere(shared(65)),
    },
    Feature {
        key: "rules.held-keys",
        area: Area::Rules,
        title: "Match by the held keys",
        reference: "A rule applies only while exactly these modifier keys are down, or while none is. The key for the alternative browser comes before every rule, so the editor does not offer it.",
        platforms: [
            built("The keys at the moment of the click"),
            built("The keys at the moment when Viareto gets the link"),
            built(
                "On X11. Wayland tells the held keys only to the window with the keyboard, so the editor does not offer it there",
            ),
        ],
    },
    Feature {
        key: "rules.ways",
        area: Area::Rules,
        title: "Match by the way a link came",
        reference: "A rule applies only to links that came one way, such as a click, the clipboard, the share menu, the browser extension or an automation. The editor offers the ways that the system has.",
        platforms: everywhere(shared(65)),
    },
    Feature {
        key: "rules.window-title",
        area: Area::Rules,
        title: "Match by the title of the window",
        reference: "A rule applies only when the window in which the user clicked has a text in its title, such as the name of a workspace. The title is read when a link comes and a rule needs it, and it is stored nowhere.",
        platforms: [
            built(
                "The focused window of the app, through the accessibility interface; macOS asks for the permission when the user wants it",
            ),
            built("The window in front, or the next one of the app"),
            built(
                "The active window on X11 and on Plasma. Other desktops on Wayland do not tell it, and the editor does not offer it there",
            ),
        ],
    },
    Feature {
        key: "rules.match-site",
        area: Area::Rules,
        title: "Match a site in any country",
        reference: "A rule matches the name of a site under every ending of a registry, such as youtube.com and youtube.co.uk, and not a name below another site. The endings come from the Public Suffix List.",
        platforms: everywhere(shared(61)),
    },
    Feature {
        key: "rules.match-parameter",
        area: Area::Rules,
        title: "Match by a parameter of the link",
        reference: "A rule applies only when the link has a parameter, with any value, with one value or with one that fits a pattern. It comes on top of the condition about the address.",
        platforms: everywhere(shared(61)),
    },
    Feature {
        key: "rules.closed",
        area: Area::Rules,
        title: "Keep a link closed, or copy it",
        reference: "A rule can have \"Do not open\" or \"Copy the link\" as its destination. A notice names the rule and can open the link all the same, and the menu has the link too. Nothing but a rule can keep a link from opening. When a link cannot be copied, it opens.",
        platforms: [
            built(""),
            built(""),
            built(
                "The command-line program cannot copy, because the copy would go with it, and opens the link",
            ),
        ],
    },
    Feature {
        key: "rules.launch-arguments",
        area: Area::Rules,
        title: "Launch arguments and app windows",
        reference: "A rule or a browser in the list has arguments for the start of the browser, each passed as it is. A rule can show a page in a window without tabs, in the browsers that have such windows. Arguments from a file do not count before the user has allowed them.",
        platforms: everywhere(shared(69)),
    },
    Feature {
        key: "rules.import-routers",
        area: Area::Rules,
        title: "Take over the rules of another link router",
        reference: "The settings of Finicky, Browsers and Browser Picker become rules of Viareto, with the default browser and the order of the list when the user wants them. Nothing in a file is run. The user sees what is added, what works in another way and what stays behind, each with the reason. A rule whose browser is not here is added switched off.",
        platforms: [
            built("The page Rules, the welcome window when a router is set up here, and the CLI"),
            built("The page Rules, the welcome window when a router is set up here, and the CLI"),
            built("The page Rules, the welcome window when a router is set up here, and the CLI"),
        ],
    },
    Feature {
        key: "apps.slack-workspaces",
        area: Area::Apps,
        title: "Open Slack links in the right workspace",
        reference: "Links to channels, messages, threads, people, files and canvases of Slack open in the desktop app, in the workspace of the link, when the app is signed in there. Links of other workspaces open in the browser. A rule, or the row of Slack on the page Apps, can name one workspace.",
        platforms: [
            built(
                "The list of the app. The edition of the App Store has it in a container, and Viareto reads that only with Full Disk Access",
            ),
            built("The list of the app, also of the edition of the Microsoft Store"),
            built("The list of the app, also of the editions from Snap and Flathub"),
        ],
    },
    Feature {
        key: "settings.diagnostics",
        area: Area::Settings,
        title: "Find out why links do not arrive",
        reference: "A page of the settings and viareto-cli doctor look at everything that a link needs on its way: the registration, the default browser, the running application, the settings, the browsers and their profiles, the rules, the picker and the source app. Each problem has a plain sentence and the way to put it right. A test link goes through the system and comes back without opening a browser.",
        platforms: everywhere(shared(55)),
    },
    Feature {
        key: "settings.several-computers",
        area: Area::Settings,
        title: "Keep the settings of several computers in step",
        reference: "The settings and the rules are in a folder that a tool of the user keeps in step, also between different systems. Changes on two computers are merged, and of two changes of one rule the later one counts and the other one is kept. A rule has a destination for each system. Links never wait for the folder.",
        platforms: everywhere(shared(57)),
    },
    Feature {
        key: "settings.managed",
        area: Area::Settings,
        title: "Apply rules that an organization manages",
        reference: "Rules and settings come from the place that the system has for policies. Managed rules come before those of the user, and a managed setting is locked and says who manages it. Other settings are only recommended. The organization can turn off scripts, automations, launch arguments, the expansion of links, the history and the shared folder. Without policies nothing of this is there.",
        platforms: [
            built("A configuration profile"),
            built("Group policies in the registry, with a template"),
            built("Files in /etc/viareto/policies"),
        ],
    },
    Feature {
        key: "settings.language",
        area: Area::Settings,
        title: "Choose the language of the application",
        reference: "Viareto uses the first language it has from the system's list, with English as a fallback. General also offers English and Russian by name. A change applies to the menu and the windows as soon as the choice is saved.",
        platforms: [
            built("The preferred languages of the application on macOS"),
            built("The preferred interface languages of the Windows user"),
            built("The language list and the locale for messages"),
        ],
    },
];

pub const FEATURES: &[Feature] = &[
    Feature {
        key: "routing.default-browser",
        area: Area::Routing,
        title: "Receive every link as the default browser",
        reference: "Registers as the system default browser and forwards every link. Shows a warning with a button while it is not the default.",
        platforms: [
            built("Launch Services handler for http and https; macOS asks the user to confirm"),
            built("Registered browser in Default apps; the user chooses it in Settings"),
            built("Desktop entry for the http and https scheme handlers, set with xdg-settings"),
        ],
    },
    Feature {
        key: "routing.primary-browser",
        area: Area::Routing,
        title: "Open links in a primary browser",
        reference: "A primary browser receives the links that no rule handles. It can be a browser, a profile, a private window or the prompt.",
        platforms: everywhere(shared(18)),
    },
    Feature {
        key: "routing.alternative-browser",
        area: Area::Routing,
        title: "Open links in an alternative browser while a key is held",
        reference: "An alternative browser receives the link while a modifier key is held during the click. The key is Fn by default and can be changed. The alternative is the prompt by default.",
        platforms: everywhere(each(
            18,
            "Key state of the session when the link arrives, because the event of a link carries no keys; Fn by default",
            "Key state when the link arrives; Windows reports no Fn key, so another key is the default",
            "Key state from X11. A Wayland compositor tells it only to the window that has the keyboard, so the link takes the usual way there",
        )),
    },
    Feature {
        key: "routing.fallback",
        area: Area::Routing,
        title: "Open the link somewhere when its target fails",
        reference: "When a profile, an app or a shortcut target cannot be used, the link opens in the default browser and a message says why.",
        platforms: everywhere(shared(12)),
    },
    Feature {
        key: "routing.several-links",
        area: Area::Routing,
        title: "Take several links in one request",
        reference: "The services, the share extension, the URL scheme and the automation actions accept several links at once.",
        platforms: everywhere(shared(8)),
    },
    Feature {
        key: "routing.loop-guard",
        area: Area::Routing,
        title: "Never loop a link",
        reference: "A link that an app hands over is not sent back to the same app, and the router never opens a link in itself.",
        platforms: everywhere(shared(8)),
    },
    Feature {
        key: "routing.web-files",
        area: Area::Routing,
        title: "Route local web pages like links",
        reference: "Registers for HTML and XHTML documents and for file links, and forwards them like web links.",
        platforms: [
            built("Document types for HTML and XHTML"),
            built("File associations for .htm, .html, .shtml, .xht and .xhtml"),
            built("The HTML and XHTML media types in the desktop entry"),
        ],
    },
    Feature {
        key: "picker.prompt",
        area: Area::Picker,
        title: "Ask with a picker of browsers",
        reference: "A horizontal row of the shown browsers appears for a link when the primary or the alternative browser is the prompt, when a rule asks for it, or when a command forces it.",
        platforms: everywhere(each(
            15,
            "Floating panel with a corner at the pointer",
            "Topmost popup window at the pointer",
            "Window at the pointer on X11; a layer-shell surface at the pointer on Wayland, or in the middle where the compositor does not tell the place; on GNOME a normal window in the middle",
        )),
    },
    Feature {
        key: "picker.keyboard",
        area: Area::Picker,
        title: "Choose from the keyboard",
        reference: "A number key chooses a browser by position and a letter chooses the browser it is assigned to. Arrow keys or Control+Tab move, Return or Space choose, Escape cancels.",
        platforms: everywhere(shared(15)),
    },
    Feature {
        key: "picker.link-actions",
        area: Area::Picker,
        title: "Copy, share or redirect the link from the picker",
        reference: "A modifier key shows copy and share buttons, and a shortcut copies the link. The context menu of a browser opens the link in a new window or a private window.",
        platforms: everywhere(each(
            15,
            "Copy and the system share menu",
            "Copy and the Windows share dialog",
            "Copy; the desktops have no share menu",
        )),
    },
    Feature {
        key: "picker.background-key",
        area: Area::Picker,
        title: "Open in the background from the picker",
        reference: "Holding a modifier key while choosing opens the link without bringing the browser to the front.",
        platforms: everywhere(shared(15)),
    },
    Feature {
        key: "picker.create-rule",
        area: Area::Picker,
        title: "Make a rule from a choice",
        reference: "A modified click or the context menu of a browser creates a rule that always opens the link's domain there, and says so when the rule exists already.",
        platforms: everywhere(shared(15)),
    },
    Feature {
        key: "picker.appearance",
        area: Area::Picker,
        title: "Adjust what the picker shows",
        reference: "Options set the icon size and show or hide browser names, the link itself and profile badges. Another option lists only browsers that are running.",
        platforms: everywhere(shared(15)),
    },
    Feature {
        key: "picker.skip-when-locked",
        area: Area::Picker,
        title: "Skip the picker while the screen is locked",
        reference: "An option opens the link in the default browser instead of asking while the screen is locked.",
        platforms: everywhere(each(
            15,
            "The state of the login session, read when the link arrives",
            "Session change notifications",
            "The login manager's lock signal on D-Bus",
        )),
    },
    Feature {
        key: "browsers.discover",
        area: Area::Browsers,
        title: "Find installed browsers",
        reference: "Finds installed browsers without a manual list and identifies each by its application identifier, release channels included.",
        platforms: [
            built("Launch Services: apps that handle https"),
            built("Browsers registered with Windows, those from packages included"),
            built("Desktop entries that handle https, with Flatpak and Snap exports"),
        ],
    },
    Feature {
        key: "browsers.shown-list",
        area: Area::Browsers,
        title: "Choose and order the browsers on offer",
        reference: "The user chooses which browsers, profiles and private targets appear in the prompt and the menu, orders them and can give each a letter.",
        platforms: everywhere(shared(17)),
    },
    Feature {
        key: "browsers.profiles",
        area: Area::Browsers,
        title: "Use a browser profile as a destination",
        reference: "Profiles of Chromium-family browsers and new-style profiles of Firefox-family browsers appear as browsers of their own, with their pictures. A missing profile falls back to the browser without one.",
        platforms: everywhere(each(
            21,
            "Profile data in Application Support; a sandboxed build needs the user's grant for the folder, and a script of the user for browsers other than Chrome, Chromium, Brave and Vivaldi",
            "Profile data under the user's local application data",
            "Profile data under the configuration folder, with Flatpak and Snap locations",
        )),
    },
    Feature {
        key: "browsers.private",
        area: Area::Browsers,
        title: "Use a private window as a destination",
        reference: "A private window of a Chromium- or Firefox-family browser is a destination of its own. It takes no profile and no new-window option.",
        platforms: everywhere(shared(22)),
    },
    Feature {
        key: "browsers.new-window",
        area: Area::Browsers,
        title: "Force a new window",
        reference: "A rule or the prompt can make Chromium- and Firefox-family browsers open the link in a new window instead of a tab.",
        platforms: everywhere(shared(22)),
    },
    Feature {
        key: "browsers.background",
        area: Area::Browsers,
        title: "Open a link without bringing the browser forward",
        reference: "A rule, the prompt and the automation actions can open a link in the background. Chromium-family browsers ignore it.",
        platforms: everywhere(each(
            12,
            "Launch without activation",
            "Best effort: Windows lets a started program take the foreground",
            "Best effort: the compositor decides which window gets focus",
        )),
    },
    Feature {
        key: "browsers.launch-only",
        area: Area::Browsers,
        title: "Start a browser or profile without a link",
        reference: "The menu, the automation actions and the URL scheme can bring a browser forward or start it without a new tab, or open an empty private window.",
        platforms: everywhere(shared(12)),
    },
    Feature {
        key: "browsers.web-apps",
        area: Area::Browsers,
        title: "Use an installed web app as a destination",
        reference: "Installed web apps of Chromium browsers and Dock web apps can be rule targets, with a warning that they only take links of their own site.",
        platforms: [
            built(
                "The web app's application bundle. One of a Chromium browser gets its links through the browser",
            ),
            built("The entry of the installed web app in the start menu"),
            built("The desktop entry of the installed web app"),
        ],
    },
    Feature {
        key: "rules.match-domain",
        area: Area::Rules,
        title: "Match a domain with its subdomains",
        reference: "A rule matches a domain with any or no subdomain. One rule can list several domains.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.match-hostname",
        area: Area::Rules,
        title: "Match an exact hostname",
        reference: "A rule matches the exact hostname and no other subdomain. One rule can list several hostnames.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.match-prefix",
        area: Area::Rules,
        title: "Match the beginning of a link",
        reference: "A rule matches the start of the link, compared without the scheme and a leading www.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.match-contains",
        area: Area::Rules,
        title: "Match text anywhere in a link",
        reference: "A rule matches text that occurs anywhere in the link.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.match-regex",
        area: Area::Rules,
        title: "Match a regular expression",
        reference: "A rule matches a regular expression against the link without its scheme. An invalid expression is reported in the editor.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.source-apps",
        area: Area::Rules,
        title: "Match the app a click came from",
        reference: "A rule can require that the click came from one of several apps. With link matchers in the same rule, both must match. Terminals and a few apps cannot be detected, and the editor says so.",
        platforms: everywhere(each(
            23,
            "The sender of the link's Apple event or the program that started it; the app in front is a guess",
            "The program that started Viareto for the link; the app in front is a guess",
            "The caller on the session bus or the program that started Viareto; the active window on X11 and Plasma is a guess",
        )),
    },
    Feature {
        key: "rules.airdrop",
        area: Area::Rules,
        title: "Match links that arrive from a nearby device",
        reference: "A rule can apply only to links received through AirDrop. Link matchers are then optional.",
        platforms: [
            built("Links that the system's sharing service delivers"),
            unavailable(
                "Windows has no AirDrop, and links from Nearby Sharing carry no mark of their origin",
            ),
            unavailable(
                "No desktop service delivers links from nearby devices with a mark of their origin",
            ),
        ],
    },
    Feature {
        key: "rules.order",
        area: Area::Rules,
        title: "Apply rules in the user's order",
        reference: "Rules apply from top to bottom and the first match wins. Each rule runs before or after the built-in app rules.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.targets",
        area: Area::Rules,
        title: "Send a matched link to any destination",
        reference: "A rule opens a browser, a profile, a private window, any app, the prompt or a shortcut, with options for a new window and for the background.",
        platforms: everywhere(shared(10)),
    },
    Feature {
        key: "rules.editor",
        area: Area::Rules,
        title: "Edit rules in the settings",
        reference: "Rules are added, edited, duplicated, reordered, deleted and removed all at once. A sample link tests the matchers, and help text explains each matcher type.",
        platforms: everywhere(shared(20)),
    },
    Feature {
        key: "rules.import-export",
        area: Area::Rules,
        title: "Move rules between machines",
        reference: "Rules are exported to a file and imported from one.",
        platforms: everywhere(shared(20)),
    },
    Feature {
        key: "rules.transform-script",
        area: Area::Rules,
        title: "Rewrite the link of a matched rule",
        reference: "A rule can rewrite its link with a script after it matched. The script sees the link and the source app.",
        platforms: everywhere(shared(27)),
    },
    Feature {
        key: "rules.shortcut-target",
        area: Area::Rules,
        title: "Run an automation as a rule's destination",
        reference: "A rule can run a shortcut instead of opening a browser. The shortcut gets a context file with the link, the source app, the held keys and the rule.",
        platforms: [
            built("A shortcut of the Shortcuts app, through its command-line program"),
            built("A program or script that the user names"),
            built("A program or script that the user names"),
        ],
    },
    Feature {
        key: "apps.desktop-apps",
        area: Area::Apps,
        title: "Open web app links in the desktop app",
        reference: "Links to about thirty services for meetings, chat, design, projects, music and social networks open in the service's desktop app. Each service has a chooser: its app, a specific browser, or off.",
        platforms: [
            built("Apps found by the link scheme they declare"),
            built("Apps found by their registered link scheme"),
            built("Apps found by the link scheme in their desktop entry"),
        ],
    },
    Feature {
        key: "apps.alternatives",
        area: Area::Apps,
        title: "Send a service to an app of the user's choice",
        reference: "A service without an app of its own, or with several clients, can go to a chosen app or browser: a meeting service to a Chromium browser, video and social links to third-party clients.",
        platforms: everywhere(shared(24)),
    },
    Feature {
        key: "links.unwrap",
        area: Area::Links,
        title: "Unwrap redirect and link-protection wrappers",
        reference: "Resolves known redirect and link-protection wrappers to the link inside them, without a network request.",
        platforms: everywhere(shared(25)),
    },
    Feature {
        key: "links.expand",
        area: Area::Links,
        title: "Expand shortened links",
        reference: "Follows shortened links and redirect services to their destination, with a deadline per step, a built-in list of services and the user's own list. It can be turned off.",
        platforms: everywhere(shared(25)),
    },
    Feature {
        key: "links.tracking",
        area: Area::Links,
        title: "Remove tracking parameters",
        reference: "Removes more than 200 tracking parameters when a link opens, with special handling for a few sites. It is on by default.",
        platforms: everywhere(shared(26)),
    },
    Feature {
        key: "links.https",
        area: Area::Links,
        title: "Upgrade links to HTTPS",
        reference: "An option upgrades http links that no rule handles to https, except local addresses.",
        platforms: everywhere(shared(26)),
    },
    Feature {
        key: "links.global-script",
        area: Area::Links,
        title: "Rewrite every link with a script",
        reference: "A script can rewrite every link after cleanup and before the rules. When it fails or runs too long, routing continues with the link as it was.",
        platforms: everywhere(shared(27)),
    },
    Feature {
        key: "links.script-editor",
        area: Area::Links,
        title: "Test a script before using it",
        reference: "The script editor runs the script on a test link, shows console output, and can copy or open the result.",
        platforms: everywhere(shared(27)),
    },
    Feature {
        key: "clipboard.open",
        area: Area::Clipboard,
        title: "Open the link on the clipboard",
        reference: "A menu command opens the copied link. Two global shortcuts do it with the primary and with the alternative browser.",
        platforms: everywhere(shared(29)),
    },
    Feature {
        key: "clipboard.clean-links",
        area: Area::Clipboard,
        title: "Clean a link when it is copied",
        reference: "An option removes tracking parameters from a link when the user copies it.",
        platforms: everywhere(each(
            29,
            CLIPBOARD_MACOS,
            CLIPBOARD_WINDOWS,
            CLIPBOARD_LINUX,
        )),
    },
    Feature {
        key: "clipboard.mailto",
        area: Area::Clipboard,
        title: "Copy an email address without its scheme",
        reference: "An option removes the leading mailto: from a copied email address.",
        platforms: everywhere(each(
            29,
            CLIPBOARD_MACOS,
            CLIPBOARD_WINDOWS,
            CLIPBOARD_LINUX,
        )),
    },
    Feature {
        key: "clipboard.music-links",
        area: Area::Clipboard,
        title: "Make a copied music link work for every service",
        reference: "An option converts copied song and album links of four music services to a link that opens in the recipient's own service.",
        platforms: everywhere(each(
            29,
            CLIPBOARD_MACOS,
            CLIPBOARD_WINDOWS,
            CLIPBOARD_LINUX,
        )),
    },
    Feature {
        key: "tray.item",
        area: Area::Tray,
        title: "Control routing from the menu bar or tray",
        reference: "A menu bar item lists the shown browsers to set the primary one, and opens the clipboard link, the history, the log and the settings.",
        platforms: everywhere(each(
            16,
            "Status item in the menu bar",
            "Notification area icon",
            "Status notifier item; on a desktop without a tray, a menu button in the settings",
        )),
    },
    Feature {
        key: "tray.launch-browsers",
        area: Area::Tray,
        title: "Start a browser from the menu",
        reference: "With a modifier key, a click or a number shortcut in the menu starts the browser or profile instead of selecting it.",
        platforms: everywhere(shared(16)),
    },
    Feature {
        key: "tray.icon-style",
        area: Area::Tray,
        title: "Choose the icon",
        reference: "The icon is one of several styles, or the icon of the current primary browser.",
        platforms: everywhere(shared(16)),
    },
    Feature {
        key: "tray.hide-icon",
        area: Area::Tray,
        title: "Hide the icon",
        reference: "The icon can be hidden. Starting the app again shows it for a few seconds.",
        platforms: [
            built("Starting Viareto again opens the settings, where the icon can be shown"),
            built(""),
            built(""),
        ],
    },
    Feature {
        key: "tray.menu-shortcut",
        area: Area::Tray,
        title: "Open the menu with a shortcut",
        reference: "A global shortcut opens the menu.",
        platforms: [
            built("System hot keys"),
            built("System hot keys"),
            built(
                "A GTK popover or a Qt Quick menu with the same commands as the panel. At the pointer on X11. The compositor chooses the position on Wayland",
            ),
        ],
    },
    Feature {
        key: "history.recent",
        area: Area::History,
        title: "Keep a history of opened links",
        reference: "An option keeps the last 100 opened links with their source app in a history window.",
        platforms: everywhere(shared(28)),
    },
    Feature {
        key: "history.log",
        area: Area::History,
        title: "Show why a link went where it went",
        reference: "A log window shows each step for a link while it is open: received, expanded, cleaned, transformed, matched rule, prompt, opened, and errors.",
        platforms: everywhere(shared(28)),
    },
    Feature {
        key: "integration.launch-at-login",
        area: Area::Integration,
        title: "Start at login",
        reference: "An option starts the app at login, so links are routed without a delay.",
        platforms: everywhere(each(
            31,
            "Login item service",
            "Startup entry of the user",
            "XDG autostart entry, which the desktop's portal writes for a sandbox",
        )),
    },
    Feature {
        key: "integration.handoff",
        area: Area::Integration,
        title: "Take a page handed over from another device",
        reference: "A page handed over from an iPhone, iPad or another Mac opens through the router.",
        platforms: [
            built("Web browsing user activity"),
            unavailable("Handoff exists only between Apple devices"),
            unavailable("Handoff exists only between Apple devices"),
        ],
    },
    Feature {
        key: "integration.share",
        area: Area::Integration,
        title: "Send a link from another app's share menu",
        reference: "A share extension sends links from any app's share menu to the router.",
        platforms: [
            built("Share extension, which the user turns on in System Settings"),
            planned(
                "The development MSIX has a receiver. The store identity and trials from two apps are pending. The MSI and archive have no share target",
                179,
            ),
            built("A share plugin on KDE Plasma; other desktops have no share menu"),
        ],
    },
    Feature {
        key: "integration.services",
        area: Area::Integration,
        title: "Open the links in selected text",
        reference: "Two system services open the links in selected text: directly, and with the prompt.",
        platforms: [
            built("Services menu entries"),
            unavailable("Windows has no system menu that hands selected text to another app"),
            unavailable("No desktop has a system menu that hands selected text to another app"),
        ],
    },
    Feature {
        key: "integration.browser-extension",
        area: Area::Integration,
        title: "Send a page or link from inside a browser",
        reference: "A toolbar button and context menu items in a browser extension send the current page or a link to the router. An option forces the prompt for them.",
        platforms: each(
            34,
            "Extensions for Safari and for Chromium and Firefox browsers",
            "Extensions for Chromium and Firefox browsers",
            "Extensions for Chromium and Firefox browsers",
        ),
    },
    Feature {
        key: "integration.url-scheme",
        area: Area::Integration,
        title: "Take commands through a URL scheme",
        reference: "A URL scheme opens one or more links, optionally with the prompt, in a given app, a profile or a private window, and can start the default browser.",
        platforms: [
            built("Scheme in the application's property list"),
            built("Protocol registration"),
            built("Scheme handler in the desktop entry"),
        ],
    },
    Feature {
        key: "integration.focus-filter",
        area: Area::Integration,
        title: "Change the primary browser with a focus mode",
        reference: "A Focus filter sets the primary browser while a Focus is active and restores the previous one afterwards.",
        platforms: [
            built("Focus filter, from macOS 13 on"),
            unavailable(
                "Windows runs nothing of an app when a focus session begins. A mode can follow the session instead",
            ),
            unavailable("No desktop has a focus mode that apps can join"),
        ],
    },
    Feature {
        key: "automation.shortcuts",
        area: Area::Automation,
        title: "Offer actions to the system's automation app",
        reference: "Shortcuts actions open links in a chosen browser, get and set the primary and the alternative browser, start a browser or a profile, remove tracking parameters and read a rule's context file.",
        platforms: [
            built("Shortcuts actions through App Intents, from macOS 13 on"),
            unavailable(
                "Windows has no automation app that takes actions from other apps; the command-line program has the same operations",
            ),
            unavailable(
                "No desktop has an automation app that takes actions from other apps; the command-line program has the same operations",
            ),
        ],
    },
    Feature {
        key: "automation.command-line",
        area: Area::Automation,
        title: "Do the same from the command line",
        reference: "The primary and the alternative browser can be changed from the command line through the system's settings tool.",
        platforms: [built("viareto-cli"); 3],
    },
    Feature {
        key: "settings.window",
        area: Area::Settings,
        title: "Change everything in a native settings window",
        reference: "A settings window has panes for browsers, apps, rules, extras and advanced options.",
        platforms: everywhere(each(
            17,
            "AppKit settings window",
            "Windows settings window",
            "A libadwaita preferences window with GTK or a Kirigami window with the desktop style on Plasma",
        )),
    },
    Feature {
        key: "settings.store",
        area: Area::Settings,
        title: "Keep, back up and reset settings",
        reference: "Settings survive updates and a change of edition, can be exported and restored as a whole from the command line, and can be deleted with all data.",
        platforms: [built(""); 3],
    },
    Feature {
        key: "settings.shortcuts",
        area: Area::Settings,
        title: "Record global shortcuts",
        reference: "Global shortcuts are recorded in the settings. A shortcut the system already uses is refused with the reason.",
        platforms: [
            built("System hot keys with a native recorder"),
            built("System hot keys with a native recorder"),
            built(
                "X11: keys grabbed from the server, with a native recorder. Wayland: the desktop assigns the keys through the GlobalShortcuts portal, where it has one",
            ),
        ],
    },
    Feature {
        key: "settings.first-run",
        area: Area::Settings,
        title: "Guide the first run",
        reference: "A welcome window explains the app, offers start at login and asks to become the default browser.",
        platforms: everywhere(shared(19)),
    },
    Feature {
        key: "settings.support",
        area: Area::Settings,
        title: "Help with a support request",
        reference: "A feedback command and a debug report collect what support needs. Crash reports go to a crash reporting service.",
        platforms: [built(
            "Report in the settings and viareto-cli report. A crash is noted on the computer, and nothing is sent",
        ); 3],
    },
    Feature {
        key: "distribution.packages",
        area: Area::Distribution,
        title: "Install like any other app",
        reference: "Sold in the Mac App Store, with a trial as a direct download.",
        platforms: [
            planned(
                "Mac App Store package and separate universal disk image for Paddle. Neither channel has shipped",
                40,
            ),
            built("Installer for one user and an archive. The Microsoft Store edition is planned"),
            built("Free deb and rpm packages and portable archives for GTK and Plasma"),
        ],
    },
    Feature {
        key: "distribution.trial",
        area: Area::Distribution,
        title: "Try before buying",
        reference: "The trial has every feature and shows a reminder every 12 hours. Settings carry over to the paid version.",
        platforms: [
            planned(
                "Both Mac editions have a free mode, an optional 14-day trial and a one-time purchase. The download starts its trial locally and accepts a license key from a web purchase. Live purchases are unverified",
                47,
            ),
            planned(
                "Microsoft Store free mode, optional 14-day trial and one-time purchase",
                47,
            ),
            unavailable("Linux is free. There is no paid edition to try"),
        ],
    },
    Feature {
        key: "distribution.updates",
        area: Area::Distribution,
        title: "Stay up to date",
        reference: "The store version updates through the store. The trial does not update itself.",
        platforms: each(
            46,
            "Mac App Store updates. The direct edition has an updater that asks the user and checks signatures. No feed is public yet",
            "Microsoft Store updates. Updates for the installer depend on the distribution decision",
            "Package repositories and the update path for portable archives",
        ),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature::{self, Platform};

    #[test]
    fn the_ledger_is_valid() {
        assert_eq!(feature::problem(FEATURES), None);
    }

    #[test]
    fn what_goes_beyond_the_reference_is_listed_apart() {
        assert_eq!(feature::problem(BEYOND), None);
        for own in BEYOND {
            assert!(FEATURES.iter().all(|record| record.key != own.key));
            let is_somewhere = Platform::ALL.into_iter().any(|one| is_built(own.key, one));
            assert!(is_somewhere, "{}", own.key);
        }
    }

    #[test]
    fn nothing_is_claimed_as_built_before_it_is() {
        // Add a feature here together with the evidence in the pull request.
        let expected: &[(Platform, &[&str])] = &[
            (
                Platform::Macos,
                &[
                    "routing.default-browser",
                    "routing.primary-browser",
                    "routing.alternative-browser",
                    "routing.fallback",
                    "routing.several-links",
                    "routing.loop-guard",
                    "routing.web-files",
                    "picker.prompt",
                    "picker.keyboard",
                    "picker.link-actions",
                    "picker.background-key",
                    "picker.create-rule",
                    "picker.appearance",
                    "picker.skip-when-locked",
                    "browsers.discover",
                    "browsers.shown-list",
                    "browsers.profiles",
                    "browsers.private",
                    "browsers.new-window",
                    "browsers.background",
                    "browsers.launch-only",
                    "browsers.web-apps",
                    "rules.match-domain",
                    "rules.match-hostname",
                    "rules.match-prefix",
                    "rules.match-contains",
                    "rules.match-regex",
                    "rules.source-apps",
                    "rules.airdrop",
                    "rules.order",
                    "rules.targets",
                    "rules.editor",
                    "rules.import-export",
                    "rules.transform-script",
                    "rules.shortcut-target",
                    "apps.desktop-apps",
                    "apps.alternatives",
                    "links.unwrap",
                    "links.expand",
                    "links.tracking",
                    "links.https",
                    "links.global-script",
                    "links.script-editor",
                    "clipboard.open",
                    "clipboard.clean-links",
                    "clipboard.mailto",
                    "clipboard.music-links",
                    "tray.item",
                    "tray.launch-browsers",
                    "tray.icon-style",
                    "tray.hide-icon",
                    "tray.menu-shortcut",
                    "history.recent",
                    "history.log",
                    "integration.launch-at-login",
                    "integration.handoff",
                    "integration.share",
                    "integration.services",
                    "integration.url-scheme",
                    "integration.focus-filter",
                    "automation.shortcuts",
                    "automation.command-line",
                    "settings.window",
                    "settings.store",
                    "settings.shortcuts",
                    "settings.first-run",
                    "settings.support",
                ],
            ),
            (
                Platform::Windows,
                &[
                    "routing.default-browser",
                    "routing.primary-browser",
                    "routing.alternative-browser",
                    "routing.fallback",
                    "routing.several-links",
                    "routing.loop-guard",
                    "routing.web-files",
                    "picker.prompt",
                    "picker.keyboard",
                    "picker.link-actions",
                    "picker.background-key",
                    "picker.create-rule",
                    "picker.appearance",
                    "picker.skip-when-locked",
                    "browsers.discover",
                    "browsers.shown-list",
                    "browsers.profiles",
                    "browsers.private",
                    "browsers.new-window",
                    "browsers.background",
                    "browsers.launch-only",
                    "browsers.web-apps",
                    "rules.match-domain",
                    "rules.match-hostname",
                    "rules.match-prefix",
                    "rules.match-contains",
                    "rules.match-regex",
                    "rules.source-apps",
                    "rules.order",
                    "rules.targets",
                    "rules.editor",
                    "rules.import-export",
                    "rules.transform-script",
                    "rules.shortcut-target",
                    "apps.desktop-apps",
                    "apps.alternatives",
                    "links.unwrap",
                    "links.expand",
                    "links.tracking",
                    "links.https",
                    "links.global-script",
                    "links.script-editor",
                    "clipboard.open",
                    "clipboard.clean-links",
                    "clipboard.mailto",
                    "clipboard.music-links",
                    "tray.item",
                    "tray.launch-browsers",
                    "tray.icon-style",
                    "tray.hide-icon",
                    "tray.menu-shortcut",
                    "history.recent",
                    "history.log",
                    "integration.launch-at-login",
                    "integration.url-scheme",
                    "automation.command-line",
                    "settings.window",
                    "settings.store",
                    "settings.shortcuts",
                    "settings.first-run",
                    "settings.support",
                    "distribution.packages",
                ],
            ),
            (
                Platform::Linux,
                &[
                    "routing.default-browser",
                    "routing.primary-browser",
                    "routing.alternative-browser",
                    "routing.fallback",
                    "routing.several-links",
                    "routing.loop-guard",
                    "routing.web-files",
                    "picker.prompt",
                    "picker.keyboard",
                    "picker.link-actions",
                    "picker.background-key",
                    "picker.create-rule",
                    "picker.appearance",
                    "picker.skip-when-locked",
                    "browsers.discover",
                    "browsers.shown-list",
                    "browsers.profiles",
                    "browsers.private",
                    "browsers.new-window",
                    "browsers.background",
                    "browsers.launch-only",
                    "browsers.web-apps",
                    "rules.match-domain",
                    "rules.match-hostname",
                    "rules.match-prefix",
                    "rules.match-contains",
                    "rules.match-regex",
                    "rules.source-apps",
                    "rules.order",
                    "rules.targets",
                    "rules.editor",
                    "rules.import-export",
                    "rules.transform-script",
                    "rules.shortcut-target",
                    "apps.desktop-apps",
                    "apps.alternatives",
                    "links.unwrap",
                    "links.expand",
                    "links.tracking",
                    "links.https",
                    "links.global-script",
                    "links.script-editor",
                    "clipboard.open",
                    "clipboard.clean-links",
                    "clipboard.mailto",
                    "clipboard.music-links",
                    "tray.item",
                    "tray.launch-browsers",
                    "tray.icon-style",
                    "tray.hide-icon",
                    "tray.menu-shortcut",
                    "history.recent",
                    "history.log",
                    "integration.launch-at-login",
                    "integration.share",
                    "integration.url-scheme",
                    "automation.command-line",
                    "settings.window",
                    "settings.store",
                    "settings.shortcuts",
                    "settings.first-run",
                    "settings.support",
                    "distribution.packages",
                ],
            ),
        ];
        for (platform, keys) in expected {
            let claimed: Vec<&str> = FEATURES
                .iter()
                .filter(|record| record.support(*platform).key() == "implemented")
                .map(|record| record.key)
                .collect();
            assert_eq!(claimed, *keys, "{platform:?}");
        }
    }

    #[test]
    fn only_the_store_editions_have_a_purchase_to_plan_for() {
        let trial = FEATURES
            .iter()
            .find(|feature| feature.key == "distribution.trial")
            .unwrap();
        for platform in [Platform::Macos, Platform::Windows] {
            let purchase = trial.support(platform);
            assert_eq!(purchase.issue(), Some(47));
            assert!(purchase.note().contains("optional 14-day trial"));
            assert!(purchase.note().contains("one-time purchase"));
        }
        let linux = trial.support(Platform::Linux);
        assert!(matches!(linux, Support::Unavailable { .. }));
        assert_eq!(linux.issue(), None);
        assert!(linux.note().contains("free"));
    }

    #[test]
    fn macos_has_every_reference_feature() {
        assert_eq!(feature::totals(FEATURES, Platform::Macos).unavailable, 0);
    }
}

// The browsers, profiles and private windows that an action offers. The
// application has the list and its order.
//
// A field for a browser holds text, not an entity. When no developer has signed
// the extension, macOS 26 does not look its entities up. The field is then empty
// when the action runs, and Shortcuts asks the user again.

import AppIntents
import Foundation

/// A place for links, as an action returns it.
@available(macOS 13, *)
struct Browser: TransientAppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Browser"
    static let picker = Browser(
        identifier: "picker", name: String(localized: "Ask with the picker"))
    private static let inPrivate = "private:"

    @Property(title: "Name")
    var name: String

    /// Stays the same while the browser and its profile are there: the bundle
    /// identifier, with the profile after a slash or with a mark for a private
    /// window. No bundle identifier has a slash or a colon.
    @Property(title: "Identifier")
    var identifier: String

    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(name)")
    }

    init() {
        name = ""
        identifier = ""
    }

    init(identifier: String, name: String) {
        self.init()
        self.identifier = identifier
        self.name = name
    }

    /// Returns nothing for a destination that no action can name.
    init?(_ target: Target, name: String) {
        switch (target.type, target.browser, target.app) {
        case ("browser", let browser?, _):
            let identifier = target.profile.map { "\(browser)/\($0)" } ?? browser
            self.init(identifier: identifier, name: name)
        case ("private", _, let app?):
            self.init(identifier: Self.inPrivate + app, name: name)
        case ("prompt", _, _):
            self = Self.picker
        default:
            return nil
        }
    }

    /// The one that a field names: by its identifier, as the list gives it, or
    /// by its name, as the result of another action turns into text.
    static func named(_ text: String) async throws -> Browser {
        let (shown, hidden) = try await Browsers.all()
        return named(text, shown: shown, hidden: hidden)
    }

    static func named(_ text: String, shown: [Browser], hidden: [Browser]) -> Browser {
        let all = shown + [picker] + hidden
        if let match = all.first(where: { $0.identifier == text })
            ?? all.first(where: { $0.name.caseInsensitiveCompare(text) == .orderedSame })
        {
            return match
        }
        // A shortcut may still pass the original English result as text.
        if text.caseInsensitiveCompare("Ask with the picker") == .orderedSame { return picker }
        // The application says what is wrong with it.
        return Browser(identifier: text, name: text)
    }

    /// The options of `viareto-cli` that name it.
    var options: [String] {
        if identifier == Self.picker.identifier { return ["--prompt"] }
        if identifier.hasPrefix(Self.inPrivate) {
            return ["--app", String(identifier.dropFirst(Self.inPrivate.count)), "--private"]
        }
        let parts = identifier.split(separator: "/", maxSplits: 1).map(String.init)
        guard let app = parts.first else { return [] }
        return ["--app", app] + (parts.count > 1 ? ["--profile", parts[1]] : [])
    }
}

/// A destination as in the settings.
@available(macOS 13, *)
struct Target: Decodable {
    let type: String
    let browser: String?
    let app: String?
    let profile: String?
}

@available(macOS 13, *)
enum Browsers {
    private static let names = "names"

    /// A saved choice from another edition can name a destination the
    /// sandbox cannot open. Keep it out of both sections of the list.
    static func choice(_ target: Target, name: String) -> Browser? {
        #if VIARETO_HOSTED
        if target.profile != nil || target.type == "private" { return nil }
        #endif
        return Browser(target, name: name)
    }

    /// The ones in the picker and the ones that the user has hidden from it.
    static func all() async throws -> (shown: [Browser], hidden: [Browser]) {
        struct Document: Decodable {
            struct Choice: Decodable {
                let name: String
                let target: Target
                let shown: Bool
            }

            let choices: [Choice]
        }
        let document: Document = try await Application.run(["browsers"])
        let of = { (shown: Bool) in
            document.choices.filter { $0.shown == shown }
                .compactMap { choice($0.target, name: $0.name) }
        }
        let (shown, hidden) = (of(true), of(false))
        let known = (shown + hidden + [Browser.picker]).map { ($0.identifier, $0.name) }
        UserDefaults.standard.set(
            Dictionary(known, uniquingKeysWith: { first, _ in first }), forKey: names)
        return (shown, hidden)
    }

    /// The name from the last look at the list. The settings of a Focus want
    /// it at once.
    static func name(of identifier: String) -> String {
        if identifier == Browser.picker.identifier { return Browser.picker.name }
        return UserDefaults.standard.dictionary(forKey: names)?[identifier] as? String ?? identifier
    }

    /// The options of a field, with the order of the picker.
    static func options(besides last: [Browser]) async throws -> IntentItemCollection<String> {
        let (shown, hidden) = try await all()
        let first = IntentItemSection(items: (shown + last).map(item))
        let second = IntentItemSection<String>("Hidden in the Picker") {
            for browser in hidden { item(browser) }
        }
        return IntentItemCollection(sections: hidden.isEmpty ? [first] : [first, second])
    }

    private static func item(_ browser: Browser) -> IntentItem<String> {
        IntentItem(browser.identifier, title: "\(browser.name)")
    }
}

/// The places for a link.
@available(macOS 13, *)
struct Places: DynamicOptionsProvider {
    func results() async throws -> IntentItemCollection<String> {
        try await Browsers.options(besides: [Browser.picker])
    }
}

/// The places that can start without a link.
@available(macOS 13, *)
struct Startable: DynamicOptionsProvider {
    func results() async throws -> IntentItemCollection<String> {
        try await Browsers.options(besides: [])
    }
}

/// One of the two browsers that the user chooses in the menu.
@available(macOS 13, *)
enum Which: String {
    case primary, alternative

    func get() async throws -> Browser {
        struct Document: Decodable {
            let target: Target?
            let name: String?
        }
        let document: Document = try await Application.run([rawValue])
        guard let target = document.target else {
            switch self {
            case .primary: throw Problem("No primary browser is chosen yet.")
            case .alternative: throw Problem("No alternative browser is chosen yet.")
            }
        }
        guard let browser = Browser(target, name: document.name ?? "") else {
            switch self {
            case .primary:
                throw Problem("The primary browser is none that an action can name.")
            case .alternative:
                throw Problem("The alternative browser is none that an action can name.")
            }
        }
        return browser
    }

    func set(_ browser: String) async throws {
        try await Application.run([rawValue, "set"] + Browser.named(browser).options)
    }
}

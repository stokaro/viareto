// The browsers, profiles and private windows that an action offers. The
// application has the list and its order.

import AppIntents
import Foundation

struct Browser: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Browser"
    static let defaultQuery = Browsers()
    static let picker = Browser(id: "picker", name: "Ask with the picker")
    private static let inPrivate = "private:"

    /// Stays the same while the browser and its profile are there: the bundle
    /// identifier, with the profile after a slash or with a mark for a private
    /// window. No bundle identifier has a slash or a colon.
    let id: String

    @Property(title: "Name")
    var name: String

    @Property(title: "Identifier")
    var identifier: String

    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(name)")
    }

    init(id: String, name: String) {
        self.id = id
        self.identifier = id
        self.name = name
    }

    /// Returns nothing for a destination that no action can name.
    init?(_ target: Target, name: String) {
        switch (target.type, target.browser, target.app) {
        case ("browser", let browser?, _):
            self.init(id: target.profile.map { "\(browser)/\($0)" } ?? browser, name: name)
        case ("private", _, let app?):
            self.init(id: Self.inPrivate + app, name: name)
        case ("prompt", _, _):
            self = Self.picker
        default:
            return nil
        }
    }

    /// The options of `viareto-cli` that name it.
    var options: [String] {
        if id == Self.picker.id { return ["--prompt"] }
        if id.hasPrefix(Self.inPrivate) {
            return ["--app", String(id.dropFirst(Self.inPrivate.count)), "--private"]
        }
        let parts = id.split(separator: "/", maxSplits: 1).map(String.init)
        return ["--app", parts[0]] + (parts.count > 1 ? ["--profile", parts[1]] : [])
    }
}

/// A destination as in the settings.
struct Target: Decodable {
    let type: String
    let browser: String?
    let app: String?
    let profile: String?
}

struct Browsers: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [Browser] {
        try await Self.all(shownOnly: false).filter { identifiers.contains($0.id) }
    }

    func entities(matching text: String) async throws -> [Browser] {
        try await Self.all(shownOnly: false).filter { $0.name.localizedCaseInsensitiveContains(text) }
    }

    func suggestedEntities() async throws -> [Browser] {
        try await Self.all(shownOnly: true)
    }

    static func all(shownOnly: Bool) async throws -> [Browser] {
        struct Document: Decodable {
            struct Choice: Decodable {
                let name: String
                let target: Target
                let shown: Bool
            }

            let choices: [Choice]
        }
        let document: Document = try await Application.run(["browsers"])
        let choices = document.choices.filter { $0.shown || !shownOnly }
        return choices.compactMap { Browser($0.target, name: $0.name) } + [Browser.picker]
    }
}

/// The places that can start without a link.
struct Startable: DynamicOptionsProvider {
    func results() async throws -> [Browser] {
        try await Browsers.all(shownOnly: true).filter { $0.id != Browser.picker.id }
    }
}

/// One of the two browsers that the user chooses in the menu.
enum Which: String {
    case primary, alternative

    func get() async throws -> Browser {
        struct Document: Decodable {
            let target: Target?
            let name: String?
        }
        let document: Document = try await Application.run([rawValue])
        guard let target = document.target else {
            throw Problem(text: "No \(rawValue) browser is chosen yet.")
        }
        guard let browser = Browser(target, name: document.name ?? "") else {
            throw Problem(text: "The \(rawValue) browser is none that an action can name.")
        }
        return browser
    }

    func set(_ browser: Browser) async throws {
        try await Application.run([rawValue, "set"] + browser.options)
    }
}

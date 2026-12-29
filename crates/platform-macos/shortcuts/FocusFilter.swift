// The filter in the settings of a Focus.

import AppIntents

/// macOS runs this when the Focus begins, with what the user has chosen, and
/// when it ends, without anything.
@available(macOS 13, *)
struct PrimaryBrowserInFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Change the Primary Browser or the Mode"
    static let description = IntentDescription(
        "While the Focus is on, links that no rule handles open in this browser, or Viareto is in this mode. Afterwards the browser and the mode from before are back."
    )

    @Parameter(title: "Primary Browser", optionsProvider: Places())
    var browser: String?

    @Parameter(title: "Mode", optionsProvider: Modes())
    var mode: String?

    var displayRepresentation: DisplayRepresentation {
        let names = [browser.map(Browsers.name), mode.map(Modes.name)].compactMap { $0 }
        switch (browser, mode) {
        case (nil, nil): return DisplayRepresentation(title: "Primary Browser or Mode")
        case (_, nil):
            return DisplayRepresentation(title: "Primary Browser", subtitle: "\(names[0])")
        case (nil, _): return DisplayRepresentation(title: "Mode", subtitle: "\(names[0])")
        default:
            return DisplayRepresentation(
                title: "Primary Browser and Mode", subtitle: "\(names.joined(separator: ", "))")
        }
    }

    func perform() async throws -> some IntentResult {
        var options: [String] = []
        if let browser { options += try await Browser.named(browser).options }
        if let mode { options += ["--mode", mode] }
        if options.isEmpty {
            try await Application.run(["focus", "end"])
        } else {
            try await Application.run(["focus", "begin"] + options)
        }
        return .result()
    }
}

/// The modes of the user. Without one there is nothing to choose.
@available(macOS 13, *)
struct Modes: DynamicOptionsProvider {
    private static let names = "modes"

    func results() async throws -> IntentItemCollection<String> {
        struct Document: Decodable {
            struct Mode: Decodable {
                let id: String
                let name: String
            }

            let modes: [Mode]
        }
        let document: Document = try await Application.run(["mode", "list"])
        let modes = document.modes.count > 1 ? document.modes : []
        UserDefaults.standard.set(
            Dictionary(modes.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first }),
            forKey: Self.names)
        let items = modes.map { IntentItem($0.id, title: "\($0.name)") }
        return IntentItemCollection(sections: [IntentItemSection(items: items)])
    }

    /// The name from the last look at the list, as for a browser.
    static func name(of identifier: String) -> String {
        UserDefaults.standard.dictionary(forKey: names)?[identifier] as? String ?? identifier
    }
}

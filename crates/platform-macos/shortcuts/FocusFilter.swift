// The filter in the settings of a Focus.

import AppIntents

/// macOS runs this when the Focus begins, with the browser of the user, and
/// when it ends, without one.
struct PrimaryBrowserInFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Change the Primary Browser"
    static let description = IntentDescription(
        "Links that no rule handles open in this browser while the Focus is on. Afterwards the browser from before is back."
    )

    @Parameter(title: "Primary Browser", optionsProvider: Places())
    var browser: String?

    var displayRepresentation: DisplayRepresentation {
        guard let browser else { return DisplayRepresentation(title: "Primary Browser") }
        return DisplayRepresentation(title: "Primary Browser", subtitle: "\(Browsers.name(of: browser))")
    }

    func perform() async throws -> some IntentResult {
        if let browser {
            try await Application.run(["focus", "begin"] + Browser.named(browser).options)
        } else {
            try await Application.run(["focus", "end"])
        }
        return .result()
    }
}

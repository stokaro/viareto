// The actions in the Shortcuts app. Each one is a call of the command that its
// `perform` names; nothing is decided here.

import AppIntents
import Foundation

/// Shortcuts hands a list from another action over as one text with a link on
/// each line. In a field for links it would make a single link of the list, with
/// `%0A` in the middle, and a real link can have that too.
func lines(_ texts: [String]) -> [String] {
    texts.flatMap { $0.components(separatedBy: .newlines) }
        .map { $0.trimmingCharacters(in: .whitespaces) }
        .filter { !$0.isEmpty }
}

@available(macOS 13, *)
struct OpenLinks: AppIntent {
    static let title: LocalizedStringResource = "Open Links in a Browser"
    #if VIARETO_HOSTED
    static let description = IntentDescription(
        "Opens links in the browser you choose without applying Viareto's rules.")
    #else
    static let description = IntentDescription(
        "Opens links in the browser, the profile or the private window that you choose. The rules of Viareto are not asked."
    )
    #endif

    @Parameter(title: "Links", inputConnectionBehavior: .connectToPreviousIntentResult)
    var links: [String]

    @Parameter(title: "Browser", optionsProvider: Places())
    var browser: String

    @Parameter(
        title: "In the Background",
        description: "Leaves the browser behind the current window.",
        default: false)
    var background: Bool

    static var parameterSummary: some ParameterSummary {
        Summary("Open \(\.$links) in \(\.$browser)") {
            \.$background
        }
    }

    func perform() async throws -> some IntentResult {
        let links = lines(links)
        guard !links.isEmpty else { throw Problem("There is no link to open.") }
        try await Application.run(
            ["open"] + Browser.named(browser).options + (background ? ["--background"] : []),
            operands: links)
        return .result()
    }
}

@available(macOS 13, *)
struct GetPrimaryBrowser: AppIntent {
    static let title: LocalizedStringResource = "Get the Primary Browser"
    static let description = IntentDescription(
        "Says where links open that no rule of Viareto handles.")

    func perform() async throws -> some IntentResult & ReturnsValue<Browser> {
        .result(value: try await Which.primary.get())
    }
}

@available(macOS 13, *)
struct SetPrimaryBrowser: AppIntent {
    static let title: LocalizedStringResource = "Change the Primary Browser"
    static let description = IntentDescription(
        "Chooses where links open that no rule of Viareto handles.")

    @Parameter(title: "Browser", optionsProvider: Places())
    var browser: String

    static var parameterSummary: some ParameterSummary {
        Summary("Make \(\.$browser) the primary browser")
    }

    func perform() async throws -> some IntentResult {
        try await Which.primary.set(browser)
        return .result()
    }
}

@available(macOS 13, *)
struct GetAlternativeBrowser: AppIntent {
    static let title: LocalizedStringResource = "Get the Alternative Browser"
    static let description = IntentDescription(
        "Says where links open while you hold the key for the alternative browser of Viareto.")

    func perform() async throws -> some IntentResult & ReturnsValue<Browser> {
        .result(value: try await Which.alternative.get())
    }
}

@available(macOS 13, *)
struct SetAlternativeBrowser: AppIntent {
    static let title: LocalizedStringResource = "Change the Alternative Browser"
    static let description = IntentDescription(
        "Chooses where links open while you hold the key for the alternative browser of Viareto.")

    @Parameter(title: "Browser", optionsProvider: Places())
    var browser: String

    static var parameterSummary: some ParameterSummary {
        Summary("Make \(\.$browser) the alternative browser")
    }

    func perform() async throws -> some IntentResult {
        try await Which.alternative.set(browser)
        return .result()
    }
}

@available(macOS 13, *)
struct StartPrimaryBrowser: AppIntent {
    static let title: LocalizedStringResource = "Start the Primary Browser"
    static let description = IntentDescription("Starts the primary browser without a link.")

    func perform() async throws -> some IntentResult {
        try await Application.run(["start"])
        return .result()
    }
}

@available(macOS 13, *)
struct StartAlternativeBrowser: AppIntent {
    static let title: LocalizedStringResource = "Start the Alternative Browser"
    static let description = IntentDescription("Starts the alternative browser without a link.")

    func perform() async throws -> some IntentResult {
        try await Application.run(["start", "--alternative"])
        return .result()
    }
}

@available(macOS 13, *)
struct StartBrowser: AppIntent {
    #if VIARETO_HOSTED
    static let title: LocalizedStringResource = "Start a Browser"
    static let description = IntentDescription(
        "Starts the browser you choose without opening a link.")
    #else
    static let title: LocalizedStringResource = "Start a Browser or a Profile"
    static let description = IntentDescription(
        "Starts a browser, one of its profiles or its private window without a link.")
    #endif

    @Parameter(title: "Browser", optionsProvider: Startable())
    var browser: String

    static var parameterSummary: some ParameterSummary {
        Summary("Start \(\.$browser)")
    }

    func perform() async throws -> some IntentResult {
        try await Application.run(["start"] + Browser.named(browser).options)
        return .result()
    }
}

@available(macOS 13, *)
struct CleanLinks: AppIntent {
    static let title: LocalizedStringResource = "Remove Tracking from Links"
    static let description = IntentDescription(
        "Takes the parameters out of links that only follow the reader. Other links stay as they are."
    )

    @Parameter(title: "Links", inputConnectionBehavior: .connectToPreviousIntentResult)
    var links: [String]

    static var parameterSummary: some ParameterSummary {
        Summary("Remove tracking from \(\.$links)")
    }

    func perform() async throws -> some IntentResult & ReturnsValue<[URL]> {
        struct Document: Decodable {
            struct Link: Decodable {
                let cleaned: URL
            }

            let links: [Link]
        }
        let links = lines(links)
        guard !links.isEmpty else { return .result(value: []) }
        let document: Document = try await Application.run(["clean"], operands: links)
        return .result(value: document.links.map(\.cleaned))
    }
}

@available(macOS 13, *)
struct ReadContext: AppIntent {
    static let title: LocalizedStringResource = "Read the File from a Rule"
    #if VIARETO_HOSTED
    static let description = IntentDescription(
        "Reads a link, its source app and other details from a file supplied to Shortcuts. Rules in this build cannot run shortcuts.")
    #else
    static let description = IntentDescription(
        "A shortcut that a rule of Viareto runs gets a file as its input. This action gives you the link in it, the app with the click, and what else is known."
    )
    #endif

    @Parameter(
        title: "File",
        supportedTypeIdentifiers: ["public.json", "public.data"],
        inputConnectionBehavior: .connectToPreviousIntentResult)
    var file: IntentFile

    static var parameterSummary: some ParameterSummary {
        Summary("Read \(\.$file) from a rule")
    }

    func perform() async throws -> some IntentResult & ReturnsValue<LinkContext> {
        let document: LinkContext.Document = try await Application.run(
            ["context"], operands: ["-"], input: String(decoding: file.data, as: UTF8.self))
        return .result(value: LinkContext(document))
    }
}

/// What a rule knows about a click.
@available(macOS 13, *)
struct LinkContext: TransientAppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Link from a Rule"

    @Property(title: "Link")
    var link: URL?

    @Property(title: "Link as It Arrived")
    var arrived: URL?

    @Property(title: "Date")
    var opened: Date?

    @Property(title: "Way")
    var channel: String

    @Property(title: "Source App")
    var app: String?

    @Property(title: "Identifier of the Source App")
    var appIdentifier: String?

    @Property(title: "Held Keys")
    var keys: [String]

    @Property(title: "Rule")
    var rule: String?

    @Property(title: "In the Background")
    var background: Bool

    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(link?.absoluteString ?? "")")
    }

    init() {
        channel = ""
        keys = []
        background = false
    }

    init(_ document: Document) {
        self.init()
        link = URL(string: document.link)
        arrived = URL(string: document.arrived)
        opened = Date(timeIntervalSince1970: document.opened / 1000)
        channel = document.channel
        app = document.source?.name
        appIdentifier = document.source?.id
        keys = document.keys ?? []
        rule = document.rule?.name
        background = document.background
    }

    /// The file, as `docs/automation.md` describes it.
    struct Document: Decodable {
        struct App: Decodable {
            let id: String
            let name: String
        }

        struct Rule: Decodable {
            let name: String
        }

        let link: String
        let arrived: String
        let opened: Double
        let channel: String
        let source: App?
        let keys: [String]?
        let rule: Rule?
        let background: Bool
    }
}

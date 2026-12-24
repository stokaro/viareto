import AppIntents
import AppKit
import ExtensionFoundation
import Foundation

func log(_ text: String) {
    NSLog("viareto-shortcuts: %@", text)
}

/// Sends one line to a socket and returns the answer.
func ask(_ path: String, _ message: String) throws -> String {
    let handle = socket(AF_UNIX, SOCK_STREAM, 0)
    defer { close(handle) }
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    withUnsafeMutableBytes(of: &address.sun_path) { place in
        place.copyBytes(from: Array(path.utf8).prefix(place.count - 1))
    }
    let length = socklen_t(MemoryLayout<sockaddr_un>.size)
    let result = withUnsafePointer(to: &address) {
        $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(handle, $0, length) }
    }
    guard result == 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
    _ = message.withCString { write(handle, $0, strlen($0)) }
    var buffer = [UInt8](repeating: 0, count: 65536)
    let count = read(handle, &buffer, buffer.count)
    return String(decoding: buffer.prefix(max(count, 0)), as: UTF8.self)
}

struct Browser: AppEntity {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Browser"
    static let defaultQuery = BrowserQuery()
    let id: String
    @Property(title: "Name") var name: String
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(name)") }
    init(id: String, name: String) { self.id = id; self.name = name }
}

struct BrowserQuery: EntityQuery {
    func entities(for identifiers: [String]) async throws -> [Browser] {
        identifiers.map { Browser(id: $0, name: $0) }
    }
    func suggestedEntities() async throws -> [Browser] {
        [Browser(id: "com.apple.Safari", name: "Safari"), Browser(id: "com.google.Chrome", name: "Google Chrome")]
    }
}

struct GetPrimary: AppIntent {
    static let title: LocalizedStringResource = "Get the Primary Browser"
    static let description = IntentDescription("Returns the browser in which links without a rule open.")
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        var home = String(cString: getpwuid(getuid()).pointee.pw_dir)
        home += "/Library/Application Support/Viareto/run/try.sock"
        do {
            let answer = try ask(home, "hello\n")
            log("answer \(answer)")
            return .result(value: answer)
        } catch {
            log("failed \(error)")
            let app = Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            let how = NSWorkspace.OpenConfiguration()
            how.activates = false
            do { _ = try await NSWorkspace.shared.openApplication(at: app, configuration: how); log("started \(app.path)") } catch { log("no start \(error)") }
            return .result(value: "failed \(error)")
        }
    }
}

struct OpenLinks: AppIntent {
    static let title: LocalizedStringResource = "Open Links"
    static let description = IntentDescription("Opens links in a browser of your choice.")
    @Parameter(title: "Links") var links: [URL]
    @Parameter(title: "Browser") var browser: Browser
    @Parameter(title: "In the Background", default: false) var background: Bool
    static var parameterSummary: some ParameterSummary {
        Summary("Open \(\.$links) in \(\.$browser)") { \.$background }
    }
    func perform() async throws -> some IntentResult {
        log("open \(links) in \(browser.id) \(background)")
        return .result()
    }
}

struct PrimaryDuringFocus: SetFocusFilterIntent {
    static let title: LocalizedStringResource = "Set the Primary Browser"
    static let description = IntentDescription("Links without a rule open in this browser during the Focus.")
    @Parameter(title: "Primary Browser") var browser: Browser?
    var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "Primary Browser", subtitle: "\(browser?.name ?? "Not changed")")
    }
    func perform() async throws -> some IntentResult {
        log("focus \(browser?.id ?? "nothing")")
        return .result()
    }
}

@main
struct Shortcuts: AppIntentsExtension {}

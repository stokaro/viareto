// The way to the application.
//
// Both hosts send commands to the resident, which starts viareto-cli.
// Only the ordinary extension has to start Viareto. In the sandboxed
// edition the system has already started the application to run the action.
// The handshake and the socket path follow crates/system/src/handover.rs.

import AppKit
import AppIntents
import Foundation

/// What Shortcuts shows when an action fails.
@available(macOS 13, *)
struct Problem: Error, CustomLocalizedStringResourceConvertible {
    let localizedStringResource: LocalizedStringResource

    init(_ text: LocalizedStringResource) {
        localizedStringResource = text
    }
}

@available(macOS 13, *)
enum Application {
    /// Runs a command and returns its JSON document.
    static func run<Document: Decodable>(
        _ command: [String], operands: [String] = [], input: String = ""
    ) async throws -> Document {
        let arguments = command + ["--json"] + (operands.isEmpty ? [] : ["--"] + operands)
        let message = try JSONEncoder().encode(Call(command: arguments, input: input))
        let answer = try await answer(to: message)
        guard answer.status == 0 else {
            if answer.problem.isEmpty { throw Problem("Viareto could not do it.") }
            // The CLI response is a diagnostic, never a localization key.
            throw Problem("\(answer.problem)")
        }
        return try JSONDecoder().decode(Document.self, from: Data(answer.output.utf8))
    }

    /// For a command whose document has nothing that the action needs.
    static func run(_ command: [String], operands: [String] = []) async throws {
        let _: Nothing = try await run(command, operands: operands)
    }

    private static func answer(to message: Data) async throws -> Answer {
        if let answer = try await offer(message) { return answer }
        #if !VIARETO_HOSTED
        try await start()
        #endif
        for _ in 0..<150 {
            try await Task.sleep(nanoseconds: 100_000_000)
            if let answer = try await offer(message) { return answer }
        }
        throw Problem("Viareto does not start.")
    }

    /// Returns nothing when Viareto does not run. The command has not started
    /// then.
    private static func offer(_ message: Data) async throws -> Answer? {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                continuation.resume(with: Result { try Line.open()?.ask(message) })
            }
        }
    }

    #if !VIARETO_HOSTED
    /// Starts the application that has this extension in it, behind the other
    /// windows.
    private static func start() async throws {
        var application = Bundle.main.bundleURL
        for _ in 0..<3 { application.deleteLastPathComponent() }
        let how = NSWorkspace.OpenConfiguration()
        how.activates = false
        how.addsToRecentItems = false
        _ = try await NSWorkspace.shared.openApplication(at: application, configuration: how)
    }
    #endif
}

@available(macOS 13, *)
private struct Call: Encodable {
    /// The version of the messages.
    let version = 5
    let command: [String]
    let input: String
}

@available(macOS 13, *)
struct Answer: Decodable {
    let status: Int
    let output: String
    let problem: String
}

@available(macOS 13, *)
private struct Nothing: Decodable {}

/// A connection to the application.
@available(macOS 13, *)
final class Line {
    // The Rust sender reads up to 64 bytes including the newline and
    // expects a decimal process number. A prefix alone is not an offer.
    private static let readyLimit = 64

    private static func ready(_ line: String) -> Bool {
        let prefix = "ready "
        guard line.utf8.count < readyLimit, line.hasPrefix(prefix) else { return false }
        let number = line.dropFirst(prefix.count)
        // Swift accepts "-0" for an unsigned integer. Rust rejects the sign.
        return number.first != "-" && UInt32(number, radix: 10) != nil
    }

    private let socket: Int32
    private var rest = Data()

    init(socket: Int32) { self.socket = socket }

    deinit { close(socket) }

    /// Returns nothing when nobody listens.
    static func open() throws -> Line? {
        #if VIARETO_HOSTED
        // The app and its helper see the same container. Use the same
        // private folder as the resident, including isolated test runs.
        let env = ProcessInfo.processInfo.environment
        let path: String
        if let folder = env["VIARETO_DATA_DIR"], !folder.isEmpty {
            path = folder + "/run/links.sock"
        } else if let home = env["HOME"], !home.isEmpty {
            path = home + "/.viareto/links.sock"
        } else {
            throw Problem("There is no home folder.")
        }
        #else
        // The home folder of a sandbox is another one.
        guard let user = getpwuid(getuid()) else { throw Problem("There is no home folder.") }
        let path = String(cString: user.pointee.pw_dir)
            + "/Library/Application Support/Viareto/run/links.sock"
        #endif
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        guard bytes.count < MemoryLayout.size(ofValue: address.sun_path) else {
            throw Problem("The path of the home folder is too long.")
        }
        withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: bytes) }
        let line = Line(socket: Darwin.socket(AF_UNIX, SOCK_STREAM, 0))
        guard line.socket >= 0 else { throw failure() }
        var on: Int32 = 1
        // A closed connection is an error and not the end of this program.
        setsockopt(line.socket, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        let connected = withUnsafePointer(to: &address) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(line.socket, $0, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        if connected == 0 { return line }
        if errno == ENOENT || errno == ECONNREFUSED { return nil }
        throw failure()
    }

    /// Describes the command, waits until the application is ready, lets go of
    /// it, and waits for the answer. Returns nothing when the application ends
    /// just now.
    func ask(_ message: Data) throws -> Answer? {
        try write(message + Data("\n".utf8))
        let reply = try read(seconds: 5, limit: Self.readyLimit)
        let line = String(decoding: reply, as: UTF8.self)
        if line == "closed" { return nil }
        guard Self.ready(line) else {
            throw Problem("The running Viareto does not know this action. Start it again.")
        }
        try write(Data("yours\n".utf8))
        // A short link is looked up on the network first.
        return try JSONDecoder().decode(Answer.self, from: try read(seconds: 60))
    }

    private func write(_ data: Data) throws {
        var left = data
        while !left.isEmpty {
            let count = left.withUnsafeBytes { Darwin.write(socket, $0.baseAddress, $0.count) }
            guard count > 0 else { throw Line.failure() }
            left.removeFirst(count)
        }
    }

    /// Reads up to the end of a line.
    private func read(seconds: Int, limit: Int = .max) throws -> Data {
        var timeout = timeval(tv_sec: seconds, tv_usec: 0)
        setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
        var buffer = [UInt8](repeating: 0, count: min(65536, limit))
        while true {
            if let end = rest.firstIndex(of: 10) {
                let line = rest[..<end]
                rest = Data(rest[(end + 1)...])
                return Data(line)
            }
            // As for EOF, an incomplete line cannot transfer ownership.
            guard rest.count < limit else { return Data() }
            let count = Darwin.read(socket, &buffer, min(buffer.count, limit - rest.count))
            if count == 0 { return Data() }
            guard count > 0 else {
                throw errno == EAGAIN ? Problem("Viareto does not answer.") : Line.failure()
            }
            rest.append(contentsOf: buffer[..<count])
        }
    }

    private static func failure() -> Problem {
        Problem("Viareto cannot be reached: \(String(cString: strerror(errno)))")
    }
}

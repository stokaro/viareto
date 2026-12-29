// The way to the application.
//
// macOS keeps an extension in a sandbox, where it can neither read the
// settings nor start a browser with a profile. So every action is a command
// of `viareto-cli` that the running application starts for the extension. The
// steps and the messages are those of `crates/system/src/handover.rs`.

import AppKit
import AppIntents
import Foundation

/// What Shortcuts shows when an action fails.
struct Problem: Error, CustomLocalizedStringResourceConvertible {
    let localizedStringResource: LocalizedStringResource

    init(_ text: LocalizedStringResource) {
        localizedStringResource = text
    }
}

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
        try await start()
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
}

private struct Call: Encodable {
    /// The version of the messages.
    let version = 5
    let command: [String]
    let input: String
}

private struct Answer: Decodable {
    let status: Int
    let output: String
    let problem: String
}

private struct Nothing: Decodable {}

/// A connection to the application.
private final class Line {
    private let socket: Int32
    private var rest = Data()

    private init(socket: Int32) { self.socket = socket }

    deinit { close(socket) }

    /// Returns nothing when nobody listens.
    static func open() throws -> Line? {
        // The home folder of a sandbox is another one.
        guard let user = getpwuid(getuid()) else { throw Problem("There is no home folder.") }
        let path = String(cString: user.pointee.pw_dir)
            + "/Library/Application Support/Viareto/run/links.sock"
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
        let ready = String(decoding: try read(seconds: 5), as: UTF8.self)
        if ready == "closed" { return nil }
        guard ready.hasPrefix("ready ") else {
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
    private func read(seconds: Int) throws -> Data {
        var limit = timeval(tv_sec: seconds, tv_usec: 0)
        setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
        var buffer = [UInt8](repeating: 0, count: 65536)
        while true {
            if let end = rest.firstIndex(of: 10) {
                let line = rest[..<end]
                rest = Data(rest[(end + 1)...])
                return Data(line)
            }
            let count = Darwin.read(socket, &buffer, buffer.count)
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

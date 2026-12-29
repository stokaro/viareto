// Exercise the installed extension without selecting a user's browser or
// invoking a command from a menu. Only the disposable package check calls it.
import AppKit

enum Failure: Error {
    case wrongApplication([String]), couldNotQuit, changedInstance(pid_t, pid_t), missing(String)
}

@MainActor
func waitFor<T>(_ description: String, _ result: () throws -> T?) throws -> T {
    let end = Date(timeIntervalSinceNow: 25)
    repeat {
        if let value = try result() { return value }
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
    } while Date() < end
    throw Failure.missing(description)
}

@MainActor
struct Trial {
    let installed: URL
    let log: URL

    // Fail on another copy even when it has the same identifier. Only
    // terminate the instance inside this test's newly created directory.
    func instance() throws -> NSRunningApplication? {
        let running = NSRunningApplication.runningApplications(
            withBundleIdentifier: "com.stokaro.viareto").filter { !$0.isTerminated }
        guard let app = running.first else { return nil }
        guard running.count == 1, app.bundleURL?.resolvingSymlinksInPath().path == installed.path
        else {
            throw Failure.wrongApplication(running.map {
                "\($0.processIdentifier): \($0.bundleURL?.path ?? "no bundle")"
            })
        }
        return app
    }

    func stop(_ app: NSRunningApplication) throws {
        guard app.terminate() else { throw Failure.couldNotQuit }
        try waitFor("the test application to quit") { () -> Void? in
            guard app.isTerminated else { return nil }
            return try instance() == nil ? () : nil
        }
    }

    func share(_ links: [String], expecting count: Int) throws -> NSRunningApplication {
        let items = links.map { URL(string: $0)! as NSURL }
        let name = NSSharingService.Name("com.stokaro.viareto.share")
        let service = try waitFor("the Share extension") { () -> NSSharingService? in
            guard let found = NSSharingService(named: name), found.canPerform(withItems: items)
            else { return nil }
            return found
        }
        // Never repeat a request that could already be on the way.
        service.perform(withItems: items)
        return try withExtendedLifetime(service) {
            try waitFor("delivery of \(links)") {
                guard let text = try? String(contentsOf: log, encoding: .utf8),
                      text.split(separator: "\n").count >= count else { return nil }
                return try instance()
            }
        }
    }

    func run() throws {
        _ = NSApplication.shared
        let browser = try waitFor("the sandboxed browser") { try instance() }
        for scheme in ["https", "http"] {
            let url = URL(string: "\(scheme)://plain.example/")!
            try waitFor("browser registration for \(scheme)") {
                let choices = NSWorkspace.shared.urlsForApplications(toOpen: url)
                return choices.contains { $0.resolvingSymlinksInPath().path == installed.path } ? () : nil
            }
        }
        try stop(browser)
        print("macOS listed the sandboxed build for both schemes. The application quit.")
        let cold = try share(["https://one.example/share?x=1&n=2#last"], expecting: 1)
        print("The Share extension launched the sandboxed application.")
        let warm = try share(["https://two.example/share", "https://three.example/share"], expecting: 3)
        guard warm.processIdentifier == cold.processIdentifier, !cold.isTerminated else {
            throw Failure.changedInstance(cold.processIdentifier, warm.processIdentifier)
        }
        try stop(warm)
        print("The same application received the next two links.")
    }
}

@main
struct Check {
    @MainActor static func main() {
        do {
            try check()
        } catch {
            FileHandle.standardError.write(Data("Sandbox Share test failed: \(error)\n".utf8))
            exit(1)
        }
    }

    @MainActor static func check() throws {
        let env = ProcessInfo.processInfo.environment
        guard env["RUNNER_ENVIRONMENT"] == "github-hosted",
              env["RUNNER_OS"] == "macOS", env["VIARETO_TEST_SCREEN"] == "1",
              CommandLine.arguments.count == 2 else {
            print("The sandbox share test needs a disposable package runner.")
            exit(1)
        }
        let work = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
            .resolvingSymlinksInPath()
        guard work.path.hasPrefix("/Applications/ViaretoSandbox."),
              work.deletingLastPathComponent().path == "/Applications" else {
            throw Failure.wrongApplication([work.path])
        }
        try Trial(
            installed: work.appendingPathComponent("Viareto.app", isDirectory: true),
            log: work.appendingPathComponent("shared")
        ).run()
    }
}

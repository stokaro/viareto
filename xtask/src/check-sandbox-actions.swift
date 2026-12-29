// A disposable sandbox with a private copy of the resident and the CLI.
// Call the actual Swift actions. No access to anyone's Shortcuts or Focus.
import AppIntents
import Foundation

@main
struct ActionTrial {
    static func main() async throws {
        let env = ProcessInfo.processInfo.environment
        guard env["RUNNER_ENVIRONMENT"] == "github-hosted",
              env["RUNNER_OS"] == "macOS", env["VIARETO_TEST_SCREEN"] == "1",
              env["VIARETO_DATA_DIR"] == nil,
              Bundle.main.bundleIdentifier == "com.example.viareto.action-test",
              let home = env["HOME"],
              home.hasSuffix("/Library/Containers/com.example.viareto.action-test/Data")
        else {
            FileHandle.standardError.write(Data("The action test needs its own disposable sandbox.\n".utf8))
            exit(2)
        }

        let folder = URL(fileURLWithPath: home)
            .appendingPathComponent("Library/Application Support/Viareto")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let settings = """
        {
          "schema_version": 1,
          "primary": { "type": "browser", "browser": "com.example.viareto.sandbox-browser" },
          "alternative": { "type": "browser", "browser": "com.example.viareto.sandbox-share" },
          "links": { "expand": false },
          "history": { "keep": true }
        }
        """
        try Data(settings.utf8).write(
            to: folder.appendingPathComponent("settings.json"), options: .withoutOverwriting)

        try Data(#"{"welcomed":true}"#.utf8).write(
            to: folder.appendingPathComponent("memory.json"), options: .withoutOverwriting)

        // Start the desktop entry point. On macOS --resident only receives
        // links, and never installs the handler for action commands.
        // Its first command can arrive before the resident has its socket.
        let bin = Bundle.main.executableURL!.deletingLastPathComponent()
        let app = Process()
        app.executableURL = bin.appendingPathComponent("viareto")
        try app.run()
        defer {
            if app.isRunning { app.terminate() }
            app.waitUntilExit()
        }
        do {
            try await exercise()
        } catch {
            if !app.isRunning {
                FileHandle.standardError.write(
                    Data("The desktop application exited with status \(app.terminationStatus).\n".utf8))
            }
            throw error
        }
        precondition(app.isRunning)
        print("Shortcuts and Focus actions reached the resident and its helper in one sandbox.")
    }

    static func exercise() async throws {
        func step(_ text: String) {
            FileHandle.standardError.write(Data("Action test: \(text)\n".utf8))
        }
        step("Read the primary browser during startup")
        let browser = "com.example.viareto.sandbox-browser"
        let primary = try await GetPrimaryBrowser().perform()
        precondition(primary.value?.identifier == browser)
        let (shown, hidden) = try await Browsers.all()
        let choices = shown + hidden
        precondition(!choices.contains { $0.options.contains("--private") || $0.options.contains("--profile") })

        step("Read the alternative browser and start the test browsers")
        let other = try await GetAlternativeBrowser().perform()
        precondition(other.value?.identifier == "com.example.viareto.sandbox-share")
        _ = try await StartPrimaryBrowser().perform()
        _ = try await StartAlternativeBrowser().perform()
        let start = StartBrowser()
        start.browser = browser
        _ = try await start.perform()

        step("Clean links and read a supplied context")
        let clean = CleanLinks()
        clean.links = ["https://a.example/one?utm_source=trial\nhttps://b.example/two?q=ok"]
        let result = try await clean.perform()
        precondition(result.value?.map(\.absoluteString) == [
            "https://a.example/one", "https://b.example/two?q=ok"
        ])

        // A file passed into Shortcuts can come from the standard edition.
        // Reading its data does not require access to any path in that app.
        let input = """
        {
          "schema_version": 1, "opened": 1766570400000,
          "link": "https://a.example/one", "arrived": "https://a.example/one?utm_source=trial",
          "channel": "click", "keys": ["alt"], "background": true,
          "source": { "id": "com.example.test", "name": "Test", "confidence": "certain" },
          "rule": { "id": "saved", "name": "Read later" }
        }
        """
        let read = ReadContext()
        read.file = IntentFile(data: Data(input.utf8), filename: "context.json")
        let context = try await read.perform()
        let record = context.value
        precondition(record?.link?.absoluteString == "https://a.example/one")
        precondition(record?.arrived?.absoluteString == "https://a.example/one?utm_source=trial")
        precondition(record?.keys == ["alt"] && record?.background == true)
        precondition(record?.appIdentifier == "com.example.test" && record?.rule == "Read later")

        step("Change the alternative browser and apply a Focus override")
        let choose = SetAlternativeBrowser()
        choose.browser = "picker"
        _ = try await choose.perform()
        let alternative = try await GetAlternativeBrowser().perform()
        precondition(alternative.value?.identifier == "picker")

        // This is the application's temporary routing state. Never change
        // the Focus of the Mac or start a shortcut in a user's library.
        let begin = PrimaryBrowserInFocus()
        begin.browser = "picker"
        _ = try await begin.perform()
        let during = try await GetPrimaryBrowser().perform()
        precondition(during.value?.identifier == "picker")
        _ = try await PrimaryBrowserInFocus().perform()
        let after = try await GetPrimaryBrowser().perform()
        precondition(after.value?.identifier == browser)

        step("Open one link and change the primary browser")
        let open = OpenLinks()
        open.browser = browser
        open.background = false
        open.links = ["https://actions.example/one?test=1#end"]
        _ = try await open.perform()

        let change = SetPrimaryBrowser()
        change.browser = "picker"
        _ = try await change.perform()
        let changed = try await GetPrimaryBrowser().perform()
        precondition(changed.value?.identifier == "picker")
    }
}

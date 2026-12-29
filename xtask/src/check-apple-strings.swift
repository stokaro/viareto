// Check the actual resources using a client that supports both languages.
// Only the disposable picture runner can open a menu or take a picture.
import AppKit
import AppIntents

func check(_ bundle: Bundle, _ table: String, _ language: String) throws -> [String: String] {
    guard bundle.preferredLocalizations.first == language else {
        fatalError("Expected \(language) for \(table), got \(bundle.preferredLocalizations)")
    }
    let file = bundle.bundleURL.appendingPathComponent(
        "Contents/Resources/\(language).lproj/\(table).strings")
    let data = try Data(contentsOf: file)
    let pairs = try PropertyListSerialization.propertyList(
        from: data, options: [], format: nil) as! [String: String]
    precondition(!pairs.isEmpty)
    for (key, value) in pairs {
        let found = bundle.localizedString(forKey: key, value: nil, table: table)
        precondition(found == value, "Incorrect lookup for \(key)")
    }
    print("\(language) \(table) returned \(pairs.count) strings.")
    return pairs
}

@MainActor
final class Picture: NSObject {
    let menu = NSMenu(title: "Services")
    let file: String
    var taken = false
    var required = [String]()
    var lastReport = ""

    init(file: String) {
        self.file = file
    }

    // AppKit maintains the menu. Supply a selection from an ordinary text
    // view so macOS can decide which of the installed services to offer.
    func take(titles: [String]) {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        app.appearance = NSAppearance(named: file.hasSuffix("-dark.png") ? .darkAqua : .aqua)
        let bar = NSMenu()
        let application = NSMenu()
        let root = NSMenuItem()
        bar.addItem(root)
        root.submenu = application
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        application.addItem(item)
        app.mainMenu = bar
        app.finishLaunching()
        app.servicesMenu = menu
        app.registerServicesMenuSendTypes([.string, .rtf], returnTypes: [])
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 700, height: 480),
            styleMask: [.titled], backing: .buffered, defer: false)
        let text = NSTextView(frame: window.contentView!.bounds)
        text.string = "https://links.example/one"
        window.contentView = text
        window.center()
        window.makeKeyAndOrderFront(nil)
        app.activate()
        required = titles
        // The service registry can still be updating after lsregister exits.
        // AppKit builds the entries when the menu opens. Inspect them before
        // canceling the menu, while the selection is still in effect.
        let deadline = Date(timeIntervalSinceNow: 12)
        let y = NSScreen.main!.frame.maxY - 90
        while !taken && Date() < deadline {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
            window.makeFirstResponder(text)
            text.selectAll(nil)
            menu.update()
            let timer = Timer(
                timeInterval: 0.5, target: self, selector: #selector(save), userInfo: nil, repeats: false)
            RunLoop.main.add(timer, forMode: .common)
            RunLoop.main.add(timer, forMode: .eventTracking)
            menu.popUp(positioning: nil, at: NSPoint(x: 180, y: y), in: nil)
            timer.invalidate()
        }
        precondition(taken, "Missing Services items or screenshot")
        print(file)
    }

    // No menu command is selected and no event is sent to another program.
    @objc func save() {
        defer { menu.cancelTracking() }
        let visible = menu.items.filter { !$0.isHidden }.map(\.title)
        let app = NSApplication.shared
        let text = app.keyWindow?.firstResponder as? NSTextView
        let accepts = app.validRequestor(forSendType: .string, returnType: nil) != nil
        let report = "Services offered \(visible) for \(required). Active \(app.isActive), "
            + "menu attached \(app.servicesMenu === menu), selection \(text?.selectedRange().length ?? 0), "
            + "accepts text \(accepts), items \(menu.numberOfItems).\n"
        if lastReport != report {
            lastReport = report
            FileHandle.standardError.write(Data(report.utf8))
        }
        guard required.count == 2, required.allSatisfy(visible.contains) else { return }
        let size = menu.size
        let height = min(Int(NSScreen.main!.frame.height) - 74, Int(size.height.rounded(.up)) + 40)
        let width = Int(size.width.rounded(.up)) + 40
        let capture = Process()
        capture.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
        capture.arguments = ["-x", "-R", "164,74,\(width),\(height)", file]
        do {
            try capture.run()
            capture.waitUntilExit()
            taken = capture.terminationStatus == 0
        } catch {
            print(error)
        }
    }
}

/// Check the Swift calls in a test host with the extension's resources.
/// No action runs and the application never receives a command.
func checkActions(_ actions: [String: String]) {
    // Ask the action types for their own titles and descriptions. The
    // helper has a separate entry point and never calls perform().
    let entries: [(LocalizedStringResource, IntentDescription)] = [
        (OpenLinks.title, OpenLinks.description),
        (GetPrimaryBrowser.title, GetPrimaryBrowser.description),
        (SetPrimaryBrowser.title, SetPrimaryBrowser.description),
        (GetAlternativeBrowser.title, GetAlternativeBrowser.description),
        (SetAlternativeBrowser.title, SetAlternativeBrowser.description),
        (StartPrimaryBrowser.title, StartPrimaryBrowser.description),
        (StartAlternativeBrowser.title, StartAlternativeBrowser.description),
        (StartBrowser.title, StartBrowser.description),
        (CleanLinks.title, CleanLinks.description),
        (ReadContext.title, ReadContext.description),
        (PrimaryBrowserInFocus.title, PrimaryBrowserInFocus.description),
    ]
    for (title, description) in entries {
        for resource in [title, description.descriptionText] {
            precondition(String(localized: resource) == actions[resource.key],
                         "Incorrect action resource for \(resource.key)")
        }
    }
    print("Verified \(entries.count) action titles and descriptions.")

    let name = "Ask with the picker"
    precondition(Browser.picker.name == actions[name])
    precondition(Browsers.name(of: "picker") == actions[name])
    for text in [name, "picker", Browser.picker.name] {
        let choice = Browser.named(text, shown: [], hidden: [])
        precondition(choice.identifier == "picker" && choice.options == ["--prompt"])
    }
    let browser = Browser(identifier: "org.example.Sample/Profile", name: "Sample")
    let choice = Browser.named("Sample", shown: [], hidden: [browser])
    precondition(choice.options == ["--app", "org.example.Sample", "--profile", "Profile"])
    let problem = Problem("There is no link to open.")
    precondition(String(localized: problem.localizedStringResource) == actions["There is no link to open."])
    let diagnostic = "There is no link to open."
    let response = Problem("\(diagnostic)")
    precondition(String(localized: response.localizedStringResource) == diagnostic)
    let detail = "example@example.test 100%"
    let error = Problem("Viareto cannot be reached: \(detail)")
    let message = actions["Viareto cannot be reached: %@"]!
    precondition(String(localized: error.localizedStringResource) == String(format: message, detail))
}

@main
struct Lookup {
    @MainActor static func main() throws {
        let arguments = CommandLine.arguments
        let language = arguments[2]
        let app = Bundle(path: arguments[1])!
        let services = try check(app, "ServicesMenu", language)
        let extensionPath = "/Contents/Extensions/ViaretoShortcuts.appex"
        let intents = Bundle(path: arguments[1] + extensionPath)!
        let actions = try check(intents, "Localizable", language)
        precondition(actions["%@"] == nil)
        checkActions(actions)

        if arguments[3] != "--check" {
            let env = ProcessInfo.processInfo.environment
            guard env["RUNNER_ENVIRONMENT"] == "github-hosted",
                  env["RUNNER_OS"] == "macOS", env["VIARETO_TEST_SCREEN"] == "1"
            else { fatalError("The menu needs a disposable picture runner") }
            let list = app.object(forInfoDictionaryKey: "NSServices") as! [[String: Any]]
            let titles = list.map { services[($0["NSMenuItem"] as! [String: String])["default"]!]! }
            Picture(file: arguments[3]).take(titles: titles)
        }
    }
}

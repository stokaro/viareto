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

// Check the pixels as well as the requested appearance. Sample the margin
// for the material, then look for contrasting text in the label column.
// This excludes the icons and keyboard shortcuts. A dark background alone
// can hide black labels, even on a menu that reports the dark appearance.
func legible(_ image: NSBitmapImageRep, dark: Bool) -> Bool {
    let width = image.pixelsWide
    let height = image.pixelsHigh
    guard width >= 160, height >= 100 else { return false }
    func green(_ x: Int, _ y: Int) -> CGFloat? {
        guard let color = image.colorAt(x: x, y: y)?.usingColorSpace(.sRGB),
              color.alphaComponent > 0.5 else { return nil }
        return color.greenComponent
    }
    let samples = (1...9).compactMap { green(width - 6, $0 * height / 10) }.sorted()
    guard !samples.isEmpty else { return false }
    let background = samples[samples.count / 2]
    var rows = 0
    for y in stride(from: height / 20, to: height / 2, by: 2) {
        var ink = 0
        for x in stride(from: width / 5, to: width / 2, by: 2) {
            guard let value = green(x, y) else { continue }
            let contrast = dark ? value - background : background - value
            if contrast > 0.45 { ink += 1 }
        }
        if ink >= 4 { rows += 1 }
    }
    if (background < 0.5) == dark, rows >= 12 { return true }
    let message = "Expected dark \(dark), got background \(background), \(rows) text rows.\n"
    FileHandle.standardError.write(Data(message.utf8))
    return false
}

@MainActor
final class Picture: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    var text: NSTextView!
    var deadline = Date.distantFuture
    let menu = NSMenu(title: "Services")
    let file: String
    var dark: Bool { file.hasSuffix("-dark.png") }
    var taken = false
    var previous: Data?
    var required = [String]()
    var lastReport = ""
    var before = Set<Int>()

    init(file: String) {
        self.file = file
    }

    // AppKit maintains the menu. Supply a selection from an ordinary text
    // view so macOS can decide which of the installed services to offer.
    func take(titles: [String]) {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let bar = NSMenu()
        let application = NSMenu()
        let root = NSMenuItem()
        bar.addItem(root)
        root.submenu = application
        let item = NSMenuItem(title: menu.title, action: nil, keyEquivalent: "")
        item.submenu = menu
        application.addItem(item)
        app.mainMenu = bar
        required = titles
        app.delegate = self
        app.run()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let app = NSApplication.shared
        app.servicesMenu = menu
        app.registerServicesMenuSendTypes([.string, .rtf], returnTypes: [])
        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 700, height: 480),
            styleMask: [.titled], backing: .buffered, defer: false)
        text = NSTextView(frame: window.contentView!.bounds)
        text.string = "https://links.example/one"
        window.contentView = text
        window.initialFirstResponder = text
        window.center()
        window.makeKeyAndOrderFront(nil)
        if #available(macOS 14, *) { app.activate() }
        deadline = Date(timeIntervalSinceNow: 15)
        perform(#selector(show), with: nil, afterDelay: 0.25)
    }

    // Let AppKit dispatch activation and selection events between attempts.
    // The Services registry can still be updating after lsregister exits.
    @objc func show() {
        let app = NSApplication.shared
        if app.isActive && window.isKeyWindow && window.makeFirstResponder(text) {
            text.selectAll(nil)
            menu.update()
            // AppKit builds the entries when the menu opens. Inspect them
            // before canceling the menu, while the selection is in effect.
            let camera = duringTracking(0.75, #selector(save))
            before = Set(ownWindows().map(\.windowNumber))
            let y = NSScreen.main!.frame.maxY - 90
            let location = window.convertPoint(fromScreen: NSPoint(x: 180, y: y))
            menu.popUp(positioning: nil, at: text.convert(location, from: nil), in: text)
            camera.invalidate()
        } else {
            window.makeKeyAndOrderFront(nil)
            if #available(macOS 14, *) { app.activate() }
        }
        if taken {
            print(file)
            app.terminate(nil)
        } else if Date() < deadline {
            perform(#selector(show), with: nil, afterDelay: 0.25)
        } else {
            let state = "Missing Services items or screenshot. Active \(app.isActive), "
                + "key window \(window.isKeyWindow), selection \(text.selectedRange().length).\n"
            FileHandle.standardError.write(Data(state.utf8))
            exit(1)
        }
    }

    func duringTracking(_ delay: TimeInterval, _ action: Selector) -> Timer {
        let timer = Timer(
            timeInterval: delay, target: self, selector: action, userInfo: nil, repeats: false)
        RunLoop.main.add(timer, forMode: .common)
        RunLoop.main.add(timer, forMode: .eventTracking)
        return timer
    }

    // With no options AppKit lists only the calling application's visible
    // windows. An open menu can be absent from orderedWindows.
    func ownWindows() -> [NSWindow] {
        let numbers = NSWindow.windowNumbers(options: []) ?? []
        return numbers.compactMap { NSApp.window(withWindowNumber: $0.intValue) }
    }

    var opened: [NSWindow] {
        ownWindows().filter { !before.contains($0.windowNumber) && $0 !== window }
    }

    var menuWindow: NSWindow? {
        let inside = NSPoint(x: 220, y: NSScreen.main!.frame.maxY - 130)
        return opened.first { $0.frame.contains(inside) }
    }

    // No menu command is selected and no event is sent to another program.
    @objc func save() {
        defer { menu.cancelTracking() }
        let visible = menu.items.filter { !$0.isHidden && $0.isEnabled }.map(\.title)
        let app = NSApplication.shared
        let report = "Services offered \(visible) for \(required). Active \(app.isActive), "
            + "menu attached \(app.servicesMenu === menu), selection \(text.selectedRange().length), "
            + "new frames \(opened.map(\.frame)), menu size \(menu.size).\n"
        if lastReport != report {
            lastReport = report
            FileHandle.standardError.write(Data(report.utf8))
        }
        guard text.selectedRange().length > 0, required.count == 2,
              required.allSatisfy(visible.contains) else { return }
        // Like the window tests in platform-macos, photograph the window
        // owned by this process. AppKit's cached view misses system text and
        // the material behind the menu. Never read a screen rectangle.
        guard let popup = menuWindow,
              popup.windowNumber > 0,
              let frame = CGWindowListCreateImage(
                .null, .optionIncludingWindow, CGWindowID(popup.windowNumber),
                [.boundsIgnoreFraming, .bestResolution])
        else { return }
        let image = NSBitmapImageRep(cgImage: frame)
        guard legible(image, dark: dark) else { return }
        guard let data = image.representation(using: .png, properties: [:]) else { return }
        // On a fresh account the menu can still be filling in icons on
        // the second opening. Let AppKit reopen it with the same selection
        // until two pictures agree or the existing deadline expires.
        guard data == previous else {
            previous = data
            return
        }
        do {
            try data.write(to: URL(fileURLWithPath: file))
            taken = true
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
            let result = String(localized: resource)
            let expected = actions[resource.key]
            precondition(result == expected,
                         "For \(resource.key) in \(resource.locale.identifier), "
                         + "expected \(expected ?? "<missing>"), got \(result)")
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
    let id = "org.example.Sample"
    let plain = Target(type: "browser", browser: id, app: nil, profile: nil)
    let profile = Target(type: "browser", browser: id, app: nil, profile: "Profile")
    let incognito = Target(type: "private", browser: nil, app: id, profile: nil)
    precondition(Browsers.choice(plain, name: "Sample")?.options == ["--app", id])
    #if VIARETO_HOSTED
    precondition(Browsers.choice(profile, name: "Work") == nil)
    precondition(Browsers.choice(incognito, name: "Private") == nil)
    #else
    precondition(Browsers.choice(profile, name: "Work")?.options == ["--app", id, "--profile", "Profile"])
    precondition(Browsers.choice(incognito, name: "Private")?.options == ["--app", id, "--private"])
    #endif

    // A reference saved by a shortcut still identifies the original target.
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
        #if VIARETO_HOSTED
        let intents = app
        #else
        let extensionPath = "/Contents/Extensions/ViaretoShortcuts.appex"
        let intents = Bundle(path: arguments[1] + extensionPath)!
        #endif
        let actions = try check(intents, "Localizable", language)
        precondition(actions["%@"] == nil)
        checkActions(actions)
        try checkHandover()

        if arguments[3] != "--check" {
            let env = ProcessInfo.processInfo.environment
            guard env["RUNNER_ENVIRONMENT"] == "github-hosted",
                  env["RUNNER_OS"] == "macOS", env["VIARETO_TEST_SCREEN"] == "1"
            else { fatalError("The menu needs a disposable picture runner") }
            let list = app.object(forInfoDictionaryKey: "NSServices") as! [[String: Any]]
            let titles = list.map { services[($0["NSMenuItem"] as! [String: String])["default"]!]! }
            let client = Picture(file: arguments[3])
            withExtendedLifetime(client) { client.take(titles: titles) }
        }
    }
}

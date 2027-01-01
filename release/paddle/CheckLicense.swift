// Built with the real Swift adapter, the packager's public configuration and
// two keys produced by the service with one ephemeral test-only signing key.
import Foundation

@main
struct CheckLicense {
    @MainActor static func main() {
        let bridge = NSClassFromString("ViaretoStore") as! NSObject.Type
        for selector in ["initWithTell:", "askForPrice", "startTrial", "buy", "restore"] {
            precondition(bridge.instancesRespond(to: NSSelectorFromString(selector)))
        }
        let good = CommandLine.arguments[1]
        let otherEnvironment = CommandLine.arguments[2]
        let checker = License(environment: "sandbox", publicKey: Data(Distribution.publicKey))
        precondition(checker.verified("  \(good)\r\n") == good)
        precondition(checker.verified(otherEnvironment) == nil)
        precondition(checker.verified(good.replacingOccurrences(of: "txn_0", with: "txn_1")) == nil)
        precondition(checker.verified(good.replacingOccurrences(of: "viareto", with: "another")) == nil)
        precondition(checker.verified(good + "=") == nil)
        precondition(checker.verified(String(good.dropLast())) == nil)
        precondition(checker.verified(nil) == nil)
        let suite = "org.example.viareto.test." + UUID().uuidString
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set(Date(), forKey: "store.full")
        defaults.set(good, forKey: "ViaretoPaddle.v1.live")
        var events: [Int] = []
        var reads = 0
        let tell: PaddleStore.Tell = { code, text, trial in
            precondition(text == nil && trial == 0)
            events.append(code)
        }
        let adapter = PaddleStore(defaults: defaults, paste: {
            reads += 1
            return reads == 1 ? otherEnvironment : good
        }, tell: tell)
        precondition(events == [0] && reads == 0)
        adapter.restore()
        precondition(events == [0, 7] && defaults.string(forKey: Distribution.preference) == nil)
        adapter.restore()
        precondition(events == [0, 7, 1, 4] && reads == 2)
        let noPaste: () -> String? = { fatalError("unexpected paste at launch") }
        _ = PaddleStore(defaults: defaults, paste: noPaste, tell: tell)
        precondition(events.last == 1)
        defaults.set("damaged", forKey: Distribution.preference)
        _ = PaddleStore(defaults: defaults, paste: noPaste, tell: tell)
        precondition(events.last == 0)
        print("Offline activation, restart, bad input and channel isolation passed.")
    }
}

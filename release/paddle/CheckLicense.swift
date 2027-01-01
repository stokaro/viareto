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
        let paid = PaddleStore(defaults: defaults, paste: noPaste, tell: tell)
        precondition(events.last == 1)
        paid.startTrial()
        precondition(events.suffix(2) == [1, 4])
        precondition(defaults.object(forKey: Distribution.preference + ".trial") == nil)
        defaults.set("damaged", forKey: Distribution.preference)
        _ = PaddleStore(defaults: defaults, paste: noPaste, tell: tell)
        precondition(events.last == 0)
        checkTrial(good)
        print("Offline trial, activation, restart, bad input and channel isolation passed.")
    }

    @MainActor private static func checkTrial(_ key: String) {
        let suite = "org.example.viareto.test." + UUID().uuidString
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let trial = Distribution.preference + ".trial"
        let start = Date(timeIntervalSince1970: 1_700_000_000)
        let later = start.addingTimeInterval(15 * 86_400)
        defaults.set(start, forKey: "store.trial")
        defaults.set(start, forKey: "ViaretoPaddle.v1.live.trial")
        var events: [Int] = []
        var starts: [Double] = []
        let tell: PaddleStore.Tell = { code, text, date in
            precondition(text == nil)
            events.append(code)
            if code == 0 { starts.append(date) } else { precondition(date == 0) }
        }
        let noPaste: () -> String? = { fatalError("trial accessed the clipboard") }
        let first = PaddleStore(defaults: defaults, paste: noPaste, now: { start }, tell: tell)
        precondition(events == [0] && starts == [0] && defaults.object(forKey: trial) == nil)
        first.startTrial()
        precondition(events == [0, 0, 4] && starts == [0, start.timeIntervalSince1970])
        precondition(defaults.object(forKey: trial) as? Date == start)

        // Rust applies the deadline. Even after it passes, a stale button
        // must report the original date and a paid key must still work.
        events.removeAll()
        starts.removeAll()
        let again = PaddleStore(defaults: defaults, paste: { key }, now: { later }, tell: tell)
        again.startTrial()
        precondition(events == [0, 0, 4])
        precondition(starts == [start.timeIntervalSince1970, start.timeIntervalSince1970])
        again.restore()
        precondition(events.suffix(2) == [1, 4])
        _ = PaddleStore(defaults: defaults, paste: noPaste, now: { later }, tell: tell)
        precondition(events.last == 1 && defaults.object(forKey: trial) as? Date == start)

        // A clock rollback or a broken record must not grant a fresh period.
        defaults.removeObject(forKey: Distribution.preference)
        events.removeAll()
        starts.removeAll()
        let earlier = PaddleStore(defaults: defaults, paste: noPaste,
                                  now: { start.addingTimeInterval(-60) }, tell: tell)
        earlier.startTrial()
        precondition(events == [0, 8] && starts == [0])
        precondition(defaults.object(forKey: trial) as? Date == start)

        defaults.set("damaged", forKey: trial)
        events.removeAll()
        starts.removeAll()
        let damaged = PaddleStore(defaults: defaults, paste: { key }, now: { later }, tell: tell)
        damaged.startTrial()
        precondition(events == [0, 8] && starts == [0])
        precondition(defaults.string(forKey: trial) == "damaged")
        damaged.restore()
        precondition(events.suffix(2) == [1, 4])
    }
}

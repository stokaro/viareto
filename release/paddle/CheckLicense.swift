// Run the packaged verifier against fixed public test vectors. This test
// needs neither a signing key nor a connection to a store.
import Foundation

@main
struct CheckLicense {
    @MainActor static func main() {
        let bridge = NSClassFromString("ViaretoStore") as! NSObject.Type
        for selector in ["initWithTell:", "askForPrice", "startTrial", "buy", "restore"] {
            precondition(bridge.instancesRespond(to: NSSelectorFromString(selector)))
        }
        guard let fixtureKey = readLine(), let good = readLine(),
              let otherEnvironment = readLine(), let otherApp = readLine(),
              let otherIssuer = readLine(), let legacy = readLine(), readLine() == nil
        else { fatalError("Expected six lines in fixtures.txt") }
        precondition(Distribution.environment == "sandbox")
        precondition(fixtureKey == Distribution.publicKey.map { String(format: "%02x", $0) }.joined())
        let publicKey = Data(Distribution.publicKey)
        let checker = License(environment: Distribution.environment, publicKey: publicKey)
        precondition(checker.verified("  \(good)\r\n") == good)
        // Keep the test key constant to exercise channel separation independently.
        let live = License(environment: "live", publicKey: publicKey)
        precondition(live.verified(otherEnvironment) == otherEnvironment)
        precondition(live.verified(good) == nil)
        for invalid in [otherEnvironment, otherApp, otherIssuer, legacy] {
            precondition(checker.verified(invalid) == nil)
        }
        let id = String(good.split(separator: ".")[4])
        let changed = (id.hasPrefix("0") ? "1" : "0") + String(id.dropFirst())
        precondition(checker.verified(good.replacingOccurrences(of: id, with: changed)) == nil)
        precondition(checker.verified(good.replacingOccurrences(of: id, with: "é" + String(id.dropFirst()))) == nil)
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
            return reads == 1 ? otherIssuer : good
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
        for rejected in [otherIssuer, legacy, "damaged"] {
            defaults.set(rejected, forKey: Distribution.preference)
            _ = PaddleStore(defaults: defaults, paste: noPaste, tell: tell)
            precondition(events.last == 0)
        }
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

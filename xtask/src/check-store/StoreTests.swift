// The adapter for StoreKit against the local store of Xcode. No account, no
// money and no network: the only source of purchases is this session.

import StoreKit
import StoreKitTest
import XCTest

@MainActor
final class StoreTests: XCTestCase {
    /// What an application has heard, in the words of src/native/store.rs.
    @MainActor
    final class Ears {
        var heard: [(kind: Int, text: String?, at: Double)] = []
        var kinds: [Int] { heard.map(\.kind) }
        lazy var tell: Store.Tell = { [self] in heard.append(($0, $1, $2)) }

        var all: String { heard.map { "\($0.kind) \($0.text ?? "")" }.joined(separator: ", ") }

        /// Whether everything is unlocked, by the last word about it.
        var owns: Bool? { kinds.last { $0 < 2 }.map { $0 == 1 } }
        var trial: Double? { heard.last { $0.kind < 2 }?.at }
    }

    private var session: SKTestSession!
    private var defaults: UserDefaults!
    private let suite = "org.example.viareto.store-test"

    /// macOS decides at the start of a program which store it belongs to, and
    /// knows the local one only from the start after this. Without it, a
    /// purchase asks for an account of Apple.
    func testFirst() throws {
        try XCTSkipIf(isReady)
    }

    private var isReady: Bool {
        ProcessInfo.processInfo.environment["VIARETO_LOCAL_STORE"] == "ready"
    }

    override func setUp() async throws {
        let bundle = Bundle(for: StoreTests.self)
        let file = try XCTUnwrap(bundle.url(forResource: "Local", withExtension: "storekit"))
        session = try SKTestSession(contentsOf: file)
        session.resetToDefaultState()
        session.clearTransactions()
        session.disableDialogs = true
        if name.contains("testFirst") { return }
        try XCTSkipUnless(isReady, "the local store is not there yet")
        defaults = UserDefaults(suiteName: suite)
        defaults.removePersistentDomain(forName: suite)
    }

    override func tearDown() async throws {
        guard defaults != nil else { return }
        session.clearTransactions()
        session.resetToDefaultState()
        defaults.removePersistentDomain(forName: suite)
    }

    private func open() -> (Store, Ears) {
        let ears = Ears()
        return (Store(defaults: defaults, tell: ears.tell), ears)
    }

    /// Waits for the thing itself. The limit is only for a store that hangs: on
    /// a busy Mac the local one has needed 55 seconds for a purchase and 19 for
    /// the word about a refund.
    private func wait(
        _ what: String, _ ears: Ears, line: UInt = #line, until isThere: () -> Bool
    ) async throws {
        let limit = Date(timeIntervalSinceNow: 180)
        while Date() < limit {
            if isThere() { return }
            try await Task.sleep(nanoseconds: 100_000_000)
        }
        XCTFail("waited in vain for \(what), heard \(ears.all)", line: line)
        throw CancellationError()
    }

    /// The store can need a moment to know what it has just sold. The settings
    /// ask again each time they open.
    private func ask(
        _ store: Store, _ what: String, _ ears: Ears, line: UInt = #line, until isThere: () -> Bool
    ) async throws {
        var turn = 0
        try await wait(what, ears, line: line) {
            turn += 1
            if turn % 5 == 0 { store.askForPrice() }
            return isThere()
        }
    }

    func testTheFirstWordComesBeforeTheStoreAnswers() async throws {
        let (_, ears) = open()
        XCTAssertEqual(ears.kinds, [0])
        XCTAssertEqual(ears.trial, 0)
    }

    func testThePriceIsTheOneOfTheFullVersion() async throws {
        let (store, ears) = open()
        store.askForPrice()
        try await wait("a price", ears) { ears.kinds.contains(2) }
        let price = try XCTUnwrap(ears.heard.last { $0.kind == 2 }?.text)
        XCTAssertTrue(price.contains("1.00"), price)
    }

    func testATrialKeepsItsFirstDate() async throws {
        let (store, ears) = open()
        store.startTrial()
        try await wait("the answer", ears) { ears.kinds.contains(4) }
        XCTAssertEqual(ears.owns, false)
        let start = try XCTUnwrap(ears.trial)
        XCTAssertEqual(start, Date().timeIntervalSince1970, accuracy: 60)
        // Another start, and a computer that knows nothing yet.
        XCTAssertEqual(open().1.trial, start)
        defaults.removePersistentDomain(forName: suite)
        let (again, other) = open()
        try await ask(again, "the date from the store", other) { other.trial == start }
        again.startTrial()
        try await wait("the second answer", other) { other.kinds.contains { $0 > 3 } }
        XCTAssertEqual(other.trial, start)
    }

    func testAPurchaseCountsAtOnceAndAfterARestart() async throws {
        let (store, ears) = open()
        store.buy()
        try await wait("the answer", ears) { ears.kinds.contains(4) }
        XCTAssertEqual(ears.owns, true)
        // The access comes before the end of the request.
        XCTAssertLessThan(ears.kinds.firstIndex(of: 1)!, ears.kinds.firstIndex(of: 4)!)
        // The first word of the next start, before the store has said anything.
        XCTAssertEqual(open().1.kinds, [1])
        // A new computer with the same account.
        defaults.removePersistentDomain(forName: suite)
        let (another, other) = open()
        XCTAssertEqual(other.owns, false)
        try await ask(another, "the purchase", other) { other.owns == true }
    }

    func testARefundTakesEverythingBack() async throws {
        let (store, ears) = open()
        store.buy()
        try await wait("the answer", ears) { ears.kinds.contains(4) }
        let id = try XCTUnwrap(session.allTransactions().first?.identifier)
        try session.refundTransaction(identifier: id)
        try await wait("the refund", ears) { ears.owns == false }
        XCTAssertEqual(open().1.kinds, [0])
        withExtendedLifetime(store) {}
    }

    func testARefundWhileViaretoDidNotRunCountsAtTheNextStart() async throws {
        let transaction = try await session.buyProduct(identifier: Products.full)
        await transaction.finish()
        try session.refundTransaction(identifier: UInt(transaction.id))
        Memory(defaults: defaults).full = Date()
        let (store, ears) = open()
        XCTAssertEqual(ears.owns, true)
        try await wait("the refund", ears) { ears.owns == false }
        withExtendedLifetime(store) {}
    }

    func testAnApprovalComesLater() async throws {
        session.askToBuyEnabled = true
        let (store, ears) = open()
        store.buy()
        try await wait("the answer", ears) { ears.kinds.contains { $0 > 3 } }
        XCTAssertEqual(ears.kinds.last, 6, ears.all)
        XCTAssertEqual(ears.owns, false)
        let id = try XCTUnwrap(session.allTransactions().first?.identifier)
        try session.approveAskToBuyTransaction(identifier: id)
        try await wait("the approval", ears) { ears.owns == true }
        withExtendedLifetime(store) {}
    }

    func testAFailureIsSaidAndGivesNothing() async throws {
        let (store, ears) = open()
        // A lost network would block the local store for every later purchase.
        try await session.setSimulatedError(.purchase(.purchaseNotAllowed), forAPI: .purchase)
        store.buy()
        try await wait("the answer", ears) { ears.kinds.contains { $0 > 3 } }
        XCTAssertEqual(ears.kinds.last, 8)
        XCTAssertFalse(try XCTUnwrap(ears.heard.last?.text).isEmpty)
        XCTAssertEqual(ears.owns, false)
    }

    func testWithoutProductsThereIsNoPriceAndAReason() async throws {
        let (store, ears) = open()
        try await session.setSimulatedError(.generic(.networkError(URLError(.notConnectedToInternet))), forAPI: .loadProducts)
        store.askForPrice()
        try await wait("the answer", ears) { ears.kinds.contains(3) }
        XCTAssertNotNil(ears.heard.first { $0.kind == 3 }?.text, ears.all)
    }

    func testAnEmptyStoreTakesNothingFromSomebodyWhoHasPaid() async throws {
        let week: TimeInterval = 7 * 24 * 60 * 60
        for (age, owns) in [(week, true), (Memory.patience + week, false)] {
            Memory(defaults: defaults).full = Date(timeIntervalSinceNow: -age)
            let (store, ears) = open()
            XCTAssertEqual(ears.owns, true)
            // The word after the look into the store.
            try await wait("the store", ears) { ears.kinds.count > 1 }
            XCTAssertEqual(ears.owns, owns)
            withExtendedLifetime(store) {}
        }
    }
}

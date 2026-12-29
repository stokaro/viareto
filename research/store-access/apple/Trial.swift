// The only source of transactions in this host is the local StoreKitTest
// session. Never call Product.purchase() or AppStore.sync() here.
import Foundation
import StoreKit
import StoreKitTest
import XCTest

final class Trial: XCTestCase {
    let product = "org.example.access.localtest"

    enum Failure: Error {
        case wrongHost, wrongProduct, unverified, missing, stillActive
    }

    /// The delivery check an application can make without any purchase prompt.
    func ownsProduct() async throws -> Bool {
        for await result in Transaction.currentEntitlements {
            guard case .verified(let transaction) = result else { throw Failure.unverified }
            guard transaction.environment == .xcode else { throw Failure.wrongHost }
            if transaction.productID == product,
               transaction.productType == .nonConsumable,
               transaction.revocationDate == nil {
                return true
            }
        }
        return false
    }

    func waitForAccess(_ expected: Bool) async throws {
        for _ in 0..<50 {
            if try await ownsProduct() == expected { return }
            try await Task.sleep(for: .milliseconds(100))
        }
        throw expected ? Failure.missing : Failure.stillActive
    }

    @MainActor
    func testLocalAccess() async throws {
        guard let host = Bundle.main.bundleIdentifier,
              host.hasPrefix("org.example.viareto.test."),
              let file = Bundle.main.url(forResource: "Local", withExtension: "storekit") else {
            throw Failure.wrongHost
        }
        let store = try SKTestSession(contentsOf: file)
        store.resetToDefaultState()
        store.disableDialogs = true
        guard store.allTransactions().isEmpty else { throw Failure.wrongHost }
        // A purchase initiated immediately at launch may already appear in
        // currentEntitlements before an observer sees its first update.
        let listening = expectation(description: "Listener started")
        let revoked = expectation(description: "The store reported a refund")
        var observed: UInt64?
        var refunded: UInt64?
        let listener = Task { @MainActor in
            var updates = Transaction.updates.makeAsyncIterator()
            listening.fulfill()
            while let event = await updates.next() {
                guard case .verified(let transaction) = event,
                      transaction.environment == .xcode,
                      transaction.productID == product,
                      transaction.productType == .nonConsumable else {
                    XCTFail("Unexpected update in the local test session")
                    return
                }
                if transaction.revocationDate != nil {
                    refunded = transaction.id
                    revoked.fulfill()
                    return
                }
                observed = transaction.id
            }
        }
        defer { listener.cancel() }
        await fulfillment(of: [listening], timeout: 5)
        try await waitForAccess(false)
        let purchase = try await store.buyProduct(identifier: product)
        guard purchase.environment == .xcode,
              purchase.productID == product,
              purchase.productType == .nonConsumable else {
            throw Failure.wrongProduct
        }
        let id = UInt(purchase.id)
        defer { try? store.deleteTransaction(identifier: id) }
        guard store.allTransactions().count == 1 else { throw Failure.missing }
        try await waitForAccess(true)
        await purchase.finish()
        try await waitForAccess(true)
        print("Verified a local non-consumable before and after finishing.")

        try store.refundTransaction(identifier: id)
        guard let returned = store.allTransactions().first,
              returned.identifier == id,
              returned.cancelDate != nil else { throw Failure.stillActive }
        await fulfillment(of: [revoked], timeout: 5)
        XCTAssertEqual(refunded, purchase.id)
        if let observed { XCTAssertEqual(observed, purchase.id) }
        print("Observed the purchase on the update stream:", observed != nil)
        try await waitForAccess(false)
        print("The simulated refund removed the entitlement.")
    }
}

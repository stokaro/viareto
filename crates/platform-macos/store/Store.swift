// The App Store, for the edition that it sells.
//
// StoreKit 2 has no interface for another language. The application finds this
// class by its name, see src/native/store.rs, and only the build for the store
// has it. The class knows no link, no browser and no setting.

import AppKit
import StoreKit

/// What the application hears. The numbers are those of src/native/store.rs.
private enum News: Int {
    case free, full, price, noPrice, done, canceled, approval, nothing, failed
}

/// The products in App Store Connect. Both are non-consumable. The trial costs
/// nothing, and the date of its purchase is the beginning of the 14 days.
enum Products {
    static let full = "com.stokaro.viareto.full"
    static let trial = "com.stokaro.viareto.trial"
}

@objc(ViaretoStore)
@MainActor
final class Store: NSObject {
    typealias Tell = (Int, String?, Double) -> Void

    private let tell: Tell
    private let memory: Memory
    private var products: [String: Product] = [:]
    private var updates: Task<Void, Never>?

    @objc convenience init(tell: @escaping Tell) {
        self.init(defaults: .standard, tell: tell)
    }

    init(defaults: UserDefaults, tell: @escaping Tell) {
        self.tell = tell
        memory = Memory(defaults: defaults)
        super.init()
        // Before the first link. The store itself can take a moment.
        report()
        updates = Task { [weak self] in
            // Refunds, approvals and purchases on another Mac.
            for await change in Transaction.updates {
                guard case .verified(let transaction) = change else { continue }
                self?.take(transaction)
                self?.report()
                await transaction.finish()
            }
        }
        Task { [weak self] in
            await self?.look()
            self?.report()
        }
    }

    deinit { updates?.cancel() }

    // What the settings ask for. Only these can open a window of the store.

    /// The settings are open. The store has had time since the start, so this
    /// also finds a purchase that it did not know then.
    @objc func askForPrice() {
        Task {
            await look()
            report()
            do {
                products = [:]
                say(.price, try await product(Products.full).displayPrice)
            } catch {
                say(.noPrice, reason(error))
            }
        }
    }

    @objc func startTrial() { purchase(Products.trial) }

    @objc func buy() { purchase(Products.full) }

    @objc func restore() {
        Task {
            do {
                // The user may have to sign in.
                try await AppStore.sync()
                await look()
                report()
                say(memory.ownsFull ? .done : .nothing)
            } catch {
                fail(error)
            }
        }
    }

    private func purchase(_ id: String) {
        Task {
            do {
                switch try await purchase(product(id)) {
                case .success(.verified(let transaction)):
                    take(transaction)
                    report()
                    await transaction.finish()
                    say(.done)
                case .success(.unverified(_, let error)):
                    fail(error)
                case .userCancelled:
                    say(.canceled)
                case .pending:
                    say(.approval)
                @unknown default:
                    say(.failed)
                }
            } catch {
                fail(error)
            }
        }
    }

    /// The store refuses a purchase that has no window to belong to.
    private func purchase(_ product: Product) async throws -> Product.PurchaseResult {
        let window = NSApp.keyWindow ?? NSApp.mainWindow ?? NSApp.windows.first(where: \.isVisible)
        if #available(macOS 15.2, *), let window {
            return try await product.purchase(confirmIn: window)
        }
        return try await product.purchase()
    }

    private func product(_ id: String) async throws -> Product {
        if let known = products[id] { return known }
        for product in try await Product.products(for: [Products.full, Products.trial]) {
            products[product.id] = product
        }
        guard let product = products[id] else { throw NotOffered() }
        return product
    }

    // What the account has.

    /// Reads what macOS knows about both products, also without a network.
    private func look() async {
        for id in [Products.full, Products.trial] {
            // An answer that is empty or not verified proves nothing.
            guard case .verified(let transaction) = await Transaction.latest(for: id) else {
                continue
            }
            take(transaction)
        }
        memory.forgetWhatIsOld()
    }

    private func take(_ transaction: Transaction) {
        let isValid = transaction.revocationDate == nil
        switch transaction.productID {
        case Products.full: memory.full = isValid ? Date() : nil
        // A trial that was taken back has still been used.
        case Products.trial: memory.trial = transaction.originalPurchaseDate
        default: break
        }
    }

    private func report() {
        say(
            memory.ownsFull ? .full : .free, nil,
            at: memory.trial?.timeIntervalSince1970 ?? 0)
    }

    private func say(_ news: News, _ text: String? = nil, at moment: Double = 0) {
        tell(news.rawValue, text, moment)
    }

    private func fail(_ error: Error) {
        if case StoreKitError.userCancelled = error {
            say(.canceled)
        } else {
            say(.failed, reason(error))
        }
    }

    /// Nothing when the store does not know the product.
    private func reason(_ error: Error) -> String? {
        error is NotOffered ? nil : error.localizedDescription
    }
}

private struct NotOffered: Error {}

/// The last verified answer. A paid copy starts with it instead of the free mode,
/// because a link can be the reason of the start and does not wait. The settings
/// of the user do not have it, so a reset or an import changes nothing here.
@MainActor
struct Memory {
    /// StoreKit can come back empty without a reason, for example while nobody
    /// is signed in. Somebody who has paid keeps everything for this long.
    static let patience: TimeInterval = 30 * 24 * 60 * 60

    let defaults: UserDefaults

    /// When the store confirmed the purchase the last time.
    var full: Date? {
        get { defaults.object(forKey: "store.full") as? Date }
        nonmutating set { defaults.set(newValue, forKey: "store.full") }
    }

    /// When the trial began.
    var trial: Date? {
        get { defaults.object(forKey: "store.trial") as? Date }
        nonmutating set { defaults.set(newValue, forKey: "store.trial") }
    }

    var ownsFull: Bool { full != nil }

    func forgetWhatIsOld() {
        if let full, Date().timeIntervalSince(full) > Memory.patience {
            self.full = nil
        }
    }
}

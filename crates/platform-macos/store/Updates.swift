// Download edition only. Sparkle looks for a new version, verifies it with the
// public key in Info.plist, shows what is new and installs it. The feed, the key
// and every restriction are in Info.plist, see xtask/src/sparkle.rs.
import AppKit
import Sparkle

@objc(ViaretoUpdates)
@MainActor
final class Updates: NSObject, SPUUpdaterDelegate, @preconcurrency SPUStandardUserDriverDelegate {
    typealias Tell = (Int, String?, Double) -> Void
    private enum News: Int {
        case manual = 0, automatic = 1, available = 2, settled = 3, failed = 4
    }

    /// A click can start Viareto. Its picker comes before any question of the
    /// updater, so Sparkle begins when the user has had time to answer.
    private static let pause: TimeInterval = 60

    private let busy: () -> Bool
    private let tell: Tell
    private var controller: SPUStandardUpdaterController?
    private var observer: NSKeyValueObservation?
    private var later: Timer?
    private var relaunch: Timer?
    private var isStarted = false

    @objc(initWithBusy:tell:)
    init(busy: @escaping () -> Bool, tell: @escaping Tell) {
        self.busy = busy
        self.tell = tell
        super.init()
        let controller = SPUStandardUpdaterController(
            startingUpdater: false, updaterDelegate: self, userDriverDelegate: self)
        self.controller = controller
        // It is also reported at once, before the settings can be open.
        observer = controller.updater.observe(\.automaticallyChecksForUpdates, options: [.initial]) {
            [weak self] _, _ in
            MainActor.assumeIsolated { self?.sayChecks() }
        }
        later = Self.every(Self.pause) { [weak self] in
            guard let self, !self.busy() else { return }
            self.start()
        }
    }

    @objc func check() {
        start()
        if isStarted { controller?.checkForUpdates(nil) }
    }

    @objc func setAutomatic(_ on: Bool) {
        start()
        controller?.updater.automaticallyChecksForUpdates = on
    }

    private func start() {
        guard !isStarted, let updater = controller?.updater else { return }
        later?.invalidate()
        later = nil
        do {
            try updater.start()
            isStarted = true
        } catch {
            tell(News.failed.rawValue, error.localizedDescription, 0)
        }
    }

    private func sayChecks() {
        guard let updater = controller?.updater else { return }
        let news = updater.automaticallyChecksForUpdates ? News.automatic : .manual
        tell(news.rawValue, nil, updater.lastUpdateCheckDate?.timeIntervalSince1970 ?? 0)
    }

    /// Also while a menu or a window of the system is open.
    private static func every(_ seconds: TimeInterval, _ work: @escaping @MainActor () -> Void) -> Timer {
        let timer = Timer(timeInterval: seconds, repeats: true) { _ in
            MainActor.assumeIsolated(work)
        }
        RunLoop.main.add(timer, forMode: .common)
        return timer
    }

    // MARK: The updater

    /// Sparkle asks once, on a later start than the first one. Without an
    /// answer it asks at the next start.
    func updaterShouldPromptForPermissionToCheck(forUpdates updater: SPUUpdater) -> Bool {
        !busy()
    }

    /// The user has agreed to the new version, but a link still waits for its
    /// answer. Viareto ends after that.
    func updater(
        _ updater: SPUUpdater, shouldPostponeRelaunchForUpdate item: SUAppcastItem,
        untilInvokingBlock installHandler: @escaping () -> Void
    ) -> Bool {
        guard busy() else { return false }
        relaunch?.invalidate()
        relaunch = Self.every(1) { [weak self] in
            guard let self, !self.busy() else { return }
            self.relaunch?.invalidate()
            self.relaunch = nil
            installHandler()
        }
        return true
    }

    /// The time of the check, also while the window with its answer is open.
    func updater(_ updater: SPUUpdater, didFinishLoading appcast: SUAppcast) {
        sayChecks()
    }

    func updater(
        _ updater: SPUUpdater, didFinishUpdateCycleFor updateCheck: SPUUpdateCheck, error: (any Error)?
    ) {
        sayChecks()
    }

    // MARK: Its windows

    var supportsGentleScheduledUpdateReminders: Bool { true }

    /// Viareto has no Dock icon and is not in front when a check finds
    /// something. The menu and a notice say so, and the window waits for the user.
    func standardUserDriverShouldHandleShowingScheduledUpdate(
        _ update: SUAppcastItem, andInImmediateFocus immediateFocus: Bool
    ) -> Bool {
        false
    }

    func standardUserDriverWillHandleShowingUpdate(
        _ handleShowingUpdate: Bool, forUpdate update: SUAppcastItem, state: SPUUserUpdateState
    ) {
        guard !handleShowingUpdate else { return }
        tell(News.available.rawValue, update.displayVersionString, 0)
    }

    func standardUserDriverDidReceiveUserAttention(forUpdate update: SUAppcastItem) {
        tell(News.settled.rawValue, nil, 0)
    }

    func standardUserDriverWillFinishUpdateSession() {
        tell(News.settled.rawValue, nil, 0)
    }
}

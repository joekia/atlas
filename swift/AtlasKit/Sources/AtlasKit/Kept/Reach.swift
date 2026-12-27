import CryptoKit
import Foundation
import Network
import Observation

/// How a song comes over the line: the file as it is, or Opus at 320, which is about a third of it.
enum Form: String, Codable, Sendable { case raw, small }

/// What the line goes over. A Wi-Fi is told from another by a mark that stands for its router: iOS tells no app the name
/// without asking where you are.
enum Reach: Equatable, Sendable {
    case none, cellular, wifi(String)

    /// The way over this line, and whether the listener has to be asked first. Until there is an answer the small one goes.
    func way(_ answers: [String: Form]) -> (way: Form, asks: Bool) {
        switch self {
        case .none, .cellular: (.small, false)
        case .wifi(let mark): answers[mark].map { ($0, false) } ?? (.small, true)
        }
    }

    /// Nothing of the router's address can be read off it.
    static func mark(_ gateways: [String]) -> String {
        SHA256.hash(data: Data(gateways.sorted().joined(separator: " ").utf8)).prefix(8).map { String(format: "%02x", $0) }.joined()
    }
}

/// Watches what the line goes over. Tailscale lies over both, so Wi-Fi and cellular are looked at each by itself.
@MainActor
final class ReachWatch {
    private let all = NWPathMonitor(), wifi = NWPathMonitor(requiredInterfaceType: .wifi)
    private var paths: (all: NWPath?, wifi: NWPath?)
    private let changed: (Reach) -> Void

    init(_ changed: @escaping (Reach) -> Void) {
        self.changed = changed
        all.pathUpdateHandler = { [weak self] path in MainActor.assumeIsolated { self?.paths.all = path; self?.look() } }
        wifi.pathUpdateHandler = { [weak self] path in MainActor.assumeIsolated { self?.paths.wifi = path; self?.look() } }
        all.start(queue: .main)
        wifi.start(queue: .main)
    }
    isolated deinit { all.cancel(); wifi.cancel() }

    private func look() {
        guard let all = paths.all, let wifi = paths.wifi else { return }
        // Another phone's hotspot is a Wi-Fi that costs somebody's data.
        if wifi.status == .satisfied, !wifi.isExpensive { return changed(.wifi(Reach.mark(wifi.gateways.map { "\($0)" }))) }
        changed(all.status == .satisfied ? all.usesInterfaceType(.wiredEthernet) ? .wifi("wire") : .cellular : .none)
    }
}

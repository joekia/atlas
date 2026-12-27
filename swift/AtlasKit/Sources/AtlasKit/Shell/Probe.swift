import Foundation
import QuartzCore

/// How long the main thread is held by a piece of work. Only a trial build looks; in the app itself this does nothing.
enum Probe {
    #if ATLAS_TRIAL
    nonisolated(unsafe) static var took: [(what: String, at: Double, ms: Double)] = []
    static func time<Out>(_ what: String, _ work: () -> Out) -> Out {
        let from = CACurrentMediaTime(), out = work(), ms = (CACurrentMediaTime() - from) * 1000
        if Thread.isMainThread, ms > 1, took.count < 5000 { took.append((what, from * 1000, ms)) }
        return out
    }
    #else
    @inline(__always) static func time<Out>(_ what: String, _ work: () -> Out) -> Out { work() }
    #endif
}

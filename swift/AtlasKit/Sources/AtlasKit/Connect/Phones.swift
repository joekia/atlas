import Foundation

/// An ATLAS: what it was built from and when that was written, in seconds since 1970, and what it is called.
struct Build: Codable, Equatable, Sendable {
    var commit: String
    var written: Double
    var version: String?
    /// The update it came with. Only the Mac that brings it knows that, and writes it into the app.
    var number: Int?
}

/// What a device says of its ATLAS over Connect (`connect_app`). Atlas passes it on and does not read it.
struct About: Codable, Equatable, Sendable {
    /// How a phone's update goes, as the Mac says it: "installs" or "failed", with why.
    struct Way: Codable, Equatable, Sendable { var state: String; var why: String? }
    var commit: String?, written: Double?
    /// When the signature ends: a free Apple account signs for seven days, and after that the app does not open.
    var until: Double?
    /// "iPhone19,2". The Mac finds the phone by it.
    var model: String?
    var front: Bool?
    /// It plays, or is on the screen. Of a phone that is away this is the last that is known.
    var busy: Bool?
    var brings: Build?
    var phones: [String: Way]?
}

/// The Mac's part in keeping the iPhone and iPad up to date (Joey, Dec 29, 2026). They say over Connect which ATLAS they have. This
/// Mac has the newest one for them in its Resources, signs it with Xcode's account and installs it over the network: by itself, but
/// never on a phone that plays or has ATLAS on its screen, or when the phone asks. It also installs the same one anew before the
/// signature ends. It installs only once that is switched on (Joey, Dec 29: "The update screen, not OTA"), and never without Xcode.
/// It always says which ATLAS is the newest, so that a phone can show that there is one.
@MainActor @Observable
final class Phones {
    struct Known: Codable, Equatable, Sendable {
        var name: String
        var about: About
        /// When this Mac put on it what stands in `about`. Until the phone has said something since, that is what counts.
        var given: Double?
    }
    typealias Runs = @Sendable ([String]) async -> (ok: Bool, said: String)

    /// The newest that this Mac knows of: its own.
    private(set) var build: Build?
    /// It has Xcode, an account that signs, and an ATLAS for the phone in it.
    private(set) var can = false
    var puts: Bool { isOn && can }
    private(set) var ways: [String: About.Way] = [:]
    /// Atlas forgets a phone that is away when it starts again, and after a week. The end of a signature has to be known all the same.
    @ObservationIgnored private(set) var known: [String: Known]
    var isOn: Bool { didSet { UserDefaults.standard.set(isOn ? "on" : "off", forKey: "phones-update"); says(); looks() } }

    @ObservationIgnored private var list: ConnectModel.List?
    @ObservationIgnored private var works = false
    /// The last one that was begun by itself.
    @ObservationIgnored private(set) var job: Task<Void, Never>?
    /// Before then it is not tried again by itself.
    @ObservationIgnored private var rests: [String: Double] = [:]
    @ObservationIgnored private var ticks: Task<Void, Never>?
    /// Runs put.sh with these words. A test answers by itself, and so do the rest.
    @ObservationIgnored var runs: Runs
    @ObservationIgnored var tells: (Json) -> Void = { _ in }
    @ObservationIgnored var asks: () async -> ConnectModel.List? = { nil }
    @ObservationIgnored var notes: (String) -> Void = { _ in }
    @ObservationIgnored var now: () -> Double = { Date.now.timeIntervalSince1970 }
    @ObservationIgnored var keeps: ([String: Known]) -> Void = { if let bytes = try? JSONEncoder().encode($0) { UserDefaults.standard.set(bytes, forKey: "phones-known") } }

    static let day = 86_400.0
    /// With less than this left the same ATLAS is put on anew.
    static let early = 2 * day

    init(known: [String: Known]? = nil) {
        self.known = known ?? UserDefaults.standard.data(forKey: "phones-known").flatMap { try? JSONDecoder().decode([String: Known].self, from: $0) } ?? [:]
        isOn = UserDefaults.standard.string(forKey: "phones-update") == "on"
        runs = { _ in (false, "") }
    }

    /// From now on this Mac brings this one, when it can.
    func begins(_ build: Build) async {
        self.build = build
        says()
        can = await runs(["can"]).ok
        says()
        looks()
        ticks = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(600))
                self?.looks()
            }
        }
    }

    /// The number this Mac's own update has is known a while after the start.
    func numbered(_ number: Int?) {
        guard let number, build != nil, build?.number != number else { return }
        build?.number = number
        says()
    }

    func took(_ list: ConnectModel.List) {
        self.list = list
        let was = known
        for device in list.devices where ["iphone", "ipad"].contains(device.kind ?? "") && device.device != list.me {
            if let about = device.about, about.commit != nil, !isOld(about, of: device) { known[device.device] = Known(name: device.called, about: about) }
        }
        if known != was { keeps(known) }
        // It has what it was to get: nothing more to say of it.
        for (id, way) in ways where way.state == "failed" && known[id].map({ !needs($0.about) }) ?? true { ways[id] = nil; says() }
        looks()
    }

    /// What Atlas has of it is from before this Mac put a new one on it: the app has not been opened since. Taken for new, the same
    /// one would be put on again and again.
    private func isOld(_ about: About, of device: ConnectModel.Device) -> Bool {
        guard let known = known[device.device], let given = known.given else { return false }
        if !device.isHere { return device.away.map { now() - $0 / 1000 < given } ?? true }
        // Atlas holds a phone for here a while after its app was closed by the install.
        let less = (about.written ?? 0) < (known.about.written ?? 0) || (about.until ?? .infinity) < (known.about.until ?? 0) - 60
        return less && now() - given < 120
    }

    /// Behind, or with a signature that soon ends. One that is newer than this Mac's is left alone.
    func needs(_ about: About) -> Bool {
        guard let build, let written = about.written, written <= build.written else { return false }
        return written < build.written || about.until.map { $0 - now() < Self.early } ?? false
    }

    /// Nothing is taken from anybody by installing now. Closed is the best time.
    func isFree(_ id: String) -> Bool {
        guard let list, list.on == true else { return false }
        // The signature has ended: it does not open any more, so nobody uses it.
        if let until = known[id]?.about.until, until < now() { return true }
        guard let device = list.devices.first(where: { $0.device == id }), device.isHere else { return known[id]?.about.busy != true }
        return !device.goes && device.about?.front != true
    }

    /// The first that needs one and can have it now.
    private func looks() {
        guard puts, build != nil, !works else { return }
        guard let id = known.keys.sorted().first(where: { needs(known[$0]!.about) && (rests[$0] ?? 0) <= now() && alike($0).allSatisfy(isFree) }) else { return }
        job = Task { await puts(id, asked: false) }
    }

    /// The Mac knows a phone by its model only, so two of one model get it together.
    private func alike(_ id: String) -> [String] { known.keys.filter { $0 == id || known[$0]?.about.model == known[id]?.about.model } }

    /// A phone asks for it (`bring`).
    func brings(to id: String) { Task { await puts(id, asked: true) } }

    func puts(_ id: String, asked: Bool) async {
        guard puts, let build, !works, let phone = known[id], let model = phone.about.model else { return }
        works = true
        defer { works = false; looks() }
        if asked { way(id, .init(state: "installs")) }
        // What the list says may be old by now.
        if let list = await asks() { took(list) }
        let plays = list?.devices.contains { alike(id).contains($0.device) && $0.goes } ?? true
        guard list?.on == true, asked ? !plays : alike(id).allSatisfy(isFree) else {
            if asked { way(id, .init(state: "failed", why: "Music is playing. Pause it, and press Update again.")) }
            return
        }
        way(id, .init(state: "installs"))
        notes("phones: \(phone.name) gets \(build.commit.prefix(7))\(asked ? ", it asked" : "")")
        let done = await runs(["put", model] + (build.number.map { ["\($0)"] } ?? []))
        guard done.ok else {
            notes("phones: \(phone.name) did not get it. \(done.said)")
            // A phone lies locked most of the time. That is nothing to tell somebody who asked for nothing, and it is tried again soon.
            let isLocked = done.said.contains("locked")
            rests[id] = now() + (isLocked ? 600 : 1800)
            return way(id, isLocked && !asked ? nil : .init(state: "failed", why: done.said.isEmpty ? "It did not work." : done.said))
        }
        notes("phones: \(phone.name) has it")
        for id in alike(id) {
            guard var one = known[id] else { continue }
            (one.about.commit, one.about.written, one.about.until, one.about.busy) = (build.commit, build.written, Double(done.said) ?? now() + 5 * Self.day, false)
            one.given = now()
            known[id] = one
            rests[id] = now() + 1800
        }
        keeps(known)
        way(id, nil)
        if asked { _ = await runs(["open", model]) }
    }

    private func way(_ id: String, _ way: About.Way?) {
        guard ways[id] != way else { return }
        ways[id] = way
        says()
    }

    private func says() {
        guard let build else { return }
        // With `phones` in it Connect takes the press "bring".
        tells(.written(About(brings: build, phones: puts ? ways : nil)))
    }

    #if os(macOS)
    /// put.sh in this app's Resources. Its last line is what it has to say.
    static func script(_ words: [String]) async -> (ok: Bool, said: String) {
        guard let script = Bundle.main.url(forResource: "put", withExtension: "sh") else { return (false, "") }
        return await withCheckedContinuation { goesOn in
            DispatchQueue.global(qos: .utility).async {
                let process = Process(), pipe = Pipe()
                (process.executableURL, process.arguments) = (URL(filePath: "/bin/bash"), [script.path(percentEncoded: false)] + words)
                (process.standardOutput, process.standardError, process.standardInput) = (pipe, pipe, FileHandle.nullDevice)
                do { try process.run() } catch { return goesOn.resume(returning: (false, "")) }
                let said = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
                process.waitUntilExit()
                goesOn.resume(returning: (process.terminationStatus == 0, said.split(separator: "\n").last.map(String.init) ?? ""))
            }
        }
    }
    #endif
}

extension ConnectModel.Device {
    var about: About? { app?.read() }
}

extension Json {
    static func written(_ value: some Encodable) -> Json { (try? JSONEncoder().encode(value)).flatMap { try? JSONDecoder().decode(Json.self, from: $0) } ?? .none }
}

#if os(iOS)
import UIKit

extension About {
    /// This phone's own.
    @MainActor static func mine(plays: Bool) -> About {
        let front = !Sight.shared.isOut
        return About(commit: Start.commit, written: Start.written.map { Double($0) / 1000 }, until: ends, model: model, front: front, busy: front || plays)
    }
    /// Apple's file beside the app says it, between the bytes of a signature.
    private static let ends: Double? = {
        guard let file = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"), let bytes = try? Data(contentsOf: file),
              let from = bytes.range(of: Data("<?xml".utf8)), let to = bytes.range(of: Data("</plist>".utf8)), from.lowerBound < to.upperBound,
              let words = try? PropertyListSerialization.propertyList(from: bytes[from.lowerBound..<to.upperBound], format: nil) as? [String: Any] else { return nil }
        return (words["ExpirationDate"] as? Date)?.timeIntervalSince1970
    }()
    private static let model: String = {
        var about = utsname()
        uname(&about)
        return withUnsafeBytes(of: &about.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }()
}
#endif

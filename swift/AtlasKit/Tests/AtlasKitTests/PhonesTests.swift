import Foundation
import Testing
@testable import AtlasKit

/// The Mac keeps the iPhone and iPad up to date. No phone is there: what put.sh would do is only written down.
@MainActor @Suite struct PhonesTests {
    static let now = 1_798_500_000.0
    let build = Build(commit: String(repeating: "b", count: 40), written: 2_000, version: "0.2.0", number: 9)
    @MainActor final class Bench {
        var ran: [[String]] = [], said: [About] = [], kept = 0, list: ConnectModel.List?, answer: (Bool, String) = (true, "\(PhonesTests.now + 7 * Phones.day)")
    }

    private func phones(_ bench: Bench, known: [String: Phones.Known] = [:]) async -> Phones {
        let phones = Phones(known: known)
        #expect(!phones.isOn, "it installs nothing until it is switched on")
        defer { phones.isOn = true; UserDefaults.standard.removeObject(forKey: "phones-update") }
        phones.runs = { words in await MainActor.run { bench.ran.append(words); return words[0] == "put" ? bench.answer : (true, "") } }
        phones.tells = { if let about: About = $0.read() { bench.said.append(about) } }
        phones.asks = { bench.list }
        (phones.now, phones.keeps) = ({ Self.now }, { _ in bench.kept += 1 })
        await phones.begins(build)
        return phones
    }

    private func phone(_ id: String = "phone-01", written: Double = 1_000, days: Double = 6, here: Bool = true, playing: Bool = false, front: Bool = false, model: String = "iPhone19,2", busy: Bool? = nil) -> ConnectModel.Device {
        var device = ConnectModel.Device(device: id, here: here, name: "iPhone", kind: "iphone", playing: here ? playing : nil)
        if playing { device.song = .init(id: "s-1") }
        device.app = .written(About(commit: "old", written: written, until: Self.now + days * Phones.day, model: model, front: front, busy: busy ?? (front || playing)))
        return device
    }
    private func list(_ devices: ConnectModel.Device..., on: Bool = true) -> ConnectModel.List { .init(me: "mac-0001", name: "MacBook", on: on, devices: devices) }

    private func settles(_ phones: Phones, _ bench: Bench, _ list: ConnectModel.List) async -> [[String]] {
        bench.ran = []
        bench.list = list
        phones.took(list)
        // One that is done may have begun the next.
        var done: Task<Void, Never>?
        while let job = phones.job, job != done { await job.value; done = job }
        return bench.ran.filter { $0[0] != "can" }
    }

    @Test func onePhoneThatIsBehindGetsItByItself() async {
        let bench = Bench(), phones = await phones(bench)
        #expect(bench.said.last?.brings == build)
        #expect(await settles(phones, bench, list(phone())) == [["put", "iPhone19,2", "9"]])
        #expect(bench.said.contains { $0.phones?["phone-01"]?.state == "installs" } && phones.ways.isEmpty)
        // It is not put on over and over while the phone has not said yet that it has it.
        #expect(await settles(phones, bench, list(phone())) == [])
    }

    /// Joey's iPad, December 29: it had the new one, and what Atlas still had of it was from before.
    @Test func whatAPhoneSaidBeforeItGotItIsOld() async {
        let bench = Bench(), phones = await phones(bench)
        var clock = Self.now
        phones.now = { clock }
        var gone = phone(here: false)
        gone.away = 3_600_000
        #expect(await settles(phones, bench, list(gone)) == [["put", "iPhone19,2", "9"]])
        // Hours later nobody has opened ATLAS there: it is not put on again.
        clock += 4 * 3600
        gone.away = 5 * 3_600_000
        #expect(await settles(phones, bench, list(gone)) == [] && phones.known["phone-01"]?.about.written == build.written)
        // Atlas still holds it for here, just after the install.
        clock = Self.now + 30
        #expect(await settles(phones, bench, list(phone())) == [] && phones.known["phone-01"]?.about.written == build.written)
        // It was opened since, and says that it is still the old one: then that is so.
        clock = Self.now + 4 * 3600
        gone.away = 60_000
        #expect(await settles(phones, bench, list(gone)) == [["put", "iPhone19,2", "9"]])
        clock += 3600
        #expect(await settles(phones, bench, list(phone(written: 2_000))) == [] && phones.known["phone-01"]?.given == nil)
    }

    @Test func aLockedPhoneIsTriedAgainSoonAndSaysNothing() async {
        let bench = Bench(), phones = await phones(bench)
        var clock = Self.now
        phones.now = { clock }
        bench.answer = (false, "The phone is locked. Unlock it, and it goes on.")
        #expect(await settles(phones, bench, list(phone())).count == 1 && phones.ways.isEmpty)
        clock += 300
        #expect(await settles(phones, bench, list(phone())) == [])
        clock += 301
        bench.answer = (true, "\(Self.now + 7 * Phones.day)")
        #expect(await settles(phones, bench, list(phone())).count == 1)
        // Somebody who pressed Update is told.
        bench.answer = (false, "The phone is locked. Unlock it, and it goes on.")
        await phones.puts("phone-01", asked: true)
        #expect(phones.ways["phone-01"]?.state == "failed")
    }

    @Test func neverWhilePlayingOrOnTheScreen() async {
        let bench = Bench(), phones = await phones(bench)
        #expect(await settles(phones, bench, list(phone(playing: true))) == [])
        #expect(await settles(phones, bench, list(phone(front: true))) == [])
        #expect(await settles(phones, bench, list(phone(), on: false)) == [], "nobody can say whether it plays")
        // Gone while it played: it may still, where Atlas can't be asked.
        #expect(await settles(phones, bench, list(phone(here: false, busy: true))) == [])
        // Two of one model can't be told apart, so both have to be free.
        #expect(await settles(phones, bench, list(phone(), phone("phone-02", playing: true))) == [])
        #expect(await settles(phones, bench, list(phone(here: false, busy: false))) .isEmpty, "the other one of that model still counts as playing")
        phones.isOn = false
        defer { UserDefaults.standard.removeObject(forKey: "phones-update") }
        #expect(await settles(phones, bench, list(phone(), phone("phone-02"))) == [])
        await phones.puts("phone-01", asked: true)
        #expect(bench.ran.isEmpty && bench.said.last == About(brings: build), "it says that there is one, and takes no press")
    }

    @Test func theNewestIsLeftAloneUntilItsSignatureEnds() async {
        let bench = Bench(), phones = await phones(bench)
        #expect(await settles(phones, bench, list(phone(written: 2_000))) == [])
        #expect(await settles(phones, bench, list(phone(written: 3_000, days: 1))) == [], "a newer one than this Mac has is not taken back")
        #expect(await settles(phones, bench, list(phone(written: 2_000, days: 1.5))) == [["put", "iPhone19,2", "9"]])
    }

    /// Atlas was started again and knows nothing of a phone that is closed.
    @Test func theMacRemembersAPhoneThatAtlasForgot() async {
        let bench = Bench(), about = About(commit: "same", written: 2_000, until: Self.now + 3 * Phones.day, model: "iPhone19,2", busy: true)
        let phones = await phones(bench, known: ["phone-01": .init(name: "iPhone", about: about)])
        #expect(await settles(phones, bench, list()) == [])
        phones.now = { Self.now + 4 * Phones.day }
        #expect(await settles(phones, bench, list()) == [["put", "iPhone19,2", "9"]], "it can't be opened any more, so nothing plays there")
    }

    @Test func itAsksForItAndHearsWhyNot() async {
        let bench = Bench(), phones = await phones(bench)
        bench.answer = (false, "The phone is locked. Unlock it, and it goes on.")
        _ = await settles(phones, bench, list(phone(front: true)))
        await phones.puts("phone-01", asked: true)
        #expect(phones.ways["phone-01"] == .init(state: "failed", why: "The phone is locked. Unlock it, and it goes on.") && bench.said.last?.phones?["phone-01"]?.state == "failed")
        // Playing holds it back even then.
        bench.ran = []
        bench.list = list(phone(playing: true, front: true))
        await phones.puts("phone-01", asked: true)
        #expect(bench.ran.isEmpty && phones.ways["phone-01"]?.why?.contains("Pause it") == true)
        (bench.answer, bench.list) = ((true, "\(Self.now + 7 * Phones.day)"), list(phone(front: true)))
        await phones.puts("phone-01", asked: true)
        #expect(bench.ran == [["put", "iPhone19,2", "9"], ["open", "iPhone19,2"]] && phones.ways.isEmpty)
        await phones.puts("nobody", asked: true)
        #expect(bench.ran.count == 2, "one that never said what it is gets nothing")
    }

    @Test func aMacThatCannotOnlySaysWhatThereIs() async {
        let bench = Bench(), phones = Phones(known: [:])
        phones.tells = { if let about: About = $0.read() { bench.said.append(about) } }
        phones.runs = { _ in (false, "Xcode is not on this Mac.") }
        await phones.begins(build)
        phones.took(list(phone()))
        #expect(!phones.puts && bench.said.last == About(brings: build))
    }

    // MARK: The phone's side

    @Test func thePhoneSaysThatItsMacHasANewerOne() async {
        let bench = AtlasKitTests.Bench(), app = AppModel(engine: bench.engine), updates = app.updates
        (updates.keeps, updates.putAway) = ({ _ in }, nil)
        func mac(_ way: About.Way? = nil, takes: [String] = ["load", "bring"], here: Bool = true) -> ConnectModel.List {
            var mac = ConnectModel.Device(device: "mac-0001", here: here, name: "MacBook", kind: "mac", takes: takes)
            mac.app = .written(About(brings: build, phones: way.map { ["phone-01": $0] } ?? [:]))
            return .init(me: "phone-01", name: "iPhone", on: true, devices: [mac])
        }
        updates.heard(mac(), commit: "old", written: 1_000)
        #expect(updates.isNoted && updates.note == "An update is available" && updates.newest(isCanary: true) == "0.2.0 · Canary 9" && updates.own("0.1.0", isCanary: true, commit: "0123456789", number: nil) == "0.1.0 · 0123456" && updates.own("0.2.0", isCanary: true, commit: "x", number: 8) == "0.2.0 · Canary 8")
        updates.heard(mac(here: false), commit: "old", written: 1_000)
        #expect(!updates.isNoted)
        // A Mac that installs nothing: the phone says so all the same, with a cable as the way, and once.
        updates.heard(mac(takes: ["load"]), commit: "old", written: 1_000)
        #expect(updates.isNoted && updates.mac?.puts == false)
        await updates.brings { _ in Issue.record("nothing is sent"); return nil }
        app.asksForUpdate()
        while app.library.asks.now == nil { await Task.yield() }
        if case .update(_, let new, _, let words, let can)? = app.library.asks.now { #expect(new == "0.2.0 · Update 9" && !can && words.contains("Connect this iPhone")) } else { Issue.record("no box") }
        app.library.asks.answer(nil)
        while updates.isNoted { await Task.yield() }
        updates.putAway = nil
        updates.heard(mac(), commit: build.commit, written: build.written)
        #expect(!updates.isNoted, "it has that one")
        updates.heard(mac(), commit: "newer", written: 9_000)
        #expect(!updates.isNoted)

        updates.heard(mac(), commit: "old", written: 1_000)
        updates.putsAway()
        #expect(!updates.isNoted)
        var sent: [String] = []
        await updates.brings { sent.append($0); return nil }
        #expect(sent == ["mac-0001"] && updates.isNoted && updates.note.hasPrefix("MacBook is putting the update on"))
        updates.heard(mac(.init(state: "failed", why: "The phone is locked.")), commit: "old", written: 1_000)
        #expect(!updates.isComing && updates.note == "The phone is locked.")
        await updates.brings { _ in "MacBook doesn't answer." }
        #expect(updates.note == "MacBook doesn't answer.")
    }
}

import SwiftUI

/// ATLAS Backup, a part of the Settings (`hub/backup-draft/1-settings-backup.png`): everything is copied to a folder that is
/// chosen here. The copying is the engine's. It only adds and updates, and nothing in the folder is ever deleted.
@MainActor @Observable
final class BackupModel {
    struct Stand: Decodable, Equatable, Sendable {
        struct Folder: Decodable, Equatable, Sendable { var path = "", name = "", free_bytes: Double?, here = true }
        struct Failed: Decodable, Equatable, Sendable { var what = "", why = "" }
        /// `at` is in seconds since 1970.
        struct Last: Decodable, Equatable, Sendable { var at = 0.0, new = 0, changed = 0, failed: [Failed] = [] }
        struct Part: Decodable, Equatable, Sendable, Identifiable {
            var id = "", count = 0, bytes = 0.0, stands = "none"
        }
        struct Runs: Decodable, Equatable, Sendable {
            var part = "", done = 0, of = 0, bytes_done = 0.0, bytes_of = 0.0, seconds_left: Double?
        }
        var folder: Folder?, last: Last?, parts: [Part] = [], runs: Runs?
        var remind = true, due = false, said = "", wrong = false
    }

    /// None until the engine has said it, and while it has no backup at all: there is no such part in the Settings then.
    private(set) var stand: Stand?
    @ObservationIgnored private let engine: Engine
    @ObservationIgnored private let record: Record
    init(engine: Engine, record: Record) { (self.engine, self.record) = (engine, record) }

    var isDue: Bool { stand.map { $0.remind && $0.due && $0.runs == nil } ?? false }

    func took(_ told: Stand) { if told != stand { stand = told } }

    func look() async {
        #if os(macOS)
        if let told = try? await engine.ask("backup", as: Stand.self) { took(told) }
        #endif
    }

    func start() { does("backup_start") }
    func stop() { does("backup_stop") }
    func remind(_ on: Bool) {
        stand?.remind = on
        does("backup_remind", ["on": .yes(on)])
    }
    func go(to folder: URL) { does("backup_folder", ["path": .text(folder.path(percentEncoded: false))]) }

    private func does(_ what: String, _ with: Json = [:]) {
        Task {
            do throws(Because) { took(try await engine.ask(what, with)) } catch {
                record.note("backup: FAILED, \(error.why)")
                stand?.said = error.why
                stand?.wrong = true
            }
        }
    }

    #if os(macOS)
    /// Asks for the folder with the system's own panel, over this window.
    func choose(over window: NSWindow?) {
        let panel = NSOpenPanel()
        (panel.canChooseDirectories, panel.canChooseFiles, panel.canCreateDirectories) = (true, false, true)
        (panel.prompt, panel.message) = ("Back up here", "Choose where the backup goes: a folder on this Mac or on a drive.")
        let done: (NSApplication.ModalResponse) -> Void = { [weak self] answer in if answer == .OK, let folder = panel.url { self?.go(to: folder) } }
        if let window { panel.beginSheetModal(for: window, completionHandler: done) } else { panel.begin(completionHandler: done) }
    }
    #endif

    // MARK: What it says

    static func size(_ bytes: Double) -> String { Measurement(value: bytes, unit: UnitInformationStorage.bytes).formatted(.byteCount(style: .file)) }

    var where_: String {
        guard let folder = stand?.folder else { return "A folder on this Mac or on a drive. Everything in ATLAS is copied there: the music, your playlists, hearts and play history, and what Atlas keeps." }
        guard folder.here else { return "\(folder.name) is not connected. \(folder.path)" }
        return "\(folder.name)\(folder.free_bytes.map { ", \(Self.size($0)) free" } ?? ""). \(folder.path)"
    }

    var how: String {
        guard let stand else { return "" }
        if stand.wrong, !stand.said.isEmpty { return stand.said }
        if stand.runs != nil { return "You can go on listening. If you stop, the next one goes on from there." }
        guard stand.folder != nil else { return "Choose a folder first." }
        guard let last = stand.last else { return "Nothing is backed up yet. The first one takes a while, the next ones only what is new." }
        let day = Date(timeIntervalSince1970: last.at).formatted(.dateTime.month(.wide).day().hour().minute().locale(Locale(identifier: "en_US")))
        let came = last.new == 0 && last.changed == 0 ? "Nothing was new." : "\(last.new.formatted()) new, \(last.changed.formatted()) changed."
        let failed = last.failed.count
        return "\(day). \(came) " + (failed == 0 ? "Every copy was checked." : "\(failed) could not be copied: \(last.failed[0].why). \(failed == 1 ? "It is" : "They are") tried again next time.") + (stand.due ? " That is more than a month ago." : "")
    }

    static func names(_ part: Stand.Part) -> (name: String, much: String) {
        let count = part.count.formatted()
        return switch part.id {
        case "music": ("Music", "\(count) songs · \(size(part.bytes))")
        case "playlists": ("Playlists", count)
        case "hearts": ("Hearts", count)
        case "history": ("Play history", "\(count) plays")
        case "atlas": ("Atlas's own data", size(part.bytes))
        default: (part.id, count)
        }
    }

    static func far(_ runs: Stand.Runs) -> String {
        var words = ["\(runs.done.formatted()) of \(runs.of.formatted())"]
        if runs.bytes_of > 0 { words.append("\(size(runs.bytes_done)) of \(size(runs.bytes_of))") }
        if let left = runs.seconds_left {
            let minutes = Int((left / 60).rounded(.up))
            words.append(minutes < 2 ? "about a minute" : minutes < 100 ? "about \(minutes) minutes" : "about \(Int((left / 3600).rounded())) hours")
        }
        return words.joined(separator: " · ")
    }

    var settings: [SettingsPart] {
        guard let stand else { return [] }
        let runs = stand.runs != nil, canRun = stand.folder?.here == true
        return [.init(name: "Backup", rows: [
            .init("backup-folder", "Where it goes", self.where_, words: "backup folder drive disk copy save", .press(stand.folder == nil ? "Choose a folder" : "Change") {
                #if os(macOS)
                self.choose(over: NSApp.keyWindow)
                #endif
            }, wrong: { self.stand?.folder?.here == false }, off: { runs }),
            .init("backup-now", runs ? "Backing up" : stand.last == nil ? "Back up now" : "Last backup", self.how, words: "backup copy music playlists hearts history export",
                  .press(runs ? "Stop" : stand.last == nil ? "Back up" : "Back up now") { runs ? self.stop() : self.start() }, wrong: { self.stand.map { $0.wrong || $0.last?.failed.isEmpty == false && $0.runs == nil } ?? false }, off: { !runs && !canRun }).with { AnyView(BackupParts(stand: stand)) },
            .init("backup-remind", "Remind me each month", "A line in the Inbox when the last backup is a month old. It never starts by itself. A backup only adds and updates: a song you delete from your library stays in it.", words: "backup reminder monthly", .on({ self.stand?.remind ?? true }, { self.remind($0) })),
        ])]
    }
}

/// How far it is, and what is in it.
private struct BackupParts: View {
    let stand: BackupModel.Stand
    @Environment(\.palette) private var palette
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let runs = stand.runs {
                let share = runs.bytes_of > 0 ? runs.bytes_done / runs.bytes_of : Double(runs.done) / Double(max(1, runs.of))
                Rectangle().fill(palette.line).frame(height: 2)
                    .overlay(alignment: .leading) { GeometryReader { room in Rectangle().fill(palette.ink).frame(width: room.size.width * min(max(share, 0), 1)) } }
                    .padding(.top, 12).accessibilityHidden(true)
                Text(BackupModel.far(runs)).data().foregroundStyle(palette.inkMuted).padding(.vertical, 9)
            }
            if stand.last != nil || stand.runs != nil {
                ForEach(stand.parts) { part in
                    let (name, much) = BackupModel.names(part)
                    HStack(spacing: 12) {
                        Text(name).small().foregroundStyle(palette.ink).frame(width: 130, alignment: .leading)
                        Text(much).data().foregroundStyle(palette.inkMuted).frame(maxWidth: .infinity, alignment: .leading)
                        if part.stands != "none" { Text(part.stands).data().foregroundStyle(part.stands == "failed" ? palette.signal : part.stands == "checked" ? palette.ink : palette.inkMuted) }
                    }
                    .lineLimit(1).padding(.vertical, 5)
                    .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
                    .accessibilityElement(children: .combine)
                }
            }
        }
        .frame(maxWidth: 520, alignment: .leading)
        .padding(.top, 8)
    }
}

/// The reminder at the top of the Inbox.
struct BackupReminder: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    var body: some View {
        if app.backup.isDue {
            HStack(spacing: 16) {
                VStack(alignment: .leading, spacing: 1) {
                    Text("A backup is due").type(.sansMedium, 15, line: 21).foregroundStyle(palette.ink)
                    Text(app.backup.stand?.last == nil ? "There is none yet." : app.backup.how).small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                BracketKey(words: "Back up", can: app.backup.stand?.folder?.here == true) { app.backup.start() }
                BracketKey(words: "Settings") { app.openSettings() }
            }
            .padding(14)
            .overlay { Rectangle().strokeBorder(palette.line) }
        }
    }
}

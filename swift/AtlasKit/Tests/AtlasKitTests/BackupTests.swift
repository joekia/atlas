#if os(macOS)
import Foundation
import SwiftUI
import Testing
@testable import AtlasKit

/// ATLAS Backup in the Settings and the Inbox, with answers made here: nothing is copied (`hub/backup-draft`).
@MainActor @Suite(.serialized)
struct BackupTests {
    private let bench = Bench()

    private func until(_ what: String, within: Double = 20, _ isSo: () -> Bool) async throws {
        let began = Date.now
        while !isSo() {
            if Date.now.timeIntervalSince(began) > within { Issue.record("Waited too long for \(what)."); throw CancellationError() }
            try await Task.sleep(for: .milliseconds(20))
        }
    }

    static func stand(_ more: String = "") throws -> BackupModel.Stand {
        let all = #"{"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":1.2e12,"here":true},"last":{"at":1798510440,"new":214,"changed":3,"files":5100,"bytes":162000000000,"older":0,"older_bytes":0,"checked":0,"missing":0,"failed":[]},"parts":[{"id":"music","count":4849,"bytes":162000000000,"stands":"checked"},{"id":"playlists","count":38,"stands":"checked"},{"id":"hearts","count":412,"albums":57,"artists":1,"stands":"checked"},{"id":"history","count":21304,"stands":"checked"},{"id":"atlas","bytes":null,"stands":"checked"}],"runs":null,"videos":false,"remind":true,"due":false,"wrong":null}"#
        var told = try JSONSerialization.jsonObject(with: Data(all.utf8)) as! [String: Any]
        if !more.isEmpty { told.merge(try JSONSerialization.jsonObject(with: Data(more.utf8)) as! [String: Any]) { $1 } }
        return try JSONDecoder().decode(BackupModel.Stand.self, from: JSONSerialization.data(withJSONObject: told))
    }

    @Test func itSaysHowItStands() throws {
        let backup = BackupModel(engine: bench.engine, record: Record())
        #expect(backup.settings.isEmpty && !backup.isDue, "an engine without it has no such part")
        func row(_ id: String) throws -> Setting { try #require(backup.settings.flatMap(\.rows).first { $0.id == id }) }

        backup.took(try Self.stand(#"{"folder":null,"last":null}"#))
        #expect(try row("backup-now").off() && row("backup-now").what() == "Choose a folder first.")

        backup.took(try Self.stand())
        #expect(try row("backup-now").name == "Last backup" && !row("backup-now").off() && !row("backup-now").wrong())
        #expect(backup.how.contains("214 new, 3 changed. Every copy was checked."))
        #expect(!backup.isDue)

        backup.took(try Self.stand(#"{"due":true,"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":null,"here":false}}"#))
        #expect(backup.isDue && backup.where_.contains("not connected"))
        #expect(try row("backup-folder").wrong() && row("backup-now").off() && !row("backup-folder").off())
        #expect(backup.dueSays.hasSuffix(" T7 is not connected."))
        backup.took(try Self.stand(#"{"due":true,"remind":false}"#))
        #expect(!backup.isDue, "nobody is reminded who does not want it")

        backup.took(try Self.stand(#"{"wrong":"2 files did not come. The first of them: a.flac did not come. The check did not match."}"#))
        #expect(backup.how.contains("The check did not match. The next one tries again.") && !backup.how.contains("Every copy was checked"))
        #expect(try row("backup-now").wrong())
        let parts = try Self.stand().parts.map(BackupModel.names)
        #expect(parts.map(\.much) == ["4,849 songs · 162 GB", "38", "412 songs · 57 albums · 1 artist", "21,304 plays", ""])

        backup.took(try Self.stand(#"{"runs":{"what":"copies","name":"a.flac","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#))
        #expect(try row("backup-now").name == "Backing up" && !row("backup-now").off() && row("backup-folder").off())
        #expect(BackupModel.far(try #require(backup.stand?.runs)) == "1,204 of 4,849 files · 41 GB of 162 GB · about 35 minutes")
    }

    @Test func itStandsInTheSettingsAndTheInbox() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.openSettings()
        for (name, more) in [("none", #"{"folder":null,"last":null}"#), ("done", ""), ("runs", #"{"runs":{"what":"copies","name":"a.flac","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#), ("away", #"{"due":true,"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":null,"here":false}}"#)] {
            app.backup.took(try Self.stand(more))
            app.settings.type("backup")
            try await Task.sleep(for: .milliseconds(700))
            try stage.keep("backup-\(name)")
        }
        app.library.go(.inbox)
        app.settings.shut()
        // The Inbox asks the engine, which has no folder here. Then it is told what the picture is to show.
        try await Task.sleep(for: .milliseconds(1500))
        #expect(app.backup.stand?.folder == nil && !app.backup.isDue)
        app.backup.took(try Self.stand(#"{"due":true}"#))
        try await Task.sleep(for: .milliseconds(500))
        #expect(app.backup.isDue)
        try stage.keep("backup-inbox")
        stage.settle()
        withExtendedLifetime(server) {}
    }

    /// The words are today's own (`app/ui/backup.js`).
    @Test func itsWordsAreTodays() throws {
        let page = try String(contentsOf: SameTests.pages.appending(path: "backup.js"), encoding: .utf8).replacingOccurrences(of: "this PC", with: "this Mac")
        let backup = BackupModel(engine: bench.engine, record: Record())
        for (more, says) in [(#"{"folder":null,"last":null}"#, ["backup-folder", "backup-now"]), (#"{"last":null}"#, ["backup-now"]), ("", ["backup-check", "backup-videos", "backup-remind"])] {
            backup.took(try Self.stand(more))
            let part = try #require(backup.settings.first)
            #expect(page.contains("name: \"\(part.name)\", note: \"\(part.note)\""))
            #expect(part.rows.map(\.id) == page.components(separatedBy: "{ id: \"").dropFirst().map { String($0.prefix { $0 != "\"" }) })
            for row in part.rows {
                #expect(page.contains("\"\(row.name)\"") && page.contains("words: \"\(row.words)\""), "\(row.name)")
                if says.contains(row.id) { #expect(page.contains("\"\(row.what())\""), "\(row.what())") }
            }
        }
    }

    /// A whole one, from the pretend server into a folder of the test's own.
    @Test func aWholeBackup() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let backup = BackupModel(engine: bench.engine, record: Record())
        backup.isSeen = { true }
        await backup.look()
        #expect(backup.stand?.folder == nil && backup.stand?.last == nil && !backup.isDue)
        let drive = bench.folder.appending(path: "drive")
        try FileManager.default.createDirectory(at: drive, withIntermediateDirectories: true)
        backup.go(to: drive)
        try await until("the folder") { backup.stand?.folder?.here == true }

        backup.start()
        try await until("the backup") { backup.stand?.last != nil && backup.stand?.runs == nil }
        #expect(backup.stand?.wrong == nil && backup.refused.isEmpty)
        #expect(backup.stand?.last?.missing == 0 && backup.stand?.parts.allSatisfy { $0.stands == "checked" } == true)
        let place = drive.appending(path: "ATLAS Backup"), songs = SameTests.pages.appending(path: "../../swift/build/songs")
        for (copy, song) in [("Mira Vale/High Water/01 Lanterns.flac", "s-2.flac"), ("Mira Vale/High Water/cover.jpg", "c-1.jpg"), ("草東/醜奴兒/01 #1 & 50%.flac", "s-4.flac")] {
            #expect(try Data(contentsOf: place.appending(path: "Music/\(copy)")) == Data(contentsOf: songs.appending(path: song)), "\(copy)")
        }
        let parts = try #require(backup.stand).parts.map(BackupModel.names)
        #expect(parts.first { $0.name == "Hearts" }?.much == "412 songs · 57 albums · 9 artists" && parts.first { $0.name == "Play history" }?.much == "21,304 plays")

        // A copy that went bad is found when all are read again, and comes anew.
        let bad = place.appending(path: "Music/Mira Vale/High Water/cover.jpg")
        let first = try #require(backup.stand?.last)
        let handle = try FileHandle(forWritingTo: bad)
        try handle.write(contentsOf: Data("bad".utf8))
        try handle.close()
        backup.start(checks: true)
        try await until("every copy read again") { (backup.stand?.last?.checked ?? 0) > 0 && backup.stand?.runs == nil }
        #expect(first.checked == 0)
        #expect(try Data(contentsOf: bad) == Data(contentsOf: songs.appending(path: "c-1.jpg")))
        withExtendedLifetime(server) {}
    }
}
#endif

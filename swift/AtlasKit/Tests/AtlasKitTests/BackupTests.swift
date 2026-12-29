#if os(macOS)
import Foundation
import SwiftUI
import Testing
@testable import AtlasKit

/// ATLAS Backup in the Settings and the Inbox, with answers made here: nothing is copied (`hub/backup-draft`).
@MainActor @Suite(.serialized)
struct BackupTests {
    private let bench = Bench()

    static func stand(_ more: String = "") throws -> BackupModel.Stand {
        let parts = [("music", 4849, 162e9), ("playlists", 38, 0), ("hearts", 469, 0), ("history", 21304, 0), ("atlas", 1, 48e6)]
            .map { #"{"id":"\#($0.0)","count":\#($0.1),"bytes":\#($0.2),"stands":"checked"}"# }.joined(separator: ",")
        let all = #"{"folder":{"path":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":1.2e12,"here":true},"last":{"at":1798510440,"new":214,"changed":3,"failed":[]},"parts":[\#(parts)],"runs":null,"remind":true,"due":false,"said":"","wrong":false}"#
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

        backup.took(try Self.stand(#"{"due":true,"folder":{"path":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":null,"here":false}}"#))
        #expect(backup.isDue && backup.where_.contains("not connected"))
        #expect(try row("backup-folder").wrong() && row("backup-now").off() && !row("backup-folder").off())
        backup.took(try Self.stand(#"{"due":true,"remind":false}"#))
        #expect(!backup.isDue, "nobody is reminded who does not want it")

        backup.took(try Self.stand(#"{"last":{"at":1798510440,"new":1,"changed":0,"failed":[{"what":"a","why":"the check did not match"},{"what":"b","why":"x"}]}}"#))
        #expect(backup.how.contains("2 could not be copied: the check did not match. They are tried again next time."))
        #expect(try row("backup-now").wrong())

        backup.took(try Self.stand(#"{"runs":{"part":"music","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#))
        #expect(try row("backup-now").name == "Backing up" && !row("backup-now").off() && row("backup-folder").off())
        #expect(BackupModel.far(try #require(backup.stand?.runs)) == "1,204 of 4,849 · 41 GB of 162 GB · about 35 minutes")
    }

    @Test func itStandsInTheSettingsAndTheInbox() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.openSettings()
        for (name, more) in [("none", #"{"folder":null,"last":null}"#), ("done", ""), ("runs", #"{"runs":{"part":"music","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#), ("away", #"{"due":true,"folder":{"path":"/Volumes/T7/ATLAS Backup","name":"T7","free_bytes":null,"here":false}}"#)] {
            app.backup.took(try Self.stand(more))
            app.settings.type("backup")
            try await Task.sleep(for: .milliseconds(700))
            try stage.keep("backup-\(name)")
        }
        app.library.go(.inbox)
        app.settings.shut()
        try await Task.sleep(for: .milliseconds(1500))
        try stage.keep("backup-inbox")
        stage.settle()
        withExtendedLifetime(server) {}
    }
}
#endif

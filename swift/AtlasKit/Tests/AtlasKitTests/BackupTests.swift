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
        let all = #"{"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free":1.2e12,"here":true},"last":{"at":1798510440,"new":214,"changed":3,"files":5100,"bytes":162000000000,"older":0,"older_bytes":0,"checked":0,"missing":0,"failed":[]},"parts":[{"id":"music","count":4849,"bytes":162000000000,"stands":"checked"},{"id":"playlists","count":38,"stands":"checked"},{"id":"hearts","count":412,"albums":57,"artists":1,"stands":"checked"},{"id":"history","count":21304,"stands":"checked"},{"id":"atlas","bytes":null,"stands":"checked"}],"runs":null,"videos":false,"remind":true,"due":false,"wrong":null}"#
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

        backup.took(try Self.stand(#"{"due":true,"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free":null,"here":false}}"#))
        #expect(backup.isDue && backup.where_.contains("not connected"))
        #expect(try row("backup-folder").wrong() && row("backup-now").off() && !row("backup-folder").off())
        backup.took(try Self.stand(#"{"due":true,"remind":false}"#))
        #expect(!backup.isDue, "nobody is reminded who does not want it")

        backup.took(try Self.stand(#"{"wrong":"2 files did not come. The first of them: a.flac did not come. The check did not match."}"#))
        #expect(backup.how.contains("214 new, 3 changed. 2 files did not come.") && !backup.how.contains("Every copy was checked"))
        #expect(try row("backup-now").wrong())
        let parts = try Self.stand().parts.map(BackupModel.names)
        #expect(parts.map(\.much) == ["4,849 songs · 162 GB", "38", "412 songs · 57 albums · 1 artist", "21,304 plays", ""])

        backup.took(try Self.stand(#"{"runs":{"what":"copies","name":"a.flac","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#))
        #expect(try row("backup-now").name == "Backing up" && !row("backup-now").off() && row("backup-folder").off())
        #expect(BackupModel.far(try #require(backup.stand?.runs)) == "Copying · 1,204 of 4,849 files · 41 GB of 162 GB · about 35 minutes")
    }

    @Test func itStandsInTheSettingsAndTheInbox() async throws {
        let server = try Server()
        #expect(try await bench.signIn(server).signed_in)
        let app = AppModel(engine: bench.engine), stage = Stage(app)
        await app.start()
        app.openSettings()
        for (name, more) in [("none", #"{"folder":null,"last":null}"#), ("done", ""), ("runs", #"{"runs":{"what":"copies","name":"a.flac","done":1204,"of":4849,"bytes_done":41e9,"bytes_of":162e9,"seconds_left":2060}}"#), ("away", #"{"due":true,"folder":{"path":"/Volumes/T7","place":"/Volumes/T7/ATLAS Backup","name":"T7","free":null,"here":false}}"#)] {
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

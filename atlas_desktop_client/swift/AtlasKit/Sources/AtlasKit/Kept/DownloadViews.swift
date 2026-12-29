import SwiftUI

/// The key that has an album or an artist kept on this device, in the look of the page it stands on. Not there where the
/// engine has no downloads, and not without a line for what is not wanted yet.
struct DownloadKey<Key: View>: View {
    let app: AppModel
    let kind: Downloads.Kind, id: String, name: String
    @ViewBuilder let key: (_ shows: (sign: String, words: String), _ press: @escaping () -> Void) -> Key

    var body: some View {
        if let told = app.downloads.told, app.library.line.up || told.want(kind, id) != nil {
            key(app.downloads.key(kind, id)) { app.downloads.press(kind, id, name) }
        }
    }
}

/// On the cover of an album that is all here.
struct HereMark: View {
    var body: some View {
        SignView(name: "here", size: 10).foregroundStyle(Color(0xf6f6f4)).frame(width: 22, height: 22).background(Color(0x050505, 0.78)).padding(6)
            .accessibilityLabel("Downloaded")
    }
}

extension Downloads {
    func has(album id: String) -> Bool { told?.albums.contains(id) ?? false }

    /// What a song's menu has more for it.
    func rows(_ song: Song) -> [PopMenu.Row] {
        guard told != nil else { return [] }
        let title = name(song.title, or: "No title")
        return [.init("download", told?.want(.song, song.id) == nil ? "Download" : "Take off this device") { self.press(.song, song.id, title) }]
    }
}

extension Downloads {
    /// Their part of the Settings. None where the engine has no downloads, as on a Mac.
    var settings: [SettingsPart] {
        guard let told else { return [] }
        let onWiFi = if case .wifi = reach { true } else { false }
        let size = Measurement(value: told.bytes, unit: UnitInformationStorage.bytes).formatted(.byteCount(style: .file))
        return [.init(name: "Downloads", rows: [
            .init("ways", "On this Wi-Fi", "FLAC is the file as it is. Opus at 320 kbit/s takes about a third of the data and is not bit-perfect. Each Wi-Fi keeps its own answer. On cellular it is always Opus.", words: "quality stream data cellular network lossless flac opus",
                  .among([("raw", "FLAC"), ("small", "Opus")], { self.way.rawValue }, { if let way = Form(rawValue: $0) { self.answer(way) } }), off: { !onWiFi }),
            .init("download-cellular", "Download over cellular", "Otherwise downloads wait for a Wi-Fi.", words: "data mobile 5g lte network", .on({ self.overCellular }, { self.overCellular = $0 })),
            .init("downloaded", "On this device", told.wants.isEmpty ? "Nothing yet. The key with the arrow is on the page of an album, an artist and a playlist, and in the menu of a song." : "\(told.songs.count) \(told.songs.count == 1 ? "song" : "songs"), \(size).\(told.waits > 0 ? told.trouble.map { " It waits: \($0)." } ?? "" : "")", words: "storage space offline songs size", .says, wrong: { told.waits > 0 && told.trouble != nil }),
        ] + told.wants.map { want in
            let kind = switch want.kind { case .song: "Song"; case .album: "Album"; case .artist: "Artist"; case .playlist: "Playlist" }
            return .init("download-\(want.kind.rawValue)-\(want.id)", want.name, want.here < want.songs ? "\(kind). \(want.here) of \(want.songs) songs are here." : "\(kind), \(want.songs) \(want.songs == 1 ? "song" : "songs").", words: "download offline remove", .press("Take off") { self.press(want.kind, want.id, want.name) })
        })]
    }
}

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
        SignView(name: "here", size: 10).foregroundStyle(Color(0xf6f6f4)).frame(width: 22, height: 22).background(Color(0x050505, 0.78)).rounded(.key).padding(Refresh.now(6, 10))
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
        return [.init(name: "Downloads", rows: [
            .init("ways", "On this Wi-Fi", "FLAC is the file as it is. Opus at 320 kbit/s takes about a third of the data and is not bit-perfect. Each Wi-Fi keeps its own answer. On cellular it is always Opus.", words: "quality stream data cellular network lossless flac opus",
                  .among([("raw", "FLAC"), ("small", "Opus")], { self.way.rawValue }, { if let way = Form(rawValue: $0) { self.answer(way) } }), off: { !onWiFi }),
            .init("download-cellular", "Download over cellular", "Otherwise downloads wait for a Wi-Fi.", words: "data mobile 5g lte network", .on({ self.overCellular }, { self.overCellular = $0 })),
            .init("downloaded", "On this device", told.wants.isEmpty ? "Nothing yet. The key with the arrow is on the page of an album, an artist and a playlist, and in the menu of a song." : "\(told.size).\(told.waits > 0 ? told.trouble.map { " It waits: \($0)." } ?? "" : "")", words: "storage space offline songs size remove take off \(told.wants.map(\.name).joined(separator: " "))",
                  told.wants.isEmpty ? .says : .press("Show all") { self.listIsUp = true }, wrong: { told.waits > 0 && told.trouble != nil }),
        ])]
    }
}

extension Downloads.Told {
    var size: String { "\(plural(songs.count, "song", "songs")), \(Measurement(value: bytes, unit: UnitInformationStorage.bytes).formatted(.byteCount(style: .file)))" }

    /// What is wanted, by its kind.
    var groups: [(name: String, wants: [Want])] {
        [(.album, "Albums"), (.artist, "Artists"), (.playlist, "Playlists"), (.song, "Songs")].map { (kind: Downloads.Kind, name) in (name, wants.filter { $0.kind == kind }) }.filter { !$0.wants.isEmpty }
    }
}

/// Everything that is kept on this device, opened from the Settings, which have only how much it is (Joey, Dec 30, 2026: "Group
/// them in a submenu so it doesn't bloat the settings page").
struct DownloadsSheet: View {
    let app: AppModel
    private let palette = Palette()

    var body: some View {
        let told = app.downloads.told ?? .init()
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                Text("On this device").type(.display, 30, line: 30).textCase(.uppercase).foregroundStyle(palette.ink).accessibilityAddTraits(.isHeader)
                Text(told.wants.isEmpty ? "Nothing is kept here any more." : "\(told.size).").small().foregroundStyle(palette.inkMuted).padding(.top, 6)
                ForEach(told.groups, id: \.name) { group in
                    Text("\(group.name) · \(group.wants.count)").label().foregroundStyle(palette.inkMuted).padding(.top, 28).padding(.bottom, 8).accessibilityAddTraits(.isHeader)
                    Rectangle().fill(palette.line).frame(height: 1)
                    ForEach(group.wants, id: \.id) { want in
                        HStack(spacing: 16) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(want.name).bodyText().foregroundStyle(palette.ink)
                                Text(want.here < want.songs ? "\(want.here) of \(plural(want.songs, "song is", "songs are")) here." : "\(plural(want.songs, "song", "songs")).").small().foregroundStyle(palette.inkMuted)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            BracketKey(words: "Take off") { app.downloads.press(want.kind, want.id, want.name) }
                        }
                        .padding(.vertical, 12)
                        Rectangle().fill(palette.line).frame(height: 1)
                    }
                }
            }
            .padding(EdgeInsets(top: 30, leading: 20, bottom: 24, trailing: 20))
        }
        .environment(\.palette, palette)
        .foregroundStyle(palette.ink)
        .presentationDetents([.medium, .large]).presentationDragIndicator(.visible).presentationBackground(Color(0x0c0d0f))
        .preferredColorScheme(.dark)
    }
}

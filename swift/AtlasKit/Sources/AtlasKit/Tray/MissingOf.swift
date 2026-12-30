import SwiftUI

/// What an artist made that is not in the library (`engine/src/wishes.rs`, `missing`).
struct NotHere: Decodable, Sendable { var albums: [Release]; var singles: [Release]; var others: [Release] }

/// The end of an artist's page. It is asked for once somebody comes near it: MusicBrainz may take a while.
struct MissingOf: View {
    let app: AppModel
    let artist: ArtistPage
    @Bindable var page: OpenPage
    @State private var waits = false
    @State private var why = ""
    @State private var picked: String?
    @Environment(\.cards) private var cards
    @Environment(\.palette) private var palette

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if let told = page.notHere {
                let lists = [("Albums and EPs", told.albums), ("Singles", told.singles), ("Live, demos, remixes", told.others)], some = lists.filter { !$0.1.isEmpty }
                if let on = some.first(where: { $0.0 == picked }) ?? some.first {
                    VStack(alignment: .leading, spacing: 4) {
                        TrayHead(label: "Not in your library", isPlain: true) {
                            // One list needs no key, unless it is not the albums.
                            if some.count > 1 || on.0 != lists[0].0 { ForEach(some, id: \.0) { words, all in BracketKey(words: "\(words) \(all.count)", on: words == on.0) { picked = words }.padding(.top, 3) } }
                        }
                        MoreCards(all: on.1, first: 12, wide: cards.artist) { ReleaseCard(app: app, page: nil, one: $0, source: "discography") }.id(on.0)
                    }
                    .transition(.opacity)
                }
            } else if !why.isEmpty {
                Text(why).small().foregroundStyle(palette.inkMuted)
                BracketKey(words: "Try again") { Task { await ask() } }
            } else if waits { Text("Asking MusicBrainz what else there is.").small().foregroundStyle(palette.inkMuted) }
        }
        .frame(maxWidth: .infinity, minHeight: 1, alignment: .leading)
        .padding(.top, isEmpty ? 16 : 28)
        .onScrollVisibilityChange(threshold: 0.01) { isSeen in if isSeen, page.notHere == nil, why.isEmpty, app.library.line.up { Task { await ask() } } }
    }

    private var isEmpty: Bool { page.notHere.map { $0.albums.isEmpty && $0.singles.isEmpty && $0.others.isEmpty } ?? (why.isEmpty && !waits) }

    private func ask() async {
        guard !page.asksWhatIsNotHere else { return }
        page.asksWhatIsNotHere = true
        why = ""
        let slow = Task {
            try? await Task.sleep(for: .milliseconds(700))
            if !Task.isCancelled { waits = true }
        }
        do throws(Because) {
            let told: NotHere? = try await app.library.engine.ask("artist_missing", artist.whose, as: NotHere?.self)
            withAnimation(.easeOut(duration: 0.5)) { page.notHere = told ?? NotHere(albums: [], singles: [], others: []) }
        } catch { why = error.why }
        slow.cancel()
        waits = false
        page.asksWhatIsNotHere = false
    }
}

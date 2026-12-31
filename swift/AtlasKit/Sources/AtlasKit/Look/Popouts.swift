#if os(iOS)
import SwiftUI

extension Sign {
    /// A sign as a picture, for the system's own menus: they take nothing else.
    @MainActor static func picture(_ name: String, size: Double = 20) -> Image {
        if let here = pictures[name] { return Image(uiImage: here) }
        let made = UIGraphicsImageRenderer(size: CGSize(width: size, height: size)).image { room in
            let pen = room.cgContext
            pen.scaleBy(x: size / 14, y: size / 14)
            for part in all[name] ?? [] {
                pen.addPath(part.path.cgPath)
                if part.fill { pen.fillPath() }
                guard part.stroke > 0 else { continue }
                if part.fill { pen.addPath(part.path.cgPath) }
                pen.setLineWidth(part.stroke * 0.85)
                pen.setLineCap(part.square ? .square : .butt)
                pen.strokePath()
            }
        }.withRenderingMode(.alwaysTemplate)
        pictures[name] = made
        return Image(uiImage: made)
    }
    @MainActor private static var pictures: [String: UIImage] = [:]
}

struct PopoutRow: View {
    let sign: String, words: String
    init(_ sign: String, _ words: String) { (self.sign, self.words) = (sign, words) }
    var body: some View { Label { Text(words) } icon: { Sign.picture(sign) } }
}

/// On Now playing, beside the key for the artist's look: where the song leads, its album on this device, a playlist for it, and
/// who made it.
struct SongMore: View {
    let app: AppModel
    let song: Song
    let size: CGSize
    @Environment(\.palette) private var palette

    var body: some View {
        Menu {
            if song.artist_id != nil { Button { app.go(artist: song.artist_id) } label: { PopoutRow("artists", "Go to artist") } }
            if let album = song.album_id {
                Button { app.go(album: album) } label: { PopoutRow("albums", "Go to album") }
                if let told = app.downloads.told, app.library.line.up || told.want(.album, album) != nil {
                    let isWanted = told.want(.album, album) != nil
                    Button { app.downloads.press(.album, album, name(song.album)) } label: { PopoutRow(isWanted ? app.downloads.key(.album, album).sign : "download", isWanted ? "Take album off this device" : "Download album") }
                }
            }
            if app.library.line.up { Button { app.library.addToPlaylist([song]) } label: { PopoutRow("listAdd", "Add to playlist") } }
            Button(action: app.pressCredits) { PopoutRow("credits", app.creditsWords) }
        } label: {
            SignView(name: "dots", size: 16).foregroundStyle(palette.ink).frame(width: size.width, height: size.height).contentShape(.rect)
        }
        .menuOrder(.fixed)
        .accessibilityLabel("More for this song")
    }
}
#endif

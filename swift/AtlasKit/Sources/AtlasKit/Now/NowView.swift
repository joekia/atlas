import CoreImage.CIFilterBuiltins
import SwiftUI

/// The song large at the left, its words at the right (`docs/swift/now-playing.md`, section 3.2).
struct NowView: View {
    let app: AppModel
    @Environment(\.window) private var window

    var body: some View {
        GeometryReader { room in
            let side = clamp(18, 0.03 * window.width, 48), gap = clamp(24, 0.04 * window.width, 72)
            let free = max(0, room.size.width - 2 * side - gap), left = free * 4 / 9, high = max(0, room.size.height - 40)
            HStack(spacing: gap) {
                NowSong(app: app, width: left) {}.frame(width: left).frame(maxHeight: high)
                LyricsPane(app: app).frame(width: free * 5 / 9).frame(maxHeight: high)
            }
            .padding(.horizontal, side)
            .padding(.vertical, 20)
            .frame(width: room.size.width, height: room.size.height)
        }
    }
}

/// The large cover's corners are a little round, on every device (Joey, Dec 28).
enum NowCover { static let round = 6.0 }

struct NowSong<Beside: View>: View {
    let app: AppModel
    let width: Double
    /// All the room it has, on a small screen: there the cover takes what the words leave.
    var high: Double?
    /// There the cover glides into the short row, and back.
    var glides: Namespace.ID?
    /// There its heart stands at the end of the title's line.
    @ViewBuilder var beside: () -> Beside
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var isIn = false

    var body: some View {
        let song = app.player.song, dressed = app.wearsColours, singer = dressed ? app.singer : nil
        let logo = app.withLogo ? singer?.dressed.logo.flatMap { picture in singer?.dressed.look?.logo.map { (picture, $0) } } : nil
        let text = high == nil ? clamp(96, 0.19 * window.height, 172) : 112
        let cover = high.map { max(0, min(width, $0 - text - 18 - 16)) } ?? max(0, min(width, 0.53 * window.height, window.height - BarSizes(window).deck - text - 170))
        VStack(alignment: .leading, spacing: 18) {
            Button { app.go(album: song?.album_id) } label: { BigCover(covers: app.covers, cover: song?.cover).overlay { MovingHere(app: app, place: .now) }.clipShape(.rect(cornerRadius: NowCover.round)).glides(in: glides).frame(width: cover, height: cover) }
                .buttonStyle(Plain())
                .disabled(song?.album_id == nil)
                .hand(song?.album_id != nil)
                .help("Open album")
                .spot(app.watch.spots, "now")
                .overlay(alignment: .bottomLeading) {
                    if app.watch.has(song), let song { NowWatchKey { Task { await app.watch.open(song, from: "now") } }.padding(14).transition(.opacity.animation(.easeOut(duration: 0.3))) }
                }
            VStack(alignment: .leading, spacing: dressed ? clamp(8, 0.015 * window.height, 16) : 8) {
                NowTitle(title: song.map { $0.title.flatMap { $0.isEmpty ? nil : $0 } ?? "No title" } ?? "Nothing is playing", dressed: dressed, width: high == nil ? width : width - 46, high: window.height, face: singer?.dressed.face ?? .own)
                if let logo, let w = logo.1.w, let h = logo.1.h, w > 0, h > 0 {
                    let wide = w / h, long = min(0.5 * width, 0.046 * window.height * wide, 0.052 * window.height * wide.squareRoot())
                    Button { app.go(artist: song?.artist_id) } label: { Image(decorative: logo.0, scale: 1).renderingMode(logo.1.white == true ? .template : .original).resizable().interpolation(.high).frame(width: long, height: long / wide).foregroundStyle(.white) }
                        .buttonStyle(Plain()).hand().help(singer?.name ?? "").accessibilityLabel(singer?.name ?? "").padding(.vertical, 2)
                }
                // The logo says who it is. A song with a guest on it still says so.
                if let song { By(app: app, song: song, dressed: dressed, saysArtist: logo == nil || song.artist != singer?.name) }
            }
            .frame(maxWidth: .infinity, minHeight: text, alignment: .topLeading)
            .overlay(alignment: .topTrailing, content: beside)
            .id([song?.id, singer?.wears, logo == nil ? "" : "logo"])
            .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.32)), removal: .opacity.animation(.linear(duration: 0.2))))
        }
        .animation(calm ? nil : .easeOut(duration: 0.32), value: song?.id)
        .opacity(isIn || calm ? 1 : 0)
        .onAppear { withAnimation(.easeOut(duration: 0.32)) { isIn = true } }
    }

    private struct By: View {
        let app: AppModel
        let song: Song
        let dressed: Bool
        let saysArtist: Bool

        var body: some View {
            let artist = saysArtist ? song.artist ?? "" : "", album = song.album ?? ""
            let links = [artist.isEmpty ? nil : LinkWords(words: artist, can: song.artist_id != nil) { app.go(artist: song.artist_id) }, album.isEmpty ? nil : LinkWords(words: album, can: song.album_id != nil) { app.go(album: song.album_id) }].compactMap { $0 }
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 0) {
                    ForEach(links.indices, id: \.self) { at in
                        if at > 0 { Text(" · ") }
                        links[at].fixedSize()
                    }
                }
                VStack(alignment: .leading, spacing: 0) { ForEach(links.indices, id: \.self) { links[$0] } }
            }
            .type(.sans, 16, line: dressed ? 22 : 20)
            .foregroundStyle(dressed ? Color(0xe8e9eb) : Color(0xa5a9b1))
        }
    }
}

/// The title, as wide as its column lets it be.
struct NowTitle: View {
    let title: String
    let dressed: Bool
    let width: Double
    let high: Double
    /// The artist's own letters.
    var face = NameFace.own

    /// How wide a text is, counted in letters of Agency FB.
    nonisolated static func letters(_ text: some StringProtocol) -> Double {
        text.unicodeScalars.reduce(0) { all, one in
            all + (one.value < 0x250 ? 1 : (0x1100...0x11ff).contains(one.value) || (0x2e80...0x9fff).contains(one.value) || (0xac00...0xd7af).contains(one.value) || (0xf900...0xfaff).contains(one.value) || (0xff00...0xffef).contains(one.value) ? 2.3 : 1.6)
        }
    }

    /// A long title with a space in it stands on two lines, broken where the wider half is narrowest.
    nonisolated static func parts(_ title: String, most: Double = 24) -> [String] {
        guard letters(title) > most else { return [title] }
        let words = title.split(separator: " ", omittingEmptySubsequences: false)
        guard words.count > 1 else { return [title] }
        return (1..<words.count).map { [words[..<$0].joined(separator: " "), words[$0...].joined(separator: " ")] }.min { a, b in a.map { letters($0) }.max()! < b.map { letters($0) }.max()! }!
    }

    nonisolated static func isForeign(_ title: String) -> Bool { title.unicodeScalars.contains { $0.value > 0x24f && !(0x2000...0x206f).contains($0.value) } }

    var body: some View {
        if dressed {
            let parts = face.lines(title, most: 24), letters = max(4, parts.map(face.letters).max() ?? 4), foreign = !face.isPicked && Self.isForeign(title)
            let size = foreign ? clamp(20, min(1.92 * width / letters, 0.052 * high), 44) : clamp(22, min(1.92 * width / letters, 0.062 * high), 54)
            Lettering(lines: parts, size: size, line: face.isPicked ? 1.06 : foreign ? 1.1 : 0.9, tracking: face.isPicked ? 0 : -0.005, width: width, face: face)
                .foregroundStyle(Color(0xf6f6f4))
                .padding(.leading, foreign || face.isPicked ? 0 : -0.02 * size)
        } else {
            Lettering(lines: [title], size: clamp(22, 0.046 * high, 36), line: 1, tracking: 0.012, width: width).foregroundStyle(Color(0xecebe7))
        }
    }
}

/// Large letters, set closer than the system sets lines. A line too wide for its room goes on in the next.
struct Lettering: View {
    let lines: [String]
    let size: Double
    let line: Double
    let tracking: Double
    let width: Double
    var face = NameFace.own
    var side = HorizontalAlignment.leading

    var body: some View {
        let set = lines.flatMap { Self.broken(face.caps ? $0.uppercased() : $0, face: face, size: size, tracking: tracking, width: width) }, font = Font(face.make(size))
        VStack(alignment: side, spacing: 0) {
            ForEach(set.indices, id: \.self) { at in
                Text(set[at]).font(font).tracking(tracking * size).fixedSize().frame(height: line * size)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(lines.joined(separator: " "))
    }

    /// Broken into as many lines as it needs, so that they come out about as long as each other.
    nonisolated static func even(_ text: String, face: NameFace, size: Double, tracking: Double, width: Double) -> [String] {
        let text = face.caps ? text.uppercased() : text, lines = { broken(text, face: face, size: size, tracking: tracking, width: $0) }
        let many = lines(width).count
        guard many > 1 else { return lines(width) }
        var (little, enough) = (width / 2, width)
        while enough - little > 1 {
            let middle = (little + enough) / 2
            if lines(middle).count > many { little = middle } else { enough = middle }
        }
        return lines(enough)
    }

    nonisolated private static func broken(_ text: String, face: NameFace, size: Double, tracking: Double, width: Double) -> [String] {
        let set = NSAttributedString(string: text, attributes: [.init(kCTFontAttributeName as String): face.make(size), .init(kCTKernAttributeName as String): tracking * size])
        let setter = CTTypesetterCreateWithAttributedString(set), whole = text as NSString
        var (lines, start): ([String], Int) = ([], 0)
        while start < whole.length {
            let count = max(1, CTTypesetterSuggestLineBreak(setter, start, width))
            lines.append(whole.substring(with: NSRange(location: start, length: min(count, whole.length - start))).trimmingCharacters(in: .whitespaces))
            start += count
        }
        return lines
    }
}

/// The cover of the song. A new one comes over the old one once it is here, and then the whole picture takes its place.
struct BigCover: View {
    let covers: Covers
    let cover: String?
    @State private var shown: (path: String, picture: CGImage)?
    @State private var over: (path: String, picture: CGImage)?
    @State private var overIsIn = false
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        ZStack {
            if let shown { Image(decorative: shown.picture, scale: 1).resizable().interpolation(.high).scaledToFill() }
            if let over { Image(decorative: over.picture, scale: 1).resizable().interpolation(.high).scaledToFill().opacity(overIsIn ? 1 : 0) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .clipped()
        .contentShape(.rect)
        .task(id: cover) {
            guard let small = Covers.path(cover), let whole = Covers.path(cover, "whole") else { return (shown, over) = (nil, nil) }
            if shown?.path != small {
                guard let picture = await covers.picture(small), !Task.isCancelled else { return }
                if shown != nil && !calm {
                    (over, overIsIn) = ((small, picture), false)
                    try? await Task.sleep(for: .milliseconds(16))
                    withAnimation(.easeOut(duration: 0.5)) { overIsIn = true }
                    try? await Task.sleep(for: .milliseconds(500))
                }
                (shown, over) = ((small, picture), nil)
            }
            guard !Task.isCancelled, let picture = await covers.picture(whole, most: 1600), !Task.isCancelled else { return }
            shown = (small, picture)
        }
    }
}

/// What lies behind the whole window while Now playing is open: the colours of the cover, which flow, or its soft glow.
struct Backdrop: View {
    let app: AppModel
    @Environment(\.accessibilityReduceMotion) private var calm
    @State private var lit = false

    var body: some View {
        ZStack {
            // Another device's song has its own light, on a small screen. The colours are those of the song here.
            let isTheirs = app.isSmall && app.connect.other != nil
            if app.wearsColours, !isTheirs, let dots = app.dots {
                FlowView(dots: dots.dots, of: dots.of, goes: app.player.shown.goes && !app.isCovered, calm: calm)
                    .opacity(lit ? 1 : 0)
                    .onAppear { withAnimation(calm || lit ? nil : .easeOut(duration: 0.7)) { lit = true } }
            }
            if !app.wearsColours || app.dots == nil || !lit || isTheirs { Glow(covers: app.covers, path: isTheirs ? app.barSleeve : app.barCover).zIndex(-1) }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// The cover, blurred until only its light is left. Made once for each cover, not blurred anew at each frame.
private struct Glow: View {
    let covers: Covers
    let path: String?
    @State private var glow: CGImage?

    var body: some View {
        ZStack {
            if let glow {
                Image(decorative: glow, scale: 1).resizable().interpolation(.high)
                    .opacity(0.27)
                    .mask { LinearGradient(stops: [.init(color: .black, location: 0.25), .init(color: .black.opacity(0.4), location: 0.8)], startPoint: .leading, endPoint: .trailing) }
                    .padding(-200)
            }
        }
        .task(id: path) {
            guard let path, let picture = await covers.picture(path) else { return glow = nil }
            let made = await Self.blurred(picture)
            if !Task.isCancelled { glow = made }
        }
    }

    /// A tenth of the size it has on the screen: a blur this wide has no more in it.
    @concurrent private static func blurred(_ picture: CGImage) async -> CGImage? {
        let (wide, high) = (168.0, 123.0), size = max(wide / Double(picture.width), high / Double(picture.height))
        let small = CIImage(cgImage: picture).transformed(by: .init(scaleX: size, y: size))
        let cut = small.cropped(to: CGRect(x: (small.extent.width - wide) / 2, y: (small.extent.height - high) / 2, width: wide, height: high))
        let made = cut.applyingGaussianBlur(sigma: 7.8).applyingFilter("CIColorControls", parameters: ["inputSaturation": 1.25]).applyingFilter("CIColorMatrix", parameters: ["inputRVector": CIVector(x: 0.8, y: 0, z: 0, w: 0), "inputGVector": CIVector(x: 0, y: 0.8, z: 0, w: 0), "inputBVector": CIVector(x: 0, y: 0, z: 0.8, w: 0)])
        // The sums are made on the numbers as the screen has them, as a web page does.
        return CIContext(options: [.workingColorSpace: NSNull()]).createCGImage(made, from: cut.extent, format: .RGBA8, colorSpace: CGColorSpace(name: CGColorSpace.sRGB))
    }
}

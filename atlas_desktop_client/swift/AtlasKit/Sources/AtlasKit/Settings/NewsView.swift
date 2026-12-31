import SwiftUI

/// What a release brought: its words at the left on black, the drawing at the right in the light of the covers it is made
/// with (`app/ui/news.css`).
struct NewsView: View {
    /// Where the three lights behind it stand.
    private static let spots = [CGRect(x: 0.34, y: -0.72, width: 1.1, height: 1.7), CGRect(x: 0.08, y: 0.18, width: 1.06, height: 1.6), CGRect(x: 0.66, y: 0.12, width: 0.78, height: 1.34)]
    let app: AppModel
    let head: Double, edge: Double
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges
    @Environment(\.accessibilityReduceMotion) private var calm

    static let look = {
        var palette = Palette()
        (palette.line, palette.lineStrong, palette.inkFaint) = (Color(0xffffff, 0x47 / 255.0), Color(0xffffff, 0x8a / 255.0), Color(0xb4b2ad))
        palette.surface2 = Color(0xffffff, 0x24 / 255.0)
        return palette
    }()
    static let ground = Color(0x050505, 0x66 / 255.0)

    var body: some View {
        let news = app.news
        ZStack {
            if news.isOpen, news.leaves.indices.contains(news.at) {
                VStack(spacing: 0) {
                    top(news.leaves[news.at].release).frame(height: head)
                    ZStack {
                        ForEach(Array(news.leaves.enumerated()), id: \.element.id) { at, leaf in
                            if at == news.at { NewsThing(app: app, leaf: leaf).transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.5).delay(0.16)), removal: .opacity.animation(.easeOut(duration: 0.28)))) }
                        }
                    }
                    .animation(.default, value: news.at)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    NewsFoot(app: app)
                }
                .padding(.horizontal, edge)
                .background {
                    ZStack {
                        Color(0x050505)
                        ForEach(Array(news.leaves.enumerated()), id: \.element.id) { at, leaf in if let shades = leaf.shades { StillLights(shades: shades, spots: Self.spots).opacity(at == news.at ? 1 : 0).animation(.easeOut(duration: 0.9), value: news.at) } }
                        Rectangle().fill(ImagePaint(image: Image(decorative: Self.grain, scale: 1)))
                        LinearGradient(stops: [.init(color: Color(0x050505), location: 0.06), .init(color: Color(0x050505, 0xd9 / 255.0), location: 0.34), .init(color: Color(0x050505, 0x66 / 255.0), location: 0.66), .init(color: Color(0x050505, 0x4d / 255.0), location: 1)], startPoint: .leading, endPoint: .trailing)
                        LinearGradient(stops: [.init(color: Color(0x050505, 0), location: 0.7), .init(color: Color(0x050505, Refresh.now(0xbf / 255.0, 1)), location: 1)], startPoint: .top, endPoint: .bottom)
                    }
                }
                .contentShape(.rect)
                .onTapGesture {}
                .environment(\.palette, Self.look)
                .foregroundStyle(Self.look.ink)
                .accessibilityElement(children: .contain).accessibilityLabel("What's new")
                .transition(.asymmetric(insertion: .opacity.animation(.easeOut(duration: 0.6)), removal: .opacity.animation(.easeOut(duration: 0.45))))
            }
        }
        .animation(.default, value: news.isOpen)
        .allowsHitTesting(news.isOpen)
    }

    /// Its name stands where the page has Back, and the cross where it has Settings: they hold still while the rest fades.
    private func top(_ one: NewRelease) -> some View {
        HStack(spacing: 18) {
            let size = clamp(28, 0.0235 * window.width, 40)
            Text("ATLAS").type(.display, size, line: size, tracking: 0.045).padding(.leading, app.buttonsTake)
            Text((["What's new", "Release \(one.release)"] + [one.date.flatMap(Change.day)].compactMap(\.self)).joined(separator: "  //  ")).data().foregroundStyle(Color(0xc9c8c3)).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            Shut { app.news.shut() }
        }
        // On a small screen the clock stands over it.
        .padding(.bottom, window.isSmall ? 10 : 0).padding(.top, window.isSmall ? 0 : edges.top)
        .frame(maxHeight: .infinity, alignment: window.isSmall ? .bottom : .center)
        .overlay(alignment: .bottom) { Rectangle().fill(Color(0xffffff, 0x2e / 255.0)).frame(height: 1) }
        #if os(macOS)
        .background { WindowPlace() }
        #else
        .contentShape(.rect)
        #endif
    }

    private struct Shut: View {
        let press: () -> Void
        @State private var hovered = false
        var body: some View {
            Button(action: press) {
                SignView(name: "out", size: 16).foregroundStyle(NewsView.look.ink).frame(width: 34, height: 34).background(NewsView.ground)
                    .edged(.key, hovered ? .white : NewsView.look.lineStrong).contentShape(.rect)
            }
            .buttonStyle(Plain()).onHover { hovered = $0 }.hand().help("Close").accessibilityLabel("Close")
        }
    }

    /// A fine grain, which keeps the soft colours from showing steps.
    private static let grain: CGImage = {
        let side = 220
        var seed: UInt64 = 0x9e3779b97f4a7c15
        let dots = (0..<side * side).flatMap { _ -> [UInt8] in
            seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17
            let light = UInt8(96 + seed % 64)
            // Grey at .055, with the colour already taken by that.
            return [UInt8(Double(light) * 0.055), UInt8(Double(light) * 0.055), UInt8(Double(light) * 0.055), 14]
        }
        return CGImage(width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: side * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: .init(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: CGDataProvider(data: Data(dots) as CFData)!, decode: nil, shouldInterpolate: false, intent: .defaultIntent)!
    }()
}

private struct NewsThing: View {
    let app: AppModel
    let leaf: NewsModel.Leaf
    @State private var came = false
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let gap = clamp(28, 0.05 * window.width, 88)
        GeometryReader { room in
            let words = max(0, room.size.width - gap) * 5 / 11
            if window.isSmall {
                // Under each other, and moved with a finger where that is more than fits.
                ScrollView {
                    VStack(alignment: .leading, spacing: 40) {
                        self.words(room.size.width).offset(y: came || calm ? 0 : 14).animation(.timingCurve(0.3, 0, 0.1, 1, duration: 0.7).delay(0.16), value: came)
                        Drawing(app: app, leaf: leaf)
                    }
                    .padding(.vertical, 24)
                }
                .scrollIndicators(.never)
            } else { HStack(spacing: gap) {
                self.words(words).frame(width: words, alignment: .leading)
                    .offset(y: came || calm ? 0 : 14).animation(.timingCurve(0.3, 0, 0.1, 1, duration: 0.7).delay(0.16), value: came)
                Drawing(app: app, leaf: leaf).frame(maxWidth: 720).frame(maxWidth: .infinity, alignment: .trailing)
            }
            .frame(width: room.size.width, height: room.size.height) }
        }
        .onAppear { came = true }
    }

    private func words(_ room: Double) -> some View {
        let one = leaf.release, (wide, high) = (window.width, window.height)
        // A long name is set smaller, and so is one with a long word in it: no word is broken.
        let isLong = one.name.count > 26, widest = one.name.uppercased().split(separator: " ").map { Face.display.wide(String($0)) }.max() ?? 1
        let size = max(24, min(isLong ? clamp(38, min(0.05 * wide, 0.096 * high), 88) : clamp(54, min(0.074 * wide, 0.144 * high), 132), 0.98 * room / max(0.1, widest)))
        return VStack(alignment: .leading, spacing: 0) {
            Balanced { Text(one.name).type(.display, size, line: size * (isLong ? 0.92 : 0.86)).textCase(.uppercase).foregroundStyle(Color(0xf6f6f4)).fixedSize(horizontal: false, vertical: true) }
                .padding(.leading, -0.02 * size).padding(.bottom, clamp(14, 0.024 * high, 28)).accessibilityAddTraits(.isHeader)
            let line = clamp(16, 0.013 * wide, 20)
            // 38 of the letter 0.
            Text(one.line).type(.sans, line, line: 1.5 * line).fixedSize(horizontal: false, vertical: true).frame(maxWidth: 38 * 0.6 * line, alignment: .leading)
            VStack(alignment: .leading, spacing: 4) {
                Text("Where it is").label().foregroundStyle(NewsView.look.inkFaint)
                Text(one.where).bodyText().fixedSize(horizontal: false, vertical: true)
            }
            .padding(.top, 13).frame(maxWidth: 420, alignment: .leading)
            .overlay(alignment: .top) { Rectangle().fill(Color(0xffffff, 0x2e / 255.0)).frame(height: 1) }
            .padding(.top, clamp(14, 0.03 * high, 34)).padding(.bottom, clamp(12, 0.02 * high, 18))
            BracketKey(words: "Show me", ground: NewsView.ground) { app.news.show(one) }
        }
    }
}

extension Face {
    /// How wide some words are in it, at a size of 1.
    func wide(_ words: String) -> Double {
        CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(string: words, attributes: [.init(kCTFontAttributeName as String): ct(100)])), nil, nil, nil) / 100
    }
}

/// The picture of a release, in white lines and covers that are loved.
private struct Drawing: View {
    let app: AppModel
    let leaf: NewsModel.Leaf
    var body: some View {
        switch leaf.release.drawing {
        case "yours": DrawnYours(app: app, loved: leaf.loved)
        case "thisday": DrawnDays(app: app, loved: leaf.loved)
        default: Color.clear.frame(height: 1)
        }
    }
}

/// A cover, its weeks from the first until now, and the covers that come after it. The cover is a song somebody loves, so
/// there is no number here: a made-up one would say something false of it.
private struct DrawnYours: View {
    let app: AppModel
    let loved: Loved
    @State private var came = false
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    private static let most = 21
    private static func much(_ at: Int) -> Double {
        let at = Double(at)
        return at == Double(most) ? 1 : exp(-pow(at - 21, 2) / 26) * 0.78 + exp(-pow(at - 49, 2) / 60) * 0.5 + 0.12 * abs(sin(at * 1.9 + 1))
    }

    var body: some View {
        let (wide, high) = (window.width, window.height), side = clamp(96, min(0.12 * wide, 0.21 * high), 190), tall = clamp(80, 0.17 * high, 180)
        VStack(alignment: .leading, spacing: 0) {
            cover(0, side)
            HStack(alignment: .bottom, spacing: 2) {
                ForEach(0..<64, id: \.self) { at in
                    Rectangle().fill(at == Self.most ? .white : Color(0xffffff, 0x9c / 255.0)).frame(height: Self.much(at) * tall).frame(maxWidth: .infinity)
                        .scaleEffect(y: came || calm ? 1 : 0, anchor: .bottom)
                        .animation(.timingCurve(0.3, 0, 0.1, 1, duration: 0.7).delay(0.25 + Double(at) * 0.01), value: came)
                        .overlay(alignment: .topLeading) {
                            if at == Self.most { label("The week you played it most").fixedSize().frame(height: 0, alignment: .bottom).offset(y: -8).opacity(came || calm ? 1 : 0).animation(.easeOut(duration: 0.4).delay(1.1), value: came) }
                        }
                }
            }
            .frame(height: tall, alignment: .bottom)
            .padding(.bottom, 1)
            .overlay(alignment: .bottom) { Rectangle().fill(Color(0xffffff, 0x7a / 255.0)).frame(height: 1) }
            .padding(.top, clamp(28, 0.05 * high, 48))
            HStack { label("First played"); Spacer(minLength: 0); label("Now") }.padding(.top, 9)
            HStack(alignment: .bottom, spacing: 10) {
                label("Often right after it").frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                ForEach(1..<4, id: \.self) { cover($0, side / 2) }
            }
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 13)
            .overlay(alignment: .top) { Rectangle().fill(Color(0xffffff, 0x5c / 255.0)).frame(height: 1) }
            .padding(.top, clamp(12, 0.03 * high, 32))
        }
        .onAppear { came = true }
        .accessibilityHidden(true)
    }

    private func label(_ words: String) -> some View { Text(words).label().foregroundStyle(Color(0xffffff, 0xd1 / 255.0)) }
    private func cover(_ at: Int, _ side: Double) -> some View { CoverView(covers: app.covers, path: Covers.path(loved.cover(at))).frame(width: side, height: side).background(Color(0x050505, 0x4d / 255.0)).cutAsPicture().environment(\.coverRound, .card) }
}

/// The same leaf of a calendar over and over, today's, each with some covers and a sign to play them. No years: nobody says that
/// these covers were played in one of them.
private struct DrawnDays: View {
    let app: AppModel
    let loved: Loved
    @State private var came = false
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let (wide, high) = (window.width, window.height), side = clamp(44, min(0.064 * wide, 0.115 * high), 108), gap = clamp(4, 0.005 * wide, 8), many = [4, 2, 3, 1]
        VStack(alignment: .leading, spacing: 0) {
            Text("Every \(ThisDay.name(of: .now))").label().foregroundStyle(Color(0xffffff, 0xd1 / 255.0)).padding(.bottom, 12)
            ForEach(many.indices, id: \.self) { at in
                let before = many[..<at].reduce(0, +)
                HStack(spacing: clamp(14, 0.018 * wide, 28)) {
                    leaf(side)
                    HStack(spacing: gap) {
                        ForEach(0..<many[at], id: \.self) { CoverView(covers: app.covers, path: Covers.path(loved.cover(before + $0))).frame(width: side, height: side).background(Color(0x050505, 0x4d / 255.0)).cutAsPicture().environment(\.coverRound, .card) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    SignView(name: "play", size: 0.34 * side).foregroundStyle(Color(0xf6f6f4))
                }
                .padding(.vertical, clamp(6, 0.013 * high, 14))
                .overlay(alignment: .top) { Rectangle().fill(Color(0xffffff, 0x5c / 255.0)).frame(height: 1) }
                .opacity(came || calm ? 1 : 0).offset(y: came || calm ? 0 : 18)
                .animation(.timingCurve(0.3, 0, 0.1, 1, duration: 0.7).delay(0.25 + Double(at) * 0.13), value: came)
            }
        }
        .onAppear { came = true }
        .accessibilityHidden(true)
    }

    private func leaf(_ side: Double) -> some View {
        let small = max(11, 0.14 * side)
        return VStack(spacing: 0) {
            Text(Date.now.formatted(.dateTime.month(.abbreviated).locale(ThisDay.english))).type(.mono, small, line: 1.55 * small, tracking: 0.12).textCase(.uppercase).foregroundStyle(Color(0x0a0a0a)).frame(maxWidth: .infinity).background(Color(0xf6f6f4))
            Text(Date.now.formatted(.dateTime.day().locale(ThisDay.english))).type(.display, 0.62 * side, line: 0.62 * side).foregroundStyle(Color(0xf6f6f4)).frame(maxHeight: .infinity)
        }
        .frame(width: 0.92 * side, height: side)
        .overlay { Rectangle().strokeBorder(Color(0xffffff, 0x9c / 255.0)) }
    }
}

/// Along the bottom: what else went in, or the names when there is more than one. Then the keys.
private struct NewsFoot: View {
    let app: AppModel
    @State private var wide = 700.0
    @State private var past = 0.0
    @Environment(\.window) private var window
    @Environment(\.accessibilityReduceMotion) private var calm

    var body: some View {
        let news = app.news, several = news.leaves.count > 1, fixed = news.leaves.first?.release.fixed ?? [], isLow = window.height <= 680
        HStack(alignment: .top, spacing: clamp(18, 0.04 * window.width, 60)) {
            if several { names } else if !fixed.isEmpty { also(fixed, isLow ? 3 : 4) } else { Spacer(minLength: 0) }
            HStack(spacing: 8) {
                if several { BracketKey(words: "Back", can: news.at > 0, least: 92, ground: NewsView.ground) { news.turn(to: news.at - 1) }.opacity(news.at > 0 ? 1 : 0.35) }
                BracketKey(words: news.at == news.leaves.count - 1 ? "Done" : "Next", on: true, least: 92, press: news.next)
            }
        }
        .padding(.top, isLow ? 10 : 14).padding(.bottom, isLow ? 12 : 18)
    }

    private var names: some View {
        let news = app.news, many = Double(news.leaves.count), each = max(136, (wide - 18 * (many - 1)) / many), all = each * many + 18 * (many - 1), isMore = all > wide + 1
        return ScrollViewReader { way in
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: 18) {
                    ForEach(Array(news.leaves.enumerated()), id: \.element.id) { at, leaf in NewsName(release: leaf.release, on: at == news.at) { news.turn(to: at) }.frame(width: each).id(at) }
                }
                .padding(.trailing, isMore ? 56 : 0)
            }
            .scrollIndicators(.never)
            .onScrollGeometryChange(for: CGFloat.self, of: \.contentOffset.x) { past = $1 }
            .onChange(of: news.at) { withAnimation(calm ? nil : .easeOut(duration: 0.3)) { way.scrollTo(news.at, anchor: .center) } }
        }
        .onGeometryChange(for: CGFloat.self, of: \.size.width) { wide = $0 }
        .frame(maxWidth: .infinity, alignment: .leading)
        // More than fit: they fade out at the right, and at the left once they have moved on.
        .mask { HStack(spacing: 0) { LinearGradient(colors: [isMore && past > 1 ? .clear : .black, .black], startPoint: .leading, endPoint: .trailing).frame(width: 56); Color.black; LinearGradient(colors: [.black, isMore ? .clear : .black], startPoint: .leading, endPoint: .trailing).frame(width: 72) } }
    }

    private func also(_ fixed: [String], _ lines: Int) -> some View {
        ScrollView {
            Wrap(gap: 28, down: 4) {
                Text("Also in it").label().foregroundStyle(NewsView.look.inkFaint).padding(.vertical, 3)
                ForEach(fixed, id: \.self) { Text($0).bodyText() }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollIndicators(.never).scrollBounceBehavior(.basedOnSize)
        .frame(maxHeight: Double(lines) * 24 - 4).fixedSize(horizontal: false, vertical: true)
        .padding(.top, 13)
        .overlay(alignment: .top) { Rectangle().fill(NewsView.look.line).frame(height: 1) }
        .foregroundStyle(Color(0xd3d2cd))
    }
}

private struct NewsName: View {
    let release: NewRelease, on: Bool
    let press: () -> Void
    @State private var hovered = false
    @Environment(\.accessibilityReduceMotion) private var calm
    var body: some View {
        Button(action: press) {
            HStack(alignment: .top, spacing: 12) {
                Text("\(release.release)").type(.mono, 12, line: 20)
                Text(release.name).type(.sansMedium, 14, line: 20).multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading)
            }
            .foregroundStyle(on || hovered ? Color(0xf6f6f4) : Color(0xc3c2bd))
            .padding(.top, 14).padding(.bottom, 2)
            .overlay(alignment: .top) { Rectangle().fill(NewsView.look.line).frame(height: 1).offset(y: 1) }
            .overlay(alignment: .top) { Rectangle().fill(Color(0xf6f6f4)).frame(height: 3).scaleEffect(x: on ? 1 : 0, anchor: .leading).animation(calm ? nil : .timingCurve(0.3, 0, 0.1, 1, duration: 0.5), value: on) }
            .contentShape(.rect)
        }
        .buttonStyle(Plain()).onHover { hovered = $0 }.hand().accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// While a song plays: that a release is in, over the bar. And that a new version is ready, for as long as it is not put away.
/// What the bar has to say of its own goes first.
struct BarNews: View {
    let app: AppModel
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window

    var body: some View {
        let news = app.news
        ZStack {
            if let one = news.says, app.player.said.words.isEmpty {
                let row = window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 16))
                row {
                    Text("Release \(one.release) is in: \(one.name)").bodyText().foregroundStyle(palette.ink)
                    HStack(spacing: 8) {
                        BracketKey(words: "What's new", press: news.openUnseen)
                        SignKey(sign: "out", words: "Close", size: CGSize(width: 32, height: 32), icon: 14, press: news.hush)
                    }
                    .onHover { news.isPointed = $0 }
                }
                .padding(EdgeInsets(top: 13, leading: 17, bottom: 13, trailing: 13))
                .frame(maxWidth: window.isSmall ? .infinity : min(0.7 * window.width, 680), alignment: .leading).fixedSize(horizontal: !window.isSmall, vertical: true)
                .background(Color(0x101215))
                .edged(.card, Color(0xffffff, 0x30 / 255.0))
                .transition(.opacity)
            } else if app.updates.isNoted, app.player.said.words.isEmpty { UpdateNote(app: app).transition(.opacity) }
        }
        .animation(.easeOut(duration: 0.3), value: news.says)
        .animation(.easeOut(duration: 0.3), value: app.updates.isNoted)
    }
}

/// "An update is available". A press on it opens the box with the two versions and Update.
private struct UpdateNote: View {
    let app: AppModel
    @State private var hovered = false
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    var body: some View {
        let updates = app.updates, row = window.isSmall ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12)) : AnyLayout(HStackLayout(spacing: 16))
        row {
            VStack(alignment: .leading, spacing: 2) {
                Text(updates.note).bodyText().foregroundStyle(palette.ink).fixedSize(horizontal: false, vertical: true)
                if window.isSmall { which }
            }
            .accessibilityElement(children: .combine)
            if !window.isSmall { which }
            if !updates.isComing {
                HStack(spacing: 8) {
                    BracketKey(words: "See it", press: app.asksForUpdate)
                    SignKey(sign: "out", words: "Close", size: CGSize(width: 32, height: 32), icon: 14, press: updates.putsAway)
                }
            }
        }
        .padding(EdgeInsets(top: 13, leading: 17, bottom: 13, trailing: 13))
        .frame(maxWidth: window.isSmall ? .infinity : min(0.7 * window.width, 680), alignment: .leading).fixedSize(horizontal: !window.isSmall, vertical: true)
        .background(Color(0x101215))
        .edged(.card, Color(0xffffff, (hovered ? 0x66 : 0x30) / 255.0))
        .contentShape(.rect)
        .onTapGesture(perform: app.asksForUpdate)
        .onHover { hovered = $0 }
        .hand()
    }
    private var which: some View { Text(app.updates.newest(isCanary: app.isCanary)).data().foregroundStyle(palette.inkMuted).lineLimit(1) }
}

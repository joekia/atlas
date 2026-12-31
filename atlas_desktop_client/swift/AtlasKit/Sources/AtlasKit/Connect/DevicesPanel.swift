import SwiftUI

/// The Devices sheet, in the side place: where you hear music at the top, then your other devices with what they play, and where
/// the sound of this one goes (Joey's yes to `hub/connect-draft-dec-28/3-one-button-all-devices.png`, Dec 28).
struct DevicesPanel: View {
    let app: AppModel
    @Environment(\.palette) private var palette

    var body: some View {
        let connect = app.connect, held = connect.other.map(connect.shown)
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Text("Devices").type(.display, 28, line: 28, tracking: 0.012).textCase(.uppercase).frame(height: 32).accessibilityAddTraits(.isHeader)
                Group {
                    if let held { HeldCard(app: app, device: held) } else { OwnCard(app: app) }
                }
                .padding(.top, 12)
                if let said = connect.said { Text(said).small().foregroundStyle(palette.signal).fixedSize(horizontal: false, vertical: true).padding(.top, 10) }
                head("Your ATLAS")
                if held != nil { OwnRow(app: app) }
                ForEach(connect.others.filter { $0.device != connect.held }) { DeviceRow(app: app, device: connect.shown($0)) }
                if !connect.isOn { Text("Atlas can't be asked right now. Your devices come back by themselves.").small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).padding(.vertical, 10) }
                else if connect.others.isEmpty { Text("ATLAS on your other devices shows here once it is open there.").small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).padding(.vertical, 10) }
                #if os(macOS)
                head("Sound of this Mac")
                SoundRows(settings: app.settings, airPlay: app.airPlay)
                #else
                head("Sound of \(Self.here.replacingOccurrences(of: "T", with: "t", options: .anchored))")
                Row(sign: "airplay", name: "AirPlay and Bluetooth…") { Text("Opens Apple's own list") } end: { if let name = SoundRoute.shared.name { Text(name).data().foregroundStyle(palette.ink).lineLimit(1).frame(maxWidth: 130, alignment: .trailing) } }
                    .overlay { RouteKey().accessibilityLabel("AirPlay and Bluetooth") }
                #endif
            }
            .padding(.bottom, 14)
        }
        .scrollIndicators(.never)
        .scrollBounceBehavior(.basedOnSize)
        .task {
            #if os(macOS)
            app.settings.askSound()
            #endif
            await connect.ask()
        }
    }

    private func head(_ words: String) -> some View {
        Text(words).label().foregroundStyle(palette.inkFaint).padding(.top, 20).padding(.bottom, 9).accessibilityAddTraits(.isHeader)
    }

    static let here: String = {
        #if os(macOS)
        "This Mac"
        #else
        UIDevice.current.userInterfaceIdiom == .pad ? "This iPad" : "This iPhone"
        #endif
    }()
    static let hereSign: String = {
        #if os(macOS)
        "mac"
        #else
        UIDevice.current.userInterfaceIdiom == .pad ? "pad" : "phone"
        #endif
    }()
}

/// Music plays there now.
private struct PlaysMark: View {
    @Environment(\.palette) private var palette
    var body: some View {
        HStack(alignment: .bottom, spacing: 2) { ForEach([5.0, 10, 7], id: \.self) { high in Rectangle().fill(palette.signal).frame(width: 2, height: high) } }
            .frame(height: 10, alignment: .bottom).accessibilityLabel("Plays now")
    }
}

/// The card of the device you hear or control, in the light of its cover.
private struct Card<Time: View, Keys: View>: View {
    let app: AppModel
    let sign: String, name: String
    let song: Song?
    let goes: Bool
    @ViewBuilder let time: Time
    @ViewBuilder let keys: Keys
    private let muted = Color(0xffffff, 0xd1 / 255.0)

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 9) {
                SignView(name: sign, size: 16)
                Text(name).type(.display, 20, line: 20, tracking: 0.01).textCase(.uppercase).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                time.data().foregroundStyle(muted).fixedSize()
            }
            .frame(height: 20)
            HStack(spacing: 12) {
                if let song { Sleeve(app: app, cover: song.cover, of: song.album_id).frame(width: 44, height: 44) }
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 7) {
                        if goes { PlaysMark() }
                        Text(song.map { AtlasKit.name($0.title, or: "No title") } ?? "Nothing is playing").type(.sansSemi, 14, line: 20)
                    }
                    if let song { Text(who(song)).small().foregroundStyle(muted) }
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            keys
        }
        .foregroundStyle(.white)
        .padding(12)
        .background { CardLight(app: app, cover: song?.cover) }
        .clipped()
        .overlay { Rectangle().strokeBorder(Color(0xffffff, 0x2e / 255.0)) }
    }
}

private struct OwnCard: View {
    let app: AppModel
    var body: some View {
        Card(app: app, sign: DevicesPanel.hereSign, name: DevicesPanel.here, song: app.player.song, goes: app.player.shown.goes) {
            #if os(iOS)
            if let name = SoundRoute.shared.name { return Text(SoundRoute.shared.isAirPlay ? "\(name), by AirPlay" : name) }
            #endif
            return app.player.song == nil ? Text("") : Text("\(clock(Double(app.player.second))) / \(clock(app.player.shown.length))")
        } keys: { EmptyView() }
    }
}

private struct HeldCard: View {
    let app: AppModel
    let device: ConnectModel.Device
    #if os(iOS)
    private static let key = CGSize(width: 40, height: 40)
    #else
    private static let key = CGSize(width: 32, height: 32)
    #endif
    var body: some View {
        let connect = app.connect, keys = connect.remote.shown.keys
        Card(app: app, sign: device.sign, name: device.called, song: connect.remote.song, goes: device.goes) { Text("you control it") } keys: {
            HStack(spacing: 4) {
                SignKey(sign: "previous", words: keys.previous.words, can: keys.previous.can, size: Self.key, icon: 14, rests: .white) { connect.remote.press("previous") }
                SignKey(sign: keys.play.sign, words: keys.play.words, can: keys.play.can, main: true, size: Self.key, icon: 14) { connect.remote.press("play") }
                SignKey(sign: "next", words: keys.next.words, can: keys.next.can, size: Self.key, icon: 14, rests: .white) { connect.remote.press("next") }
                Spacer(minLength: 0)
                HereKey(connect: connect, device: device, ground: Color(0x050505, 0x40 / 255.0))
            }
        }
    }
}

private struct HereKey: View {
    let connect: ConnectModel
    let device: ConnectModel.Device
    var ground: Color?
    var body: some View {
        if device.gives { BracketKey(words: connect.brings == device.id ? "One moment" : "Play here", can: connect.brings == nil, isTight: true, ground: ground) { Task { await connect.bring(device.id) } }.accessibilityHint("Brings the queue of \(device.called) to this device") }
    }
}

/// One device: its sign, its name, a line under it, and a key at its end.
private struct Row<Under: View, End: View>: View {
    let sign: String, name: String
    var isAway = false
    var help = ""
    var press: (() -> Void)?
    @ViewBuilder let under: Under
    @ViewBuilder let end: End
    @State private var hovered = false
    @Environment(\.palette) private var palette

    var body: some View {
        HStack(spacing: 11) {
            HStack(spacing: 11) {
                SignView(name: sign, size: 16).foregroundStyle(hovered && press != nil ? palette.ink : palette.inkMuted)
                VStack(alignment: .leading, spacing: 0) {
                    Text(name).type(.sansMedium, 14, line: 19).foregroundStyle(isAway ? palette.inkMuted : palette.ink)
                    under.small().foregroundStyle(palette.inkMuted)
                }
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .contentShape(.rect)
            .onTapGesture { press?() }
            .onHover { hovered = $0 }
            .hand(press != nil)
            .help(help)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(press == nil ? [] : .isButton)
            .accessibilityAction { press?() }
            end
        }
        .padding(.vertical, 10)
        .overlay(alignment: .top) { Rectangle().fill(palette.line).frame(height: 1) }
    }
}

private struct DeviceRow: View {
    let app: AppModel
    let device: ConnectModel.Device
    var body: some View {
        let can = device.isHere && device.song != nil
        Row(sign: device.sign, name: device.called, isAway: !device.isHere, help: can ? "Control \(device.called) from here" : "", press: can ? { app.connect.control(device.id) } : nil) {
            HStack(spacing: 6) {
                if device.goes { PlaysMark() }
                Text(words)
            }
        } end: { HereKey(connect: app.connect, device: device) }
    }

    private var words: String {
        guard device.isHere else { return ConnectModel.ago(device.away ?? 0) }
        guard let song = device.song else { return "Nothing plays there" }
        return ([device.goes ? nil : "Paused", name(song.title, or: "No title"), song.artist].compactMap { $0 }.filter { !$0.isEmpty }).joined(separator: " · ")
    }
}

private struct OwnRow: View {
    let app: AppModel
    var body: some View {
        let song = app.player.song, goes = app.player.shown.goes
        Row(sign: DevicesPanel.hereSign, name: DevicesPanel.here) {
            HStack(spacing: 6) {
                if goes { PlaysMark() }
                Text(song.map { [goes ? nil : "Paused", name($0.title, or: "No title"), $0.artist].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ") } ?? "Nothing plays here")
            }
        } end: { BracketKey(words: "Back", isTight: true) { app.connect.back() }.accessibilityHint("The keys on the bar work here again") }
    }
}

#if os(macOS)
/// What this Mac can play through. The same choice as in Settings.
private struct SoundRows: View {
    let settings: SettingsModel
    let airPlay: AirPlay?
    @Environment(\.palette) private var palette
    var body: some View {
        let isAway = airPlay?.isOn == true
        let devices = settings.sound.devices, isPicked = devices.contains(where: \.chosen)
        row("What the system plays through", sign: "speaker", on: !isPicked, name: nil)
        ForEach(devices, id: \.name) { row($0.name, sign: "box", on: $0.chosen, name: $0.name) }
        if let airPlay {
            Row(sign: "airplay", name: "AirPlay…", help: "Opens Apple's list of speakers", press: { airPlay.pick() }) { Text(isAway ? airPlay.speaker ?? "Only for ATLAS" : "HomePods and others, only for ATLAS") } end: { if isAway { inUse } }
                .background { AirPlay.Key(airPlay: airPlay).opacity(0).allowsHitTesting(false).accessibilityHidden(true) }
        }
        if isAway {
            Text("Through Apple's player, so not bit-perfect, and with a short gap between songs. Press an output above to come back.").small().foregroundStyle(palette.inkMuted).fixedSize(horizontal: false, vertical: true).padding(.top, 4)
        } else if !settings.sound.said.isEmpty { Text(settings.sound.said).small().foregroundStyle(settings.sound.wrong ? palette.signal : palette.inkMuted).fixedSize(horizontal: false, vertical: true).padding(.top, 4) }
    }

    private func row(_ words: String, sign: String, on: Bool, name: String?) -> some View {
        let isAway = airPlay?.isOn == true, inUse = on && !isAway
        return Row(sign: sign, name: words, help: inUse ? "" : "Play through this", press: inUse ? nil : {
            // The output first, so that the engine begins there and not on the one before.
            if !on { settings.pick(sound: name) }
            airPlay?.leave()
        }) { EmptyView() } end: { if inUse { self.inUse } }
    }

    private var inUse: some View { Text("in use").data().foregroundStyle(palette.ink) }
}
#endif

/// The light of a cover on a card. It is much larger than the card; cut off for the eye, it would still take the presses all round.
struct CardLight: View {
    let app: AppModel
    let cover: String?
    var body: some View {
        GeometryReader { room in
            // On black its edges fade, so the card is darker towards them. Over the light of a page it is even.
            let more = app.isLit ? 1.6 : 1
            Color.clear.overlay { CoverView(covers: app.covers, path: Covers.path(cover)).frame(width: room.size.width * 1.6, height: room.size.width * 1.6) }
                .frame(width: room.size.width * more, height: room.size.height * more)
                .clipped()
                .blur(radius: 22).saturation(1.7).colorMultiply(Color(white: 0.36))
                .position(x: room.size.width / 2, y: room.size.height / 2)
        }
        .allowsHitTesting(false)
    }
}

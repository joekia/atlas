#if os(iOS)
import SwiftUI

/// All that can be set and done on the map, in one key that floats over it.
struct MapKey: View {
    let map: MapModel
    @Environment(\.palette) private var palette

    var body: some View {
        if let tools = map.tools {
            Menu {
                ControlGroup {
                    shape(.decades, "rings", "Decades", tools)
                    shape(.years, "years", "Years", tools)
                    shape(.sound, "genres", "Sound", tools)
                }
                // It stays open for these: one press is seldom enough.
                ControlGroup {
                    Button { map.press(.farther) } label: { PopoutRow("less", "Zoom out") }.disabled(!tools.farther)
                    Button { map.press(.closer) } label: { PopoutRow("more", "Zoom in") }.disabled(!tools.closer)
                    Button { map.press(.middle) } label: { PopoutRow("centre", "Center") }
                }
                .menuActionDismissBehavior(.disabled)
                Picker(selection: Binding { tools.genre } set: { map.press(genre: $0) }) {
                    ForEach(tools.genres, id: \.id) { Text($0.name).tag($0.id) }
                } label: { PopoutRow("sift", tools.genre == "-1" ? "Genre" : tools.genres.first { $0.id == tools.genre }?.name ?? "Genre") }
                .pickerStyle(.menu)
                Section(tools.song) {
                    Button { map.press(.play) } label: { PopoutRow("play", "Play this song") }
                    Button { map.press(.next) } label: { PopoutRow("playNext", "Play next") }
                    Button { map.press(.last) } label: { PopoutRow("playLast", "Play last") }
                }
                Section {
                    Button { map.press(.mix) } label: { PopoutRow("mix", "Daily mix") }
                    Button { map.press(.alone) } label: { PopoutRow("hide", "Only the map") }
                }
            } label: {
                SignView(name: "sliders", size: 20).foregroundStyle(palette.ink).frame(width: 52, height: 52).floats(round: 26)
            }
            .menuOrder(.fixed)
            .accessibilityLabel("The map's settings")
        }
    }

    private func shape(_ shape: MapModel.Tools.Shape, _ sign: String, _ words: String, _ tools: MapModel.Tools) -> some View {
        Toggle(isOn: Binding { tools.shape == shape } set: { _ in map.press(shape: shape) }) { PopoutRow(sign, words) }
    }
}
#endif

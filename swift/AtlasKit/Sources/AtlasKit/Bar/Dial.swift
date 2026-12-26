import SwiftUI

/// The volume, as a wheel that is turned by going left and right: 240 points are the whole of it, and with Shift 1200. A
/// double press puts it at the full volume, where the samples are left untouched.
struct Dial: View {
    let player: Player
    @State private var hovered = false
    /// While it is held: where the pointer was, and how loud that is, with its fractions.
    @State private var grip: (x: Double, value: Double)?
    @FocusState private var focused: Bool
    @Environment(\.accessibilityReduceMotion) private var calm
    private static let metal = Color(0xb5c1cf)

    var body: some View {
        let percent = player.shown.volume.percent
        VStack(spacing: 0) {
            wheel(percent)
                .frame(width: 52, height: 52)
                .keyRing(focused) { Circle().inset(by: -4).stroke(Self.metal, lineWidth: 2) }
                .contentShape(.circle)
                .gesture(DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        guard let grip else { return self.grip = (drag.startLocation.x, percent) }
                        let value = min(100, max(0, grip.value + (drag.location.x - grip.x) * 100 / (isFine ? 1200 : 240)))
                        self.grip = (drag.location.x, value)
                        if value.rounded() != player.shown.volume.percent { player.turn(to: value) }
                    }
                    .onEnded { _ in grip = nil })
                .simultaneousGesture(TapGesture(count: 2).onEnded { player.turn(to: 100) })
                .onHover { hovered = $0 }
                .focusable()
                .focused($focused)
                .focusEffectDisabled()
                #if os(macOS)
                .pointerStyle(.columnResize)
                .onKeyPress(keys: [.leftArrow, .rightArrow, .upArrow, .downArrow]) { key in
                    guard key.modifiers.isDisjoint(with: [.command, .shift, .option]) else { return .ignored }
                    player.turn(to: percent + ([.rightArrow, .upArrow].contains(key.key) ? 1 : -1))
                    return .handled
                }
                .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { _ in grip = nil }
                #endif
                .help("Drag left or right · Shift for fine adjustment · Double-click for full volume")
                .accessibilityRepresentation {
                    Slider(value: .init(get: { percent }, set: { player.turn(to: $0) }), in: 0...100, step: 1) { Text("Volume") }.accessibilityValue("\(Int(percent))%")
                }
            Text(player.shown.volume.words).type(.mono, 10, line: 12.5).foregroundStyle(Color(0xbac2cb)).fixedSize().frame(height: 12.5).accessibilityHidden(true)
        }
    }

    private var isFine: Bool {
        #if os(macOS)
        NSEvent.modifierFlags.contains(.shift)
        #else
        false
        #endif
    }

    private func wheel(_ percent: Double) -> some View {
        ZStack {
            Circle().fill(RadialGradient(stops: [.init(color: Color(0x050507), location: 0.72), .init(color: Color(0x050507, 0), location: 0.9)], center: .center, startRadius: 0, endRadius: 26))
            Scale().fill(Self.metal).opacity(hovered || focused || grip != nil ? 1 : 0.58)
            // The socket.
            Circle()
                .fill(LinearGradient(stops: [.init(color: Color(0x08090c), location: 0.05), .init(color: Color(0x191b20), location: 0.5), .init(color: Color(0x090a0b), location: 1)], angle: 140)
                    .shadow(.inner(color: .black, radius: 3, x: 1, y: 2)).shadow(.inner(color: .black, radius: 1))
                    .shadow(.drop(color: Color(0xffffff, 0x32 / 255.0), radius: 0.5, y: 1.5)).shadow(.drop(color: .black, radius: 0.5, y: -1)))
                .frame(width: 40.56, height: 40.56)
            grip_(percent).frame(width: 34.07, height: 34.07).brightness(0).colorMultiply(.white).modifier(Bright(on: hovered || grip != nil))
        }
    }

    private func grip_(_ percent: Double) -> some View {
        ZStack {
            Circle()
                .fill(EllipticalGradient(stops: [.init(color: Color(0x62666c), location: 0), .init(color: Color(0x363a40), location: 0.46), .init(color: Color(0x191b20), location: 0.75), .init(color: Color(0x0d0f12), location: 1)], center: UnitPoint(x: 0.36, y: 0.24), startRadiusFraction: 0, endRadiusFraction: 0.996)
                    .shadow(.inner(color: Color(0xffffff, 0x30 / 255.0), radius: 0.5, x: 1, y: 1)).shadow(.inner(color: Color(0x000000, 0x77 / 255.0), radius: 1, x: -1, y: -2))
                    .shadow(.drop(color: Color(0x000000, 0xee / 255.0), radius: 3, y: 3)))
            Circle()
                .fill(LinearGradient(stops: [.init(color: Color(0x2c2f35), location: 0), .init(color: Color(0x383c42), location: 1)], angle: 125)
                    .shadow(.inner(color: Color(0x101113, 0x8f / 255.0), radius: 1, x: 1, y: 1)).shadow(.drop(color: Color(0xffffff, 0x1c / 255.0), radius: 0.5, y: 1)))
                .frame(width: 21.12, height: 21.12)
            Capsule().fill(Self.metal).shadow(color: Self.metal, radius: 2.5).frame(width: 2.38, height: 6.13)
                .position(x: 15.84 + 1.19, y: 1.36 + 3.07)
                .rotationEffect(.degrees(-135 + 2.7 * percent))
                .animation(grip != nil || calm ? nil : .easeOut(duration: 0.095), value: percent)
        }
    }

    /// CSS makes a thing brighter by multiplying it.
    private struct Bright: ViewModifier {
        let on: Bool
        func body(content: Content) -> some View { content.overlay { if on { Circle().fill(.white.opacity(0.18)).blendMode(.colorDodge) } }.compositingGroup() }
    }

    /// 21 marks from -135 to 135 degrees, 0 being up.
    private struct Scale: Shape {
        func path(in room: CGRect) -> Path {
            Path { path in
                let out = room.width / 2, in_ = out * 0.89
                for mark in 0...20 {
                    let turn = Angle.degrees(-135 + 13.5 * Double(mark) - 90), half = Angle.degrees(0.95)
                    path.move(to: CGPoint(x: room.midX + in_ * cos((turn - half).radians), y: room.midY + in_ * sin((turn - half).radians)))
                    path.addArc(center: CGPoint(x: room.midX, y: room.midY), radius: out, startAngle: turn - half, endAngle: turn + half, clockwise: false)
                    path.addArc(center: CGPoint(x: room.midX, y: room.midY), radius: in_, startAngle: turn + half, endAngle: turn - half, clockwise: true)
                    path.closeSubpath()
                }
            }
        }
    }
}

extension LinearGradient {
    /// As CSS has it, for a square: 0 degrees goes up and 90 to the right, and the corners get the colours of the ends.
    init(stops: [Gradient.Stop], angle: Double) {
        let turn = angle * .pi / 180, reach = (abs(sin(turn)) + abs(cos(turn))) / 2
        self.init(stops: stops, startPoint: UnitPoint(x: 0.5 - sin(turn) * reach, y: 0.5 + cos(turn) * reach), endPoint: UnitPoint(x: 0.5 + sin(turn) * reach, y: 0.5 - cos(turn) * reach))
    }
}

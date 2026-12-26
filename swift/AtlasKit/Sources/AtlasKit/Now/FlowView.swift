import Metal
import QuartzCore
import SwiftUI

/// Draws the flowing colours over its whole room, about thirty times a second while the music goes, and not at all once
/// they have come to rest or can't be seen.
struct FlowView {
    /// The dots of the cover on show (`Colours.dots`), and whose cover it is.
    let dots: [UInt8]?
    let of: String
    let goes: Bool
    let calm: Bool

    @MainActor func update(_ view: FlowCanvas) {
        view.show(dots, of: of, calm: calm)
        view.goes = goes
    }
}

#if os(macOS)
extension FlowView: NSViewRepresentable {
    func makeNSView(context: Context) -> FlowCanvas { FlowCanvas() }
    func updateNSView(_ view: FlowCanvas, context: Context) { update(view) }
    static func dismantleNSView(_ view: FlowCanvas, coordinator: ()) { view.stop() }
}
#else
extension FlowView: UIViewRepresentable {
    func makeUIView(context: Context) -> FlowCanvas { FlowCanvas() }
    func updateUIView(_ view: FlowCanvas, context: Context) { update(view) }
    static func dismantleUIView(_ view: FlowCanvas, coordinator: ()) { view.stop() }
}
#endif

final class FlowCanvas: PlatformView {
    private var flow = Flow()
    private var of = ""
    private var link: CADisplayLink?
    private var last = 0.0
    private let glass = Glass.shared
    private let metal = CAMetalLayer()
    private var calm = false
    var goes = false { didSet { if goes != oldValue { run() } } }

    override init(frame: CGRect) {
        super.init(frame: frame)
        metal.device = glass?.device
        metal.pixelFormat = .bgra8Unorm
        metal.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
        metal.isOpaque = true
        metal.framebufferOnly = true
        // One dot a point, also on a screen that has four there: nothing in it is sharp.
        metal.contentsScale = 1
        metal.maximumDrawableCount = 2
        #if os(macOS)
        wantsLayer = true
        layer?.addSublayer(metal)
        #else
        layer.addSublayer(metal)
        isUserInteractionEnabled = false
        #endif
    }

    required init?(coder: NSCoder) { fatalError() }

    func show(_ dots: [UInt8]?, of: String, calm: Bool) {
        self.calm = calm
        guard let dots, of != self.of else { return }
        self.of = of
        flow.turn(to: Flow.wearable(dots, main: Colours.main(of: dots)))
        run()
    }

    func stop() {
        link?.invalidate()
        link = nil
    }

    private func fits() {
        guard metal.frame != bounds, bounds.width > 0 else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        metal.frame = bounds
        metal.drawableSize = CGSize(width: bounds.width.rounded(), height: bounds.height.rounded())
        CATransaction.commit()
        run()
    }

    #if os(macOS)
    override func layout() { super.layout(); fits() }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        guard let window else { return stop() }
        NotificationCenter.default.addObserver(self, selector: #selector(seen), name: NSWindow.didChangeOcclusionStateNotification, object: window)
        run()
    }

    @objc private func seen() { run() }
    private var isSeen: Bool { window?.occlusionState.contains(.visible) ?? false }
    private func makeLink() -> CADisplayLink { displayLink(target: self, selector: #selector(step)) }
    #else
    override func layoutSubviews() { super.layoutSubviews(); fits() }
    override func didMoveToWindow() {
        super.didMoveToWindow()
        NotificationCenter.default.removeObserver(self)
        if window != nil { NotificationCenter.default.addObserver(self, selector: #selector(seen), name: Sight.changed, object: nil) }
        window == nil ? stop() : run()
    }

    @objc private func seen() { isSeen ? run() : stop() }
    private var isSeen: Bool { window != nil && !Sight.shared.isOut }
    private func makeLink() -> CADisplayLink { CADisplayLink(target: self, selector: #selector(step)) }
    #endif

    private func run() {
        guard link == nil, !of.isEmpty, metal.drawableSize.width > 1 else { return }
        // Behind other windows nothing moves. What stands there is right all the same when it comes to light.
        guard isSeen else {
            #if os(macOS)
            draw(0, calm: true)
            #endif
            return
        }
        let link = makeLink()
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 30, preferred: 30)
        link.add(to: .main, forMode: .common)
        self.link = link
        last = 0
    }

    @objc private func step(_ link: CADisplayLink) {
        guard isSeen else { return stop() }
        let passed = last > 0 ? min(0.1, link.timestamp - last) : 0.033
        // A screen that can't go at thirty calls more often.
        guard passed >= 0.03 else { return }
        last = link.timestamp
        if !draw(passed, calm: calm) { stop() }
    }

    /// False once it has come to rest.
    @discardableResult private func draw(_ passed: Double, calm: Bool) -> Bool {
        let goesOn = flow.step(passed, goes: goes, calm: calm)
        Probe.time("grid") { flow.draw(tall: bounds.height / max(1, bounds.width)) }
        glass?.draw(flow.grid, on: metal)
        return goesOn
    }
}

/// What draws the grid at every point of the window. Between the dots of the grid it goes by the sixteen around each
/// place, so that there is no corner in it anywhere, and each dot is lighter or darker by less than one step, by chance,
/// so that the dark shows no rings. The same as in `app/ui/dressed.js`.
@MainActor
final class Glass {
    static let shared = Glass()

    let device: any MTLDevice
    private let line: any MTLCommandQueue
    private let program: any MTLRenderPipelineState
    // One is written while the chip still reads the others.
    private let grids: [any MTLTexture]
    private var turn = 0
    /// How many pictures were drawn.
    private(set) var drawn = 0
    private var halves = [SIMD4<Float16>](repeating: .zero, count: Flow.wide * Flow.high)

    private init?() {
        guard let device = MTLCreateSystemDefaultDevice(), let line = device.makeCommandQueue(), let library = try? device.makeLibrary(source: Self.source, options: nil) else { return nil }
        let how = MTLRenderPipelineDescriptor()
        how.vertexFunction = library.makeFunction(name: "whole")
        how.fragmentFunction = library.makeFunction(name: "glass")
        how.colorAttachments[0].pixelFormat = .bgra8Unorm
        guard let program = try? device.makeRenderPipelineState(descriptor: how) else { return nil }
        let grid = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba16Float, width: Flow.wide, height: Flow.high, mipmapped: false)
        grids = (0..<3).compactMap { _ in device.makeTexture(descriptor: grid) }
        guard grids.count == 3 else { return nil }
        (self.device, self.line, self.program) = (device, line, program)
    }

    func draw(_ dots: Flow.Dots, on layer: CAMetalLayer) {
        guard let drawable = Probe.time("drawable", { layer.nextDrawable() }) else { return }
        for at in dots.indices { halves[at] = SIMD4<Float16>(dots[at]) }
        turn = (turn + 1) % grids.count
        drawn += 1
        grids[turn].replace(region: MTLRegionMake2D(0, 0, Flow.wide, Flow.high), mipmapLevel: 0, withBytes: halves, bytesPerRow: Flow.wide * 8)
        let pass = MTLRenderPassDescriptor()
        pass.colorAttachments[0].texture = drawable.texture
        pass.colorAttachments[0].loadAction = .dontCare
        pass.colorAttachments[0].storeAction = .store
        guard let work = line.makeCommandBuffer(), let pen = work.makeRenderCommandEncoder(descriptor: pass) else { return }
        pen.setRenderPipelineState(program)
        pen.setFragmentTexture(grids[turn], index: 0)
        pen.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        pen.endEncoding()
        work.present(drawable)
        work.commit()
    }

    private static let source = """
    #include <metal_stdlib>
    using namespace metal;

    struct Place { float4 at [[position]]; float2 part; };

    vertex Place whole(uint n [[vertex_id]]) {
      float2 at = float2(n == 1 ? 3 : -1, n == 2 ? 3 : -1);
      return { float4(at, 0, 1), float2((at.x + 1) / 2, (1 - at.y) / 2) };
    }

    static float chance(float2 at) {
      float3 p = fract(at.xyx * float3(.1031, .1030, .0973));
      p += dot(p, p.yzx + 33.33);
      return fract((p.x + p.y) * p.z);
    }

    static float3 between(texture2d<float> grid, float2 at) {
      constexpr sampler near_(filter::linear, address::clamp_to_edge);
      float2 many = float2(grid.get_width(), grid.get_height()), place = at * many - .5, whole = floor(place), f = place - whole, g = 1. - f;
      float2 w0 = g * g * g / 6., w1 = (4. + f * f * (3. * f - 6.)) / 6., w3 = f * f * f / 6., w2 = 1. - w0 - w1 - w3;
      float2 near = w0 + w1, far = w2 + w3;
      float2 a = (whole - .5 + w1 / near) / many, b = (whole + 1.5 + w3 / far) / many;
      return near.y * (near.x * grid.sample(near_, a).rgb + far.x * grid.sample(near_, float2(b.x, a.y)).rgb)
        + far.y * (near.x * grid.sample(near_, float2(a.x, b.y)).rgb + far.x * grid.sample(near_, b).rgb);
    }

    fragment float4 glass(Place place [[stage_in]], texture2d<float> grid [[texture(0)]]) {
      float down = place.part.y;
      float3 lab = between(grid, place.part) * (1. - .32 * smoothstep(0., 1., 1. - down / .24) - .4 * smoothstep(0., 1., (down - .66) / .34));
      float3 lms = float3(lab.x + .3963377774 * lab.y + .2158037573 * lab.z, lab.x - .1055613458 * lab.y - .0638541728 * lab.z, lab.x - .0894841775 * lab.y - 1.291485548 * lab.z);
      lms *= lms * lms;
      float3 lit = clamp(float3(dot(lms, float3(4.0767416621, -3.3077115913, .2309699292)), dot(lms, float3(-1.2684380046, 2.6097574011, -.3413193965)), dot(lms, float3(-.0041960863, -.7034186147, 1.707614701))), 0., 1.);
      lit = select(1.055 * pow(lit, 1. / 2.4) - .055, lit * 12.92, lit <= .0031308);
      float2 at = place.at.xy;
      return float4(lit + (float3(chance(at), chance(at + 61.7), chance(at + 113.1)) + float3(chance(at + 171.3), chance(at + 229.9), chance(at + 283.3)) - 1.) / 255., 1.);
    }
    """
}

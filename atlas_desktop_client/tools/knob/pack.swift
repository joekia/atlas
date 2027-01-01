// pack KIND IN.raw WIDTH HEIGHT PERCENT SIZE CORE OUTROOM OUTLIGHT      ("-" writes none)
//   KIND top: the plate fades out to clear. cap: a square out of the sheet, its edge fades. sheet: the whole panel.
import Foundation
import CoreGraphics
import ImageIO
let a = CommandLine.arguments, kind = a[1], w = Int(a[3])!, h = Int(a[4])!, percent = Double(a[5])!, size = Int(a[6])!, core = Float(a[7])!
let raw = try! Data(contentsOf: URL(fileURLWithPath: a[2])).withUnsafeBytes { Array($0.bindMemory(to: Float.self)) }
precondition(raw.count == w * h * 6)
typealias Plane = [Float]
func plane(_ n: Int) -> Plane { (0..<w * h).map { raw[$0 * 6 + n] } }
func calm(_ p: Plane) -> Plane {
    var q = p
    for y in 0..<h { for x in 0..<w {
        var near: [Float] = []
        for dy in -1...1 { for dx in -1...1 where (dx, dy) != (0, 0) { near.append(p[min(max(0, y + dy), h - 1) * w + min(max(0, x + dx), w - 1)]) } }
        near.sort(); let mid = (near[3] + near[4]) / 2
        if p[y * w + x] > mid * 2.5 + 0.02 { q[y * w + x] = mid }
    } }
    return q
}
func blur(_ p: Plane, _ sigma: Double) -> Plane {
    let r = Int(sigma * 3) + 1, k = (-r...r).map { Float(exp(-Double($0 * $0) / (2 * sigma * sigma))) }, sum = k.reduce(0, +)
    func mirror(_ i: Int, _ n: Int) -> Int { var i = abs(i); if i >= n { i = 2 * n - 2 - i }; return min(max(0, i), n - 1) }
    var t = p, q = p
    for y in 0..<h { for x in 0..<w { var s: Float = 0; for i in -r...r { s += k[i + r] * p[y * w + mirror(x + i, w)] }; t[y * w + x] = s / sum } }
    for y in 0..<h { for x in 0..<w { var s: Float = 0; for i in -r...r { s += k[i + r] * t[mirror(y + i, h) * w + x] }; q[y * w + x] = s / sum } }
    return q
}
func film(_ v: Float) -> Float { let x = max(0, v) * 0.92; return pow(min(1, max(0, (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14))), 1 / 2.2) }
let room = (0..<3).map { calm(plane($0)) }, own = calm(plane(3)), share = percent / 100
let strength = Float(percent <= 0 ? 0 : 0.28 + 2.6 * pow(share, 1.7)), glare = Float(0.85 + 0.6 * share)
// The blur goes by the width of the knob's own picture: the sheet shows 0.174 where the other shows 0.125, and the cap 0.42 of that.
let W = Double(w) * (kind == "top" ? 1 : 0.125 / 0.174) / (kind == "cap" ? 0.42 : 1)
let (b1, b2, b3) = (blur(own, W * 0.006), blur(own, W * 0.020), blur(own, W * 0.065))
let alpha = own.indices.map { film(strength * (own[$0] + glare * (0.55 * b1[$0] + 0.40 * b2[$0] + 0.30 * b3[$0]))) }
let bright: Float = kind == "top" ? 1 : 0.92
func edge(_ i: Int) -> Float {
    let x = (Double(i % w) + 0.5) / Double(w) * 2 - 1, y = (Double(i / w) + 0.5) / Double(h) * 2 - 1
    let t = switch kind { case "top": (hypot(x, y) - 0.88) / 0.11; case "cap": (hypot(x, y) - 0.86) / 0.12; default: 0.0 }, u = min(1, max(0, t))
    return Float(1 - u * u * (3 - 2 * u))
}
func save(_ name: String, _ px: (Int) -> (Float, Float, Float, Float)) {
    guard name != "-" else { return }
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    func b(_ v: Float) -> UInt8 { UInt8(min(255, max(0, v * 255 + 0.5))) }
    var bytes = [UInt8](repeating: 0, count: w * h * 4)
    for i in 0..<w * h { let p = px(i); (bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2], bytes[i * 4 + 3]) = (b(p.0 * p.3), b(p.1 * p.3), b(p.2 * p.3), b(p.3)) }
    let whole = CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: space, bitmapInfo: .init(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: CGDataProvider(data: Data(bytes) as CFData)!, decode: nil, shouldInterpolate: true, intent: .defaultIntent)!
    let high = size * h / w, isClear = kind != "sheet" || px(0).3 < 1
    let pen = CGContext(data: nil, width: size, height: high, bitsPerComponent: 8, bytesPerRow: 0, space: space, bitmapInfo: (isClear ? CGImageAlphaInfo.premultipliedLast : .noneSkipLast).rawValue)!
    pen.interpolationQuality = .high; pen.draw(whole, in: CGRect(x: 0, y: 0, width: size, height: high))
    let type = name.hasSuffix(".heic") ? "public.heic" : "public.png"
    let to = CGImageDestinationCreateWithURL(URL(fileURLWithPath: name) as CFURL, type as CFString, 1, nil)!
    CGImageDestinationAddImage(to, pen.makeImage()!, [kCGImageDestinationLossyCompressionQuality: 0.82] as CFDictionary); CGImageDestinationFinalize(to)
}
// The hot middle of the light is white, and it is in the room's picture: screen(room, core x alpha^10). The colour itself never gets whiter.
save(a[8]) { i in
    let hot = kind == "sheet" ? 0 : core * pow(alpha[i], 10)
    func lit(_ n: Int) -> Float { 1 - (1 - film(bright * room[n][i])) * (1 - hot) }
    return (lit(0), lit(1), lit(2), edge(i))
}
save(a[9]) { i in (1, 1, 1, alpha[i]) }

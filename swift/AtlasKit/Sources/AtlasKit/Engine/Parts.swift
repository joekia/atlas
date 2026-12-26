import AVFoundation
import UniformTypeIdentifiers

/// Hands a song or a video to Apple's player piece by piece, from the engine: it knows the sign-in, the player does not.
final class Parts: NSObject, AVAssetResourceLoaderDelegate, Sendable {
    private let queue = DispatchQueue(label: "local.atlas.swift.parts")
    private let engine: Engine

    init(_ engine: Engine) { self.engine = engine }

    /// What the engine has at a path, such as "/song/s-1". Whoever plays it holds on to this one: the asset does not.
    func asset(_ path: String) -> AVURLAsset? {
        guard let address = URL(string: "atlas-part://localhost\(path)") else { return nil }
        let asset = AVURLAsset(url: address)
        asset.resourceLoader.setDelegate(self, queue: queue)
        return asset
    }

    func resourceLoader(_ loader: AVAssetResourceLoader, shouldWaitForLoadingOfRequestedResource request: AVAssetResourceLoadingRequest) -> Bool {
        guard let path = request.request.url?.path(percentEncoded: true) else { return false }
        nonisolated(unsafe) let request = request
        Task { await serve(request, path) }
        return true
    }

    private func serve(_ request: AVAssetResourceLoadingRequest, _ path: String) async {
        nonisolated(unsafe) let request = request
        do {
            if let facts = request.contentInformationRequest {
                let answer = try await engine.media(path, range: "bytes=0-1")
                facts.contentType = answer.headers["Content-Type"].flatMap { UTType(mimeType: $0)?.identifier }
                facts.isByteRangeAccessSupported = answer.status == 206
                facts.contentLength = answer.headers["Content-Range"]?.split(separator: "/").last.flatMap { Int64($0) } ?? 0
            }
            if let wanted = request.dataRequest {
                var from = wanted.requestedOffset
                let end = wanted.requestsAllDataToEndOfResource ? Int64.max : from + Int64(wanted.requestedLength)
                while from < end, !request.isCancelled {
                    let answer = try await engine.media(path, range: end == .max ? "bytes=\(from)-" : "bytes=\(from)-\(end - 1)")
                    guard !answer.body.isEmpty else { break }
                    wanted.respond(with: answer.body)
                    from += Int64(answer.body.count)
                    if let whole = answer.headers["Content-Range"]?.split(separator: "/").last.flatMap({ Int64($0) }), from >= whole { break }
                }
            }
            if !request.isCancelled { request.finishLoading() }
        } catch {
            if !request.isCancelled { request.finishLoading(with: error) }
        }
    }
}

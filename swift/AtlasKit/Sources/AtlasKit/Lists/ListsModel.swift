import ImageIO
import SwiftUI
import UniformTypeIdentifiers

/// What can be done with playlists and folders. The playlists are Navidrome's own. Every change is made by the engine, which
/// asks Navidrome first whether things are still as the page shows them.
extension LibraryModel {
    // MARK: Changes

    /// Asks for a change, and says what went wrong. None when nothing was changed.
    @discardableResult
    func change<Told: Decodable & Sendable>(_ command: String, _ about: Json, as: Told.Type) async -> Told? {
        guard line.up else {
            say("Reconnect to edit playlists.")
            return nil
        }
        do throws(Because) {
            let told = try await engine.ask(command, about, as: Told.self)
            // What is kept for Back shows playlists as they were before.
            stale { $0.kind != .other }
            return told
        } catch {
            say(error.why, wrong: true)
            return nil
        }
    }

    /// Makes a change and, when it was made, asks for what is on show again.
    @discardableResult
    func changeAndShow(_ command: String, _ about: Json) async -> Bool {
        guard await change(command, about, as: Json.self) != nil else { return false }
        refresh()
        return true
    }

    private func shelf() async throws(Because) -> ListsPage {
        let got: Marked<ListsPage> = try await engine.ask("playlists", ["audiomuse": .yes(showsAudiomuse), "have": nil])
        guard let page = got.page else { throw Because(why: "Navidrome lists no playlists.") }
        return page
    }

    // MARK: Playlists

    /// Makes one, in this folder or at the top, and goes to it.
    func newList(in folder: String?) async {
        guard let name = await asks.name("New playlist", words: "Make it"), let made = await change("playlist_make", ["name": .text(name), "songs": []], as: Made.self) else { return }
        if let folder { await change("playlist_put", ["id": .text(made.id), "folder": .text(folder)], as: Json.self) }
        here?.isStale = true
        go(.playlist(made.id))
    }

    /// Asks which playlist these songs go to, and puts them in.
    func addToPlaylist(_ songs: [Song]) { Task { await add(songs) } }

    /// False when nothing was added.
    @discardableResult func add(_ songs: [Song]) async -> Bool {
        guard !songs.isEmpty else { return false }
        let lists: [ListCard]
        do throws(Because) { lists = ListCard.lastAddedFirst(try await shelf().lists.filter { $0.fixed != true }) } catch {
            say(error.why, wrong: true)
            return false
        }
        let ids = Json.list(songs.map { .text($0.id) })
        switch await asks.ask(.songs(songs.count, lists)) {
        case .make(let name)?:
            guard let made = await change("playlist_make", ["name": .text(name), "songs": ids], as: Made.self) else { return false }
            say("\(plural(songs.count, "song", "songs")) added to the new playlist \(made.name ?? name).")
        case .list(let id, let name)?:
            guard let done = await change("playlist_add", ["id": .text(id), "songs": ids], as: Added.self) else { return false }
            say(done.words(to: name))
        default: return false
        }
        return true
    }

    func pin(_ list: ListCard, _ on: Bool) { Task { await changeAndShow("playlist_pin", ["id": .text(list.id), "on": .yes(on)]) } }

    /// Plays one that is not open.
    func play(_ list: ListCard) async {
        do throws(Because) {
            let got: Marked<ListPage> = try await engine.ask("playlist", ["id": .text(list.id), "have": nil])
            if let songs = got.page?.tracks, !songs.isEmpty { play(songs, at: 0, from: list.from) }
        } catch { say(error.why, wrong: true) }
    }

    /// What the pencil offers for a playlist.
    func edits(_ list: ListCard) -> [PopMenu.Row] {
        let id = Json.text(list.id)
        var rows: [PopMenu.Row] = []
        if list.rules != nil { rows.append(.init("sift", "Change the rules") { self.go(.smart(list.id)) }) }
        rows.append(.init("rename", "Rename") { Task { if let name = await self.asks.name("Rename the playlist", list.name, words: "Rename") { await self.changeAndShow("playlist_rename", ["id": id, "name": .text(name)]) } } })
        rows.append(.init("picture", "New cover") { self.coverFor = list.id })
        rows.append(.init("noPicture", "Remove cover") {
            Task { if await self.asks.sure("Take the cover of \(list.name) off? Navidrome then makes one from its albums.", words: "Take it off") { await self.changeAndShow("playlist_cover", ["id": id, "picture": nil]) } }
        })
        rows.append(.init("folder", "Move to folder") { Task { await self.move(list) } })
        return rows
    }

    private func move(_ list: ListCard) async {
        let folders: [Folder]
        do throws(Because) {
            let page = try await shelf()
            if let why = page.why { throw Because(why: why) }
            folders = page.folders
        } catch { return say(error.why, wrong: true) }
        guard case .folder(let to)? = await asks.ask(.folder(title: "Move \(list.name) to", folders)) else { return }
        guard await change("playlist_put", ["id": .text(list.id), "folder": to.map(Json.text) ?? .none], as: Json.self) != nil else { return }
        if to != list.folder { keeps(.init(id: list.id, what: .list(was: list.folder))) }
        // On the page of all of them it has another place now.
        if let here, [.playlists, .folder].contains(here.place.kind) { await refreshed() }
        say(folders.first { $0.id == to }.map { "\(list.name) is in \($0.name) now." } ?? "\(list.name) is in no folder now.")
    }

    func delete(_ page: ListPage) async {
        let name = name(page.card.name), songs = page.tracks.count
        guard await asks.sure("Delete the playlist \(name)\(songs > 0 ? " with its \(plural(songs, "song", "songs"))" : "")? It goes from Navidrome and every player, and can't be brought back. The songs stay in your library.", words: "Delete it", warning: "Delete this playlist") else { return }
        if await change("playlist_delete", ["id": .text(page.card.id)], as: Json.self) != nil { leave(.playlist(page.card.id)) }
    }

    /// The song at a place goes to another place. Both are counted from 0.
    func move(in page: ListPage, _ from: Int, to: Int, _ pulls: Pulls) async {
        guard page.tracks.indices.contains(from), page.tracks.indices.contains(to), let at = page.tracks[from].at, let goal = page.tracks[to].at else { return }
        let song = page.tracks[from].id
        guard await change("playlist_move", ["id": .text(page.card.id), "at": .number(Double(at)), "song": .text(song), "to": .number(Double(goal))], as: Json.self) != nil else { return }
        keeps(.init(id: song, what: .song(list: page.card.id, at: goal, was: at)))
        let typed = pulls.focused != nil
        await refreshed()
        if typed { pulls.wants = to }
    }

    /// The same for all that were pulled along: they stand one after the other then, the first of them at `to`.
    func move(in page: ListPage, _ from: [Int], to: Int, _ pulls: Pulls) async {
        if from.count == 1 { return await move(in: page, from[0], to: to, pulls) }
        let ways = from.enumerated().compactMap { nth, one -> Way? in
            guard page.tracks.indices.contains(one), page.tracks.indices.contains(to + nth), let at = page.tracks[one].at, let goal = page.tracks[to + nth].at else { return nil }
            return Way(at: at, song: page.tracks[one].id, to: goal)
        }
        guard ways.count == from.count, await change("playlist_places", ["id": .text(page.card.id), "songs": .list(ways.map(\.told))], as: Json.self) != nil else { return }
        keeps(.init(id: page.card.id, what: .pile(ways)))
        handful.clear()
        await refreshed()
    }

    /// Takes songs out of a playlist, by their places on its page. They can be put back.
    @discardableResult func takeOut(of page: ListPage, _ all: [Int]) async -> Bool {
        let took = all.filter(page.tracks.indices.contains).compactMap { nth in page.tracks[nth].at.map { Taken(at: $0, song: page.tracks[nth].id) } }
        guard !took.isEmpty, await changeAndShow("playlist_take", ["id": .text(page.card.id), "songs": .list(took.map(\.told))]) else { return false }
        let one = Moved(id: page.card.id, what: .songs(took))
        keeps(one)
        // Somebody who went on meanwhile finds it with Cmd+Z, once back on this page.
        if here?.place == .playlist(page.card.id) { handful.note = .init(words: "\(plural(took.count, "song", "songs")) taken out", took: one) }
        return true
    }

    // MARK: Folders

    func newFolder(in folder: String?) async {
        if let name = await asks.name("New folder", words: "Make it") { await changeAndShow("folder_make", ["name": .text(name), "parent": folder.map(Json.text) ?? .none]) }
    }

    /// And for a folder.
    func edits(_ folder: Folder, _ folders: [Folder]) -> [PopMenu.Row] {
        let id = Json.text(folder.id)
        return [
            .init("rename", "Rename") { Task { if let name = await self.asks.name("Rename the folder", folder.name, words: "Rename") { await self.changeAndShow("folder_rename", ["id": id, "name": .text(name)]) } } },
            .init("folder", "Move to folder") {
                Task {
                    guard case .folder(let to)? = await self.asks.ask(.folder(title: "Move \(folder.name) to", ListsPage.without(folder.id, folders))) else { return }
                    await self.changeAndShow("folder_move", ["id": id, "parent": to.map(Json.text) ?? .none])
                }
            },
        ]
    }

    func delete(_ folder: Folder) async {
        guard await asks.sure("Delete the folder \(folder.name)? The playlists in it stay. They move up one.", words: "Delete it", warning: "Delete this folder") else { return }
        if await change("folder_delete", ["id": .text(folder.id)], as: Json.self) != nil { leave(.folder(folder.id), for: folder.parent.map(Place.folder) ?? .playlists) }
    }

    /// What was dragged was let go over a folder, or over the top.
    func put(list id: String, in folder: String?) {
        guard case .lists(let told)? = here?.content, let list = told.lists.first(where: { $0.id == id }) else { return }
        Task { await put(.init(id: id, what: .list(was: list.folder)), in: folder) }
    }
    func put(folder id: String, in parent: String?) {
        guard case .lists(let told)? = here?.content, let one = told.folders.first(where: { $0.id == id }) else { return }
        Task { await put(.init(id: id, what: .folder(was: one.parent)), in: parent) }
    }

    /// A playlist, a folder or a song in a playlist that was moved, and where it stood before.
    struct Moved: Equatable {
        enum What: Equatable { case list(was: String?), folder(was: String?), song(list: String, at: Int, was: Int), songs([Taken]), pile([Way]) }
        var id: String
        var what: What
        /// The playlist it is a song of.
        var list: String? { switch what { case .song(let list, _, _): list; case .songs, .pile: id; default: nil } }
    }
    /// A song that was taken out of a playlist, and its place there.
    struct Taken: Equatable {
        let at: Int, song: String
        var told: Json { ["at": .number(Double(at)), "song": .text(song)] }
    }

    /// A song that went to another place together with others.
    struct Way: Equatable {
        let at: Int, song: String, to: Int
        var told: Json { ["at": .number(Double(at)), "song": .text(song), "to": .number(Double(to))] }
        var back: Way { Way(at: to, song: song, to: at) }
    }

    private func put(_ one: Moved, in folder: String?) async {
        let to = folder.map(Json.text) ?? .none
        switch one.what {
        case .list(let was): guard was != folder, await changeAndShow("playlist_put", ["id": .text(one.id), "folder": to]) else { return }
        case .folder(let was): guard was != folder, await changeAndShow("folder_move", ["id": .text(one.id), "parent": to]) else { return }
        case .song, .songs, .pile: return
        }
        keeps(one)
    }

    private func keeps(_ one: Moved) {
        moved = (moved + [one]).suffix(30)
        handful.note = nil
    }

    /// Takes back the last move of what is on show: the playlists and folders, or the songs of one playlist. Pressed again it
    /// takes back the one before. False when there is none.
    func undoMove() -> Bool {
        let list: String?
        switch here?.place {
        case .playlists, .folder: list = nil
        case .playlist(let id): list = id
        default: return false
        }
        // A second press waits for the first: the places of the songs are counted from what it leaves.
        guard line.up, here?.isDrawn == true, let at = moved.lastIndex(where: { $0.list == list }) else { return false }
        guard !takesBack else { return true }
        takesBack = true
        let one = moved.remove(at: at)
        handful.note = nil
        Task {
            // One that can't be taken back any more, because its folder is gone, says so and is not tried again.
            switch one.what {
            case .list(let was): await changeAndShow("playlist_put", ["id": .text(one.id), "folder": was.map(Json.text) ?? .none])
            case .folder(let was): await changeAndShow("folder_move", ["id": .text(one.id), "parent": was.map(Json.text) ?? .none])
            case .song(let list, let at, let was): await changeAndShow("playlist_move", ["id": .text(list), "at": .number(Double(at)), "song": .text(one.id), "to": .number(Double(was))])
            case .songs(let took): await changeAndShow("playlist_back", ["id": .text(one.id), "songs": .list(took.map(\.told))])
            case .pile(let ways): await changeAndShow("playlist_places", ["id": .text(one.id), "songs": .list(ways.map(\.back.told))])
            }
            takesBack = false
        }
        return true
    }

    // MARK: A cover of one's own

    func send(cover file: URL, for id: String) async {
        let opened = file.startAccessingSecurityScopedResource()
        defer { if opened { file.stopAccessingSecurityScopedResource() } }
        guard let picture = await Self.small(file) else { return say("That file could not be read as a picture.", wrong: true) }
        say("Sending the cover to Navidrome.")
        await changeAndShow("playlist_cover", ["id": .text(id), "picture": picture])
    }

    /// A picture small enough to send: at most 1200 on its longer side, as a JPEG. That has no see-through parts, so they become
    /// the app's black.
    @concurrent static func small(_ file: URL) async -> Json? {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil) else { return nil }
        let how = [kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true, kCGImageSourceThumbnailMaxPixelSize: 1200] as [CFString: Any]
        guard let picture = CGImageSourceCreateThumbnailAtIndex(source, 0, how as CFDictionary),
              let pen = CGContext(data: nil, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { return nil }
        let all = CGRect(x: 0, y: 0, width: picture.width, height: picture.height), bytes = NSMutableData()
        pen.setFillColor(CGColor(srgbRed: 5 / 255, green: 5 / 255, blue: 5 / 255, alpha: 1))
        pen.fill(all)
        pen.draw(picture, in: all)
        guard let flat = pen.makeImage(), let written = CGImageDestinationCreateWithData(bytes, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(written, flat, [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary)
        return CGImageDestinationFinalize(written) ? .list((bytes as Data).map { .number(Double($0)) }) : nil
    }
}

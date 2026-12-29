import SwiftUI

/// The signs on the keys: thin lines with square ends, drawn in a square of 14. The same as in `app/ui/app.js` (SIGNS).
struct Sign: Sendable {
    struct Part: Sendable {
        let path: Path
        let fill: Bool
        let stroke: Double
        let square: Bool

        init(_ way: String, fill: Bool = false, stroke: Double = 0, square: Bool = false) {
            (path, self.fill, self.stroke, self.square) = (Path(svg: way), fill, stroke, square)
        }
    }

    static let all: [String: [Part]] = [
        // The one that plays next stands at the top of the list, the last one at its foot (Joey, Dec 29).
        "playNext": [.init("M1 5.5h5M1 9h12M1 12.5h12", stroke: 1.5, square: true), .init("M8 0v7l6-3.5z", fill: true)],
        "playLast": [.init("M1 1.5h12M1 5h12M1 8.5h5", stroke: 1.5, square: true), .init("M8 7v7l6-3.5z", fill: true)],
        "listAdd": [.init("M1 2h12M1 6h5M1 10h4M8 9h5M10.5 6.5v5", stroke: 1.5, square: true)],
        "screen": [.init("M1 2h12v8.2H1zM4.5 12.8h5", stroke: 1.5, square: true)],
        "video": [.init("M1 2.5h12v9H1z", stroke: 1.5, square: true), .init("M5.6 4.7 9.6 7l-4 2.3z", fill: true)],
        "whole": [.init("M1.5 5V1.5H5M9 1.5h3.5V5M12.5 9v3.5H9M5 12.5H1.5V9", stroke: 1.5, square: true)],
        "shrink": [.init("M5 1.5V5H1.5M12.5 5H9V1.5M9 12.5V9h3.5M1.5 9H5v3.5", stroke: 1.5, square: true)],
        "speaker": [.init("M1.5 5H4l3-2.7v9.4L4 9H1.5zM9.3 4.9c1 1.2 1 3 0 4.2M11.2 3.2c2 2.2 2 5.4 0 7.6", stroke: 1.5, square: true)],
        "rings": [.init("M1.4 7a5.6 5.6 0 1 0 11.2 0a5.6 5.6 0 1 0 -11.2 0z", stroke: 1.5, square: true), .init("M5 7a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z", stroke: 1.5, square: true), .init("M9.4 1.2h3.2v3.2H9.4z", fill: true)],
        "genres": [.init("M3 3.5 7 7l4.5-3M7 7l-2.5 4.5M7 7l4 3.5", stroke: 1), .init("M1.7 2.2h2.6v2.6H1.7zM5.4 5.4h3.2v3.2H5.4zM10.4 2.9h2.2v2.2h-2.2zM3.4 10.4h2.2v2.2H3.4zM9.8 9.3h2.4v2.4H9.8z", fill: true)],
        "years": [.init("M1.5 3h11v9.5h-11zM1.5 6h11M4.5 1.2V3M9.5 1.2V3", stroke: 1.5, square: true)],
        "less": [.init("M3 7h8", stroke: 1.5, square: true)],
        "more": [.init("M3 7h8M7 3v8", stroke: 1.5, square: true)],
        "centre": [.init("M7 1.5v2.2M7 10.3v2.2M1.5 7h2.2M10.3 7h2.2", stroke: 1.5, square: true), .init("M5.7 5.7h2.6v2.6H5.7z", fill: true)],
        "hide": [.init("M1 7c1.8-2.7 3.8-4 6-4s4.2 1.3 6 4c-1.8 2.7-3.8 4-6 4S2.8 9.7 1 7zM2.5 12.5l9-11", stroke: 1.5, square: true)],
        "devices": [.init("M9 8.5H1v-6h8v3M.5 11h5.5M9 5.500h4v6.500H9z", stroke: 1.5, square: true)],
        "mac": [.init("M2.300 3h9.400v6.400H2.300zM.8 11.700h12.400", stroke: 1.4, square: true)],
        "pc": [.init("M1.500 2.300h11v7.200h-11zM7 9.500v2.300M4.500 12h5", stroke: 1.4, square: true)],
        "phone": [.init("M4 1.200h6v11.600H4zM6.200 10.700h1.600", stroke: 1.4, square: true)],
        "pad": [.init("M2.500 1.500h9v11h-9zM6.200 10.500h1.600", stroke: 1.4, square: true)],
        "airplay": [.init("M4.200 10.300H1.300V2.200h11.400v8.100H9.800M7 8.600l3.100 3.700H3.900z", stroke: 1.4)],
        "box": [.init("M3.300 1.300h7.400v11.400H3.300zM5.200 8.700a1.800 1.800 0 1 0 3.600 0a1.800 1.800 0 1 0 -3.600 0zM6.700 3.900h.6", stroke: 1.4, square: true)],
        "queue": [.init("M1 2h12M1 6h12M1 10h5", stroke: 1.5, square: true), .init("M9 8v5l4-2.5z", fill: true)],
        "back": [.init("M8.5 2 3.5 7l5 5", stroke: 1.5, square: true)],
        "forth": [.init("M5.5 2l5 5-5 5", stroke: 1.5, square: true)],
        "endless": [.init("M7 7C5.7 5.1 4.7 4.2 3.5 4.2a2.8 2.8 0 0 0 0 5.6C4.7 9.8 5.7 8.9 7 7s2.3-2.8 3.5-2.8a2.8 2.8 0 0 1 0 5.6C9.3 9.8 8.3 8.9 7 7z", stroke: 1.5, square: true)],
        "mix": [.init("M1.2 2.4 9.4 7l-8.2 4.6zM12.8 2.4 4.6 7l8.2 4.6z", stroke: 1.5)],
        "fit": [.init("M1.3 7a3.7 3.7 0 1 0 7.4 0a3.7 3.7 0 1 0 -7.4 0z", stroke: 1.5, square: true), .init("M5.3 7a3.7 3.7 0 1 0 7.4 0a3.7 3.7 0 1 0 -7.4 0z", stroke: 1.5, square: true)],
        "dots": [.init("M2 6.2h1.6v1.6H2zM6.2 6.2h1.6v1.6H6.2zM10.4 6.2H12v1.6h-1.6z", fill: true)],
        "download": [.init("M7 1.5v7.2M3.8 5.6 7 8.8l3.2-3.2M1.5 12.3h11", stroke: 1.5, square: true)],
        "coming": [.init("M7 1.5v7.2M3.8 5.6 7 8.8l3.2-3.2", stroke: 1.5, square: true), .init("M1.2 11.6h1.6v1.6H1.2zM4.5 11.6h1.6v1.6H4.5zM7.9 11.6h1.6v1.6H7.9zM11.2 11.6h1.6v1.6h-1.6z", fill: true)],
        "here": [.init("M2 7.4 5.4 10.8 12 3.6", stroke: 1.8, square: true)],
        "out": [.init("M3.5 3.5l7 7M10.5 3.5l-7 7", stroke: 1.5, square: true)],
        "moon": [.init("M12 8.7A5.3 5.3 0 1 1 5.6 1.9 4.3 4.3 0 0 0 12 8.7z", stroke: 1.5, square: true)],
        "before": [.init("M2.4 4.3A5.3 5.3 0 1 1 1.7 7M2 1.5v3h3M7 4.2v3.1l2.2 1.3", stroke: 1.5, square: true)],
        "albums": [.init("M1.5 2.5h8v9h-8zM9.5 4a3.4 3.4 0 0 1 0 6", stroke: 1.5, square: true)],
        "large": [.init("M2 2h4v4H2zM8 2h4v4H8zM2 8h4v4H2zM8 8h4v4H8z", stroke: 1.5, square: true)],
        "small": [.init("M1.5 1.5h2.6v2.6H1.5zM5.7 1.5h2.6v2.6H5.7zM9.9 1.5h2.6v2.6H9.9zM1.5 5.7h2.6v2.6H1.5zM5.7 5.7h2.6v2.6H5.7zM9.9 5.7h2.6v2.6H9.9zM1.5 9.9h2.6v2.6H1.5zM5.7 9.9h2.6v2.6H5.7zM9.9 9.9h2.6v2.6H9.9z", fill: true)],
        "songs": [.init("M5 10.5V2.5h6v7M5 5h6", stroke: 1.5, square: true), .init("M2 9h3v3H2zM8 8h3v3H8z", fill: true)],
        "explore": [.init("M7 1.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z", stroke: 1.5, square: true), .init("M9.8 4.2 8 8 4.2 9.8 6 6z", fill: true)],
        "playlists": [.init("M1.5 3h8M1.5 6.5h8M1.5 10h4M8 8.5v4l3.5-2z", stroke: 1.5, square: true)],
        "artists": [.init("M7 1.8a2.4 2.4 0 1 0 0 4.8 2.4 2.4 0 0 0 0-4.8zM2 12.5V11l2-2h6l2 2v1.5", stroke: 1.5, square: true)],
        "search": [.init("M6 1.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4zM9.2 9.2 12.5 12.5", stroke: 1.5, square: true)],
        "settings": [.init("M5.6 3.2L5.7 1.0L8.3 1.0L8.4 3.2L9.6 3.8L11.5 2.9L12.8 5.1L11.0 6.3L11.0 7.7L12.8 8.9L11.5 11.1L9.6 10.2L8.4 10.8L8.3 13.0L5.7 13.0L5.6 10.8L4.4 10.2L2.5 11.1L1.2 8.9L3.0 7.7L3.0 6.3L1.2 5.1L2.5 2.9L4.4 3.8zM7 5.4a1.6 1.6 0 1 0 0 3.2 1.6 1.6 0 0 0 0-3.2z", stroke: 1.2, square: true)],
        "sliders": [.init("M1 4h5M9 4h4M1 10h2M6 10h7M6 2.5h3v3H6zM3 8.5h3v3H3z", stroke: 1.5, square: true)],
        "radio": [.init("M4.6 9.4a3.4 3.4 0 0 1 0-4.8M9.4 4.6a3.4 3.4 0 0 1 0 4.8M2.4 11.6a6.5 6.5 0 0 1 0-9.2M11.6 2.4a6.5 6.5 0 0 1 0 9.2", stroke: 1.5, square: true), .init("M6 6h2v2H6z", fill: true)],
        "previous": [.init("M3 2v10M12 2 5 7l7 5z", fill: true, stroke: 1)],
        "next": [.init("M11 2v10M2 2l7 5-7 5z", fill: true, stroke: 1)],
        "pause": [.init("M4 2h2v10H4zM8 2h2v10H8z", fill: true)],
        "play": [.init("M4 2l8 5-8 5z", fill: true)],
        "love": [.init("M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z", stroke: 1.5, square: true)],
        "loved": [.init("M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z", fill: true, stroke: 1.5)],
        "want": [.init("M3.2 1.5h7.6v11L7 9.4l-3.8 3.1z", stroke: 1.5, square: true)],
        "wanted": [.init("M3.2 1.5h7.6v11L7 9.4l-3.8 3.1z", fill: true, stroke: 1.5)],
        "tray": [.init("M1.5 8.2 3.4 2h7.2l1.9 6.2v4.3h-11zM1.5 8.2h3.3l.8 1.7h2.8l.8-1.7h3.3", stroke: 1.5, square: true)],
        "crate": [.init("M1.5 4.5h11v8h-11zM1.5 4.5l1.6-3h7.8l1.6 3M5 7.5h4", stroke: 1.5, square: true)],
        "lyrics": [.init("M1.5 2h11v7.6H7.2L4.2 12.3V9.6H1.5zM4.2 4.7h5.6M4.2 7h3.6", stroke: 1.5, square: true)],
        "vibe": [.init("M1.5 2h11v7.6H7.2L4.2 12.3V9.6H1.5zM4 6.6V5M6 7.6V4M8 6.9V4.7M10 6.3V5.3", stroke: 1.5, square: true)],
        "sift": [.init("M1.5 2h11L8.6 7.2v4L5.4 12.6V7.2z", stroke: 1.5, square: true)],
        "credits": [.init("M4.5 2a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM1 12v-1.6L2.6 8.8h3.8L8 10.4V12M9 3h4M9 6h4M10.5 9H13", stroke: 1.5, square: true)],
        "yours": [.init("M1.5 12.5h11M3 9.4V7.6M7 9.4V2M11 9.4V5", stroke: 1.5, square: true)],
        "english": [.init("M6 3.5H2v7h4M2 7h3.4M8.2 10.5v-7l4 7v-7", stroke: 1.5, square: true)],
        "sound": [.init("M7 1v1.7M2 3h10M4.2 3.2C5 6 7.4 7.7 11 8.6M9.8 3.2C9 6 6.6 7.7 3 8.6M3.5 12.2h7", stroke: 1.5, square: true)],
        "look": [.init("M12.5 1.5 6.5 8M8 9.5 6 7.5C4 7.5 3 8.5 3 10c0 1-.7 1.8-1.7 2.2C4 13 8 12.4 8 9.5z", stroke: 1.5, square: true)],
        "edit": [.init("M1.8 12.2l.7-3.1L9.6 2 12 4.4l-7.1 7.1zM8 3.6 10.4 6", stroke: 1.5, square: true)],
        "rename": [.init("M1.5 3h6M4.5 3v8M10.5 2v10M9 1.5h3M9 12.5h3", stroke: 1.5, square: true)],
        "picture": [.init("M1.5 2.5h11v9h-11zM1.5 9.5l3-3 3 3 2-2 3 3", stroke: 1.5, square: true), .init("M8.8 4.2h1.6v1.6H8.8z", fill: true)],
        "noPicture": [.init("M4.5 2.5h8v7M1.5 4.5v7h8M1.5 1.5l11 11", stroke: 1.5, square: true)],
        "folder": [.init("M1.5 11.5v-9h4l1.5 2h5.5v7z", stroke: 1.5, square: true)],
        "folderAdd": [.init("M1.5 11.5v-9h4l1.5 2h5.5v7zM7 6.2v3.6M5.2 8h3.6", stroke: 1.5, square: true)],
        "bin": [.init("M1.5 3.5h11M5 3.5v-2h4v2M3 3.5l.6 9h6.8l.6-9M5.8 6.2v3.6M8.2 6.2v3.6", stroke: 1.5, square: true)],
        "warning": [.init("M7 1.8 13 12.2H1zM7 5.6v3.2", stroke: 1.5, square: true), .init("M6.2 9.9h1.6v1.4H6.2z", fill: true)],
        "again": [.init("M11.7 8.2A5 5 0 1 1 10.6 3.5L12 5M12 1.8V5H8.8", stroke: 1.5, square: true)],
        "flag": [.init("M3 12.5v-11h8.5L9 4.5l2.5 3H3", stroke: 1.5, square: true)],
        "popBack": [.init("M6 2.5H1.5v10h10V8M8.5 1.5h4v4M12.2 1.8 6.5 7.5", stroke: 1.5, square: true)],
        "pin": [.init("M4 1.5h6M5 1.5v4L3 8.5h8l-2-3v-4M7 8.5v4", stroke: 1.5, square: true)],
        "pinned": [.init("M5 1.5v4L3 8.5h8l-2-3v-4z", fill: true), .init("M4 1.5h6M5 1.5v4L3 8.5h8l-2-3v-4M7 8.5v4", stroke: 1.5, square: true)],
        "shuffle": [.init("M1 4h2.5l5 6H12M1 10h2.5l1.6-1.9M7.4 5.9 8.5 4H12M10.5 2.5 12 4l-1.5 1.5M10.5 8.5 12 10l-1.5 1.5", stroke: 1.5, square: true)],
        "repeat": [.init("M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5", stroke: 1.5, square: true)],
        "repeatOne": [.init("M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5M6.4 6.3 7.2 5.8v2.6", stroke: 1.5, square: true)],
        "pop": [.init("M1 2h12v10H1z", stroke: 1.5, square: true), .init("M7 6.8h4.2v3.4H7z", fill: true)],
    ]
}

struct SignView: View {
    let name: String
    var size: Double = 16

    var body: some View {
        Canvas { pen, room in
            pen.scaleBy(x: room.width / 14, y: room.height / 14)
            for part in Sign.all[name] ?? [] {
                if part.fill { pen.fill(part.path, with: .foreground) }
                if part.stroke > 0 { pen.stroke(part.path, with: .foreground, style: .init(lineWidth: part.stroke, lineCap: part.square ? .square : .butt, lineJoin: .miter, miterLimit: 4)) }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

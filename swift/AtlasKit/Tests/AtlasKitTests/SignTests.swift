import SwiftUI
import Testing
@testable import AtlasKit

struct SignTests {
    /// Every sign can be read to its end and stays in its square of 14, give or take the width of its line.
    @Test func everySignIsDrawnWithinItsSquare() {
        #expect(Sign.all.count == 74)
        for (name, parts) in Sign.all {
            for part in parts {
                let box = part.path.boundingRect
                #expect(!part.path.isEmpty && box.minX >= -0.2 && box.minY >= -0.2 && box.maxX <= 14.2 && box.maxY <= 14.2, "\(name): \(box)")
            }
        }
    }

    @Test func arcsAreRound() {
        let circle = Path(svg: "M1 7a6 6 0 1 0 12 0a6 6 0 1 0 -12 0z")
        #expect(abs(circle.boundingRect.width - 12) < 0.01 && abs(circle.boundingRect.height - 12) < 0.01)
        let half = Path(svg: "M2 2a3 3 0 0 1 6 0")
        #expect(abs(half.boundingRect.minY + 1) < 0.01 && half.boundingRect.maxY < 2.01)
    }
}

import AppKit

/// Finds the long, near-horizontal or near-vertical direction the photograph
/// is turned from, and returns the clockwise correction in degrees.
/// Images are expected to be reduced first.
///
/// Each candidate angle projects the near-axis edge energy onto the axis
/// across lines at that angle. The edges of one line stack into one bin, so a
/// photograph with straight structure shows a sharp spike there and its angle
/// is the sharpest one. Counting accumulated edge energy, rather than one vote
/// per edge direction, keeps stair-stepped and anti-aliased edges voting for
/// the whole line instead of splitting the vote between their steps.
enum AutoStraighten {
    /// The correction is offered within this many degrees of level.
    private static let limit = 15.0
    private static let step = 0.25
    /// How much sharper than the middle angle the best one must be, and how
    /// many near-axis edges there must be, to believe in a proposal.
    private static let confidence = 1.8
    private static let leastEdges = 200

    static func angle(in image: CGImage) -> Double? {
        let width = image.width, height = image.height
        guard width >= 64, height >= 64 else { return nil }
        let rowBytes = width * 4
        var pixels = [UInt8](repeating: 0, count: rowBytes * height)
        let drawn = pixels.withUnsafeMutableBytes { bytes -> Bool in
            guard let context = CGContext(data: bytes.baseAddress, width: width, height: height,
                                          bitsPerComponent: 8, bytesPerRow: rowBytes,
                                          space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }

        func gray(_ x: Int, _ y: Int) -> Int {
            Int(pixels[y * rowBytes + x * 4])
        }
        // The near-axis edges, once: where each is, and how strongly its
        // brightness changes across it.
        var edges: [(x: Double, y: Double, weight: Double)] = []
        for y in 2 ..< height - 2 {
            for x in 2 ..< width - 2 {
                let gx = gray(x + 2, y) - gray(x - 2, y)
                let gy = gray(x, y + 2) - gray(x, y - 2)
                let weight = Double(abs(gx) + abs(gy))
                guard weight >= 40 else { continue }
                // A line's direction, with its 90° complement folded onto it:
                // a vertical and a horizontal edge both say how far from an
                // axis the photograph is turned. Only near-axis edges can.
                var direction = atan2(Double(gy), Double(gx)) + .pi / 2
                while direction > .pi / 2 { direction -= .pi }
                while direction < -.pi / 2 { direction += .pi }
                if direction > .pi / 4 { direction -= .pi / 2 }
                if direction < -.pi / 4 { direction += .pi / 2 }
                guard abs(direction) <= 20 * .pi / 180 else { continue }
                edges.append((Double(x), Double(y), weight))
            }
        }
        guard edges.count >= leastEdges else { return nil }

        let diagonal = Int(hypot(Double(width), Double(height)).rounded()) + 2
        var bins = [Double](repeating: 0, count: diagonal)
        var scores: [Double] = []
        var bestScore = -Double.infinity, best = 0
        var angle = -limit
        while angle <= limit + 1e-9 {
            for i in 0 ..< bins.count { bins[i] = 0 }
            let s = sin(angle * .pi / 180), c = cos(angle * .pi / 180)
            for edge in edges {
                let bin = Int((edge.x * s + edge.y * c).rounded())
                if bin >= 0, bin < bins.count { bins[bin] += edge.weight }
            }
            // The spike over the average bin: lines aligned with the axis make
            // one bin far brighter, where misaligned ones smear across many.
            let mean = bins.reduce(0, +) / Double(bins.count)
            let score = mean > 0 ? (bins.max() ?? 0) / mean : 0
            scores.append(score)
            if score > bestScore { bestScore = score; best = scores.count - 1 }
            angle += step
        }
        let sorted = scores.sorted()
        let median = sorted[sorted.count / 2]
        guard median > 0, bestScore >= median * confidence else { return nil }
        // Between samples: a parabola through the peak and its neighbours.
        var refined = -limit + Double(best) * step
        if best > 0, best < scores.count - 1 {
            let (before, peak, after) = (scores[best - 1], scores[best], scores[best + 1])
            let curvature = before - 2 * peak + after
            if curvature < 0 {
                let offset = 0.5 * (before - after) / curvature
                refined += max(-1, min(1, offset)) * step
            }
        }
        return (refined * 10).rounded() / 10
    }
}

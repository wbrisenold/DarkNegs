import AppKit

/// Finds a long, near-horizontal or near-vertical edge and returns the
/// clockwise correction in degrees. Images are expected to be reduced first.
enum AutoStraighten {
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

        let thetaCount = 61
        let thetaStep = Double.pi / 180
        let thetaLimit = 15 * thetaStep
        let diagonal = Int(hypot(Double(width), Double(height)))
        let rhoCount = diagonal * 2 + 1
        var votes = [Int](repeating: 0, count: thetaCount * rhoCount)
        var edgeCount = 0
        func gray(_ x: Int, _ y: Int) -> Int {
            let i = y * rowBytes + x * 4
            return (Int(pixels[i]) * 77 + Int(pixels[i + 1]) * 150 + Int(pixels[i + 2]) * 29) >> 8
        }
        for y in 2 ..< height - 2 where y % 2 == 0 {
            for x in 2 ..< width - 2 where x % 2 == 0 {
                let gx = gray(x + 1, y) - gray(x - 1, y)
                let gy = gray(x, y + 1) - gray(x, y - 1)
                guard abs(gx) + abs(gy) >= 48 else { continue }
                edgeCount += 1
                var lineAngle = atan2(Double(gy), Double(gx)) + .pi / 2
                while lineAngle > .pi / 2 {
                    lineAngle -= .pi
                }
                while lineAngle < -.pi / 2 {
                    lineAngle += .pi
                }
                // Treat vertical and horizontal edges as the same orientation.
                if lineAngle > .pi / 4 {
                    lineAngle -= .pi / 2
                }
                if lineAngle < -.pi / 4 {
                    lineAngle += .pi / 2
                }
                guard abs(lineAngle) <= thetaLimit else { continue }
                let center = Int(((lineAngle + thetaLimit) / thetaStep).rounded())
                for bin in max(0, center - 2) ... min(thetaCount - 1, center + 2) {
                    let theta = -thetaLimit + Double(bin) * thetaStep
                    let rho = Int((Double(x) * -sin(theta) + Double(y) * cos(theta)).rounded()) + diagonal
                    votes[bin * rhoCount + rho] += 1
                }
            }
        }
        guard edgeCount > 0 else { return nil }
        var best = 0, bestTheta = 0
        for theta in 0 ..< thetaCount {
            let base = theta * rhoCount
            for rho in 0 ..< rhoCount where votes[base + rho] > best {
                best = votes[base + rho]
                bestTheta = theta
            }
        }
        guard best >= max(32, edgeCount / 30) else { return nil }
        let selectedAngle = -15 + Double(bestTheta)
        return -selectedAngle
    }
}

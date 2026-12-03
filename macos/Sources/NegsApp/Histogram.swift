import Foundation
import IOSurface
import SwiftUI

/// The developed photograph's tones: 256 bins per channel of the cropped
/// photograph. The border is drawn on the canvas, never in the preview, so
/// it never counts.
struct ColorSample: Equatable, Sendable {
    let red: UInt8, green: UInt8, blue: UInt8
    var hueDegrees: Double? {
        let (r, g, b) = (Double(red) / 255, Double(green) / 255, Double(blue) / 255)
        let high = max(r, g, b), low = min(r, g, b), delta = high - low
        guard delta > 0 else { return nil }
        let hue: Double = if high == r {
            60 * ((g - b) / delta).truncatingRemainder(dividingBy: 6)
        } else if high == g {
            60 * ((b - r) / delta + 2)
        } else {
            60 * ((r - g) / delta + 4)
        }
        return hue < 0 ? hue + 360 : hue
    }

    var xy: (Double, Double) {
        let r = Self.linear(Double(red) / 255), g = Self.linear(Double(green) / 255), b = Self.linear(Double(blue) / 255)
        let x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
        let z = 0.0193339 * r + 0.1191920 * g + 0.9503041 * b
        let sum = x + y + z
        return sum > 0 ? (x / sum, y / sum) : (0, 0)
    }

    static func linear(_ value: Double) -> Double {
        value <= 0.04045 ? value / 12.92 : pow((value + 0.055) / 1.055, 2.4)
    }

    var hex: String {
        String(format: "#%02X%02X%02X", red, green, blue)
    }
}

private func wrappedDegrees(_ angle: Double) -> Double {
    var value = angle
    while value > 180 {
        value -= 360
    }
    while value < -180 {
        value += 360
    }
    return value
}

/// The fork's diagnostics, painted over the photograph. The scopes
/// themselves are counted by the Rust engine, so this type only draws.
enum ImageScopes {

    /// BT.709 luma from the developed display-referred 8-bit RGB values.
    /// Keep the viewer diagnostics on the same signal and rounding rule.
    private static func displayLuma(red: UInt8, green: UInt8, blue: UInt8) -> UInt8 {
        UInt8((54 * Int(red) + 183 * Int(green) + 19 * Int(blue)) >> 8)
    }

    private static func encodeSRGB(_ value: Double) -> Double {
        let index = Int((max(0, min(1, value)) * 4096).rounded())
        return linearSRGBTable[index]
    }

    private static let srgbLinearByteTable = (0 ... 255).map { ColorSample.linear(Double($0) / 255) }
    private static let linearSRGBTable = (0 ... 4096).map { index -> Double in
        let value = Double(index) / 4096
        return value <= 0.0031308 ? 12.92 * value : 1.055 * pow(value, 1 / 2.4) - 0.055
    }

    private static func saturationFalseColor(_ s: Double) -> (Double, Double, Double) {
        switch s {
        case ..<0.01: (0.00, 0.04, 0.04)
        case ..<0.03: (0.03, 0.06, 0.12)
        case ..<0.05: (0.05, 0.09, 0.19)
        case ..<0.08: (0.05, 0.17, 0.28)
        case ..<0.12: (0.13, 0.29, 0.21)
        case ..<0.16: (0.18, 0.40, 0.27)
        case ..<0.22: (0.46, 0.46, 0.46)
        case ..<0.30: (0.67, 0.65, 0.22)
        case ..<0.39: (0.62, 0.39, 0.18)
        case ..<0.50: (0.52, 0.25, 0.22)
        case ..<0.62: (0.41, 0.19, 0.16)
        case ..<0.74: (0.37, 0.07, 0.07)
        default: (0.30, 0.01, 0.01)
        }
    }

    private static func exposureFalseColor(_ luma: Double) -> (Double, Double, Double) {
        switch luma {
        case 0.956...: (0.19, 0.01, 0.01)
        case 0.911...: (0.26, 0.05, 0.05)
        case 0.836...: (0.33, 0.15, 0.07)
        case 0.728...: (0.44, 0.25, 0.13)
        case 0.596...: (0.62, 0.39, 0.18)
        case 0.457...: (0.67, 0.65, 0.22)
        case 0.328...: (0.46, 0.46, 0.46)
        case 0.222...: (0.18, 0.40, 0.27)
        case 0.140...: (0.13, 0.29, 0.21)
        case 0.077...: (0.05, 0.17, 0.28)
        case 0.038...: (0.05, 0.09, 0.19)
        case 0.019...: (0.04, 0.05, 0.10)
        default: (0.00, 0.04, 0.04)
        }
    }

    /// Transparent false-colour mask for clipped highlights (red) and
    /// crushed shadows (blue). Highlights include either clipped luma or an
    /// individually clipped RGB channel, so saturated colour clipping is
    /// visible even when the weighted luma remains below white. Generated
    /// only when the viewer overlay is on.
    static func clippingOverlay(_ surface: IOSurface, low: Double, high: Double,
                                clippedHighlights: Data? = nil) -> CGImage?
    {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              surface.planeCount <= 1, !Task.isCancelled else { return nil }
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let sourceWidth = surface.width, sourceHeight = surface.height
        // Two megapixels retains screen-scale clipping detail while keeping
        // slider-driven refreshes cheap enough to finish before the next frame.
        let scale = min(1.0, sqrt(Double(1 << 21) / Double(sourceWidth * sourceHeight)))
        let width = max(1, Int((Double(sourceWidth) * scale).rounded()))
        let height = max(1, Int((Double(sourceHeight) * scale).rounded()))
        let source = surface.baseAddress.assumingMemoryBound(to: UInt8.self)
        let rowBytes = surface.bytesPerRow
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0 ..< height {
            if Task.isCancelled {
                return nil
            }
            let sy = min(sourceHeight - 1, Int((Double(y) + 0.5) * Double(sourceHeight) / Double(height)))
            for x in 0 ..< width {
                let sx = min(sourceWidth - 1, Int((Double(x) + 0.5) * Double(sourceWidth) / Double(width)))
                let src = sy * rowBytes + sx * surface.bytesPerElement
                let r = source[src + 2], g = source[src + 1], b = source[src]
                let offset = (y * width + x) * 4
                // Match false colour's luma exactly. The red indicator still
                // means actual output clipping; false colour starts its top
                // highlight band earlier, at 96 IRE.
                let y = Double(displayLuma(red: r, green: g, blue: b)) / 255
                let channelClipped = Double(max(r, max(g, b))) / 255 >= high
                let scanClipped = clippedHighlights.flatMap { mask in
                    mask.count == sourceWidth * sourceHeight ? mask[sy * sourceWidth + sx] > 0 : nil
                } ?? false
                if y <= low {
                    rgba[offset] = 12; rgba[offset + 1] = 34; rgba[offset + 2] = 230; rgba[offset + 3] = 230
                } else if y >= high || channelClipped || scanClipped {
                    rgba[offset] = 230; rgba[offset + 1] = 18; rgba[offset + 2] = 12; rgba[offset + 3] = 230
                }
            }
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    /// False-colour exposure map for the developed display-referred frame.
    /// It is generated only while enabled and capped at one megapixel so it
    /// remains a lightweight diagnostic overlay rather than a develop stage.
    static func falseColorOverlay(_ surface: IOSurface) -> CGImage? {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              surface.planeCount <= 1, !Task.isCancelled else { return nil }
        let isRec2020 = EditorModel.displaySpace(of: surface) == "Rec. 2020 (sRGB transfer)"
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let sourceWidth = surface.width, sourceHeight = surface.height
        let scale = min(1.0, sqrt(Double(1 << 20) / Double(sourceWidth * sourceHeight)))
        let width = max(1, Int((Double(sourceWidth) * scale).rounded()))
        let height = max(1, Int((Double(sourceHeight) * scale).rounded()))
        let source = surface.baseAddress.assumingMemoryBound(to: UInt8.self)
        let rowBytes = surface.bytesPerRow
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0 ..< height {
            if Task.isCancelled {
                return nil
            }
            let sy = min(sourceHeight - 1, Int((Double(y) + 0.5) * Double(sourceHeight) / Double(height)))
            for x in 0 ..< width {
                let sx = min(sourceWidth - 1, Int((Double(x) + 0.5) * Double(sourceWidth) / Double(width)))
                let src = sy * rowBytes + sx * surface.bytesPerElement
                var r = Double(source[src + 2]) / 255
                var g = Double(source[src + 1]) / 255
                var b = Double(source[src]) / 255
                if isRec2020 {
                    r = Self.srgbLinearByteTable[Int(source[src + 2])]
                    g = Self.srgbLinearByteTable[Int(source[src + 1])]
                    b = Self.srgbLinearByteTable[Int(source[src])]
                    let xx = 0.636958 * r + 0.144617 * g + 0.168881 * b
                    let yy = 0.262700 * r + 0.677998 * g + 0.059302 * b
                    let zz = 0.028073 * r + 0.163020 * g + 0.808907 * b
                    r = Self.encodeSRGB(max(0, min(1, 3.240454 * xx - 1.537139 * yy - 0.498531 * zz)))
                    g = Self.encodeSRGB(max(0, min(1, -0.969266 * xx + 1.876011 * yy + 0.041556 * zz)))
                    b = Self.encodeSRGB(max(0, min(1, 0.055643 * xx - 0.204026 * yy + 1.057225 * zz)))
                }
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b
                let color = Self.exposureFalseColor(luma)
                let offset = (y * width + x) * 4
                rgba[offset] = UInt8((color.0 * 255).rounded())
                rgba[offset + 1] = UInt8((color.1 * 255).rounded())
                rgba[offset + 2] = UInt8((color.2 * 255).rounded())
                rgba[offset + 3] = 255
            }
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    /// Display-referred saturation heatmap. Convert tagged Rec.2020 previews
    /// to Rec.709, then apply the Neutral/DCTL saturation bands.
    static func saturationFalseColorOverlay(_ surface: IOSurface) -> CGImage? {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              surface.planeCount <= 1, !Task.isCancelled else { return nil }
        let isRec2020 = EditorModel.displaySpace(of: surface) == "Rec. 2020 (sRGB transfer)"
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let sourceWidth = surface.width, sourceHeight = surface.height
        // Half a megapixel is enough to diagnose a full-window preview. Keep
        // this pass light enough to regenerate during slider interaction.
        let scale = min(1.0, sqrt(Double(1 << 19) / Double(sourceWidth * sourceHeight)))
        let width = max(1, Int((Double(sourceWidth) * scale).rounded()))
        let height = max(1, Int((Double(sourceHeight) * scale).rounded()))
        let source = surface.baseAddress.assumingMemoryBound(to: UInt8.self)
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0 ..< height {
            if Task.isCancelled {
                return nil
            }
            let sy = min(sourceHeight - 1, Int((Double(y) + 0.5) * Double(sourceHeight) / Double(height)))
            for x in 0 ..< width {
                let sx = min(sourceWidth - 1, Int((Double(x) + 0.5) * Double(sourceWidth) / Double(width)))
                let src = sy * surface.bytesPerRow + sx * surface.bytesPerElement
                let encodedR = Double(source[src + 2]) / 255
                let encodedG = Double(source[src + 1]) / 255
                let encodedB = Double(source[src]) / 255
                var red = encodedR
                var green = encodedG
                var blue = encodedB
                if isRec2020 {
                    red = Self.srgbLinearByteTable[Int(source[src + 2])]
                    green = Self.srgbLinearByteTable[Int(source[src + 1])]
                    blue = Self.srgbLinearByteTable[Int(source[src])]
                    let x = 0.636958 * red + 0.144617 * green + 0.168881 * blue
                    let y = 0.262700 * red + 0.677998 * green + 0.059302 * blue
                    let z = 0.028073 * red + 0.163020 * green + 0.808907 * blue
                    red = max(0, min(1, 3.240454 * x - 1.537139 * y - 0.498531 * z))
                    green = max(0, min(1, -0.969266 * x + 1.876011 * y + 0.041556 * z))
                    blue = max(0, min(1, 0.055643 * x - 0.204026 * y + 1.057225 * z))
                    red = Self.encodeSRGB(red)
                    green = Self.encodeSRGB(green)
                    blue = Self.encodeSRGB(blue)
                }
                // sRGB preview channels already are Rec.709 display values;
                // avoid a decode/encode round trip for every pixel.
                let rec709R = red, rec709G = green, rec709B = blue
                let maximum = max(rec709R, max(rec709G, rec709B))
                let minimum = min(rec709R, min(rec709G, rec709B))
                // Use HSV saturation (chroma divided by value), not chroma
                // alone. Chroma falls as a pixel gets darker, which made the
                // overlay confuse exposure with saturation.
                let saturation = maximum > 0 ? (maximum - minimum) / maximum : 0
                let color = Self.saturationFalseColor(saturation)
                let offset = (y * width + x) * 4
                rgba[offset] = UInt8((color.0 * 255).rounded())
                rgba[offset + 1] = UInt8((color.1 * 255).rounded())
                rgba[offset + 2] = UInt8((color.2 * 255).rounded())
                rgba[offset + 3] = 255
            }
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    /// Skin-hue guide inspired by the Mononodes balance DCTL: hue close to
    /// the traditional line is yellow, moving magenta is magenta, and moving
    /// green is green. This is a chroma guide, not semantic skin detection.
    static func skinToneFalseColorOverlay(_ surface: IOSurface) -> CGImage? {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              surface.planeCount <= 1, !Task.isCancelled else { return nil }
        let isRec2020 = EditorModel.displaySpace(of: surface) == "Rec. 2020 (sRGB transfer)"
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let sourceWidth = surface.width, sourceHeight = surface.height
        let scale = min(1.0, sqrt(Double(1 << 19) / Double(sourceWidth * sourceHeight)))
        let width = max(1, Int((Double(sourceWidth) * scale).rounded()))
        let height = max(1, Int((Double(sourceHeight) * scale).rounded()))
        let source = surface.baseAddress.assumingMemoryBound(to: UInt8.self)
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0 ..< height {
            if Task.isCancelled {
                return nil
            }
            let sy = min(sourceHeight - 1, Int((Double(y) + 0.5) * Double(sourceHeight) / Double(height)))
            for x in 0 ..< width {
                let sx = min(sourceWidth - 1, Int((Double(x) + 0.5) * Double(sourceWidth) / Double(width)))
                let src = sy * surface.bytesPerRow + sx * surface.bytesPerElement
                var r = Double(source[src + 2]) / 255
                var g = Double(source[src + 1]) / 255
                var b = Double(source[src]) / 255
                if isRec2020 {
                    r = Self.srgbLinearByteTable[Int(source[src + 2])]
                    g = Self.srgbLinearByteTable[Int(source[src + 1])]
                    b = Self.srgbLinearByteTable[Int(source[src])]
                    let xx = 0.636958 * r + 0.144617 * g + 0.168881 * b
                    let yy = 0.262700 * r + 0.677998 * g + 0.059302 * b
                    let zz = 0.028073 * r + 0.163020 * g + 0.808907 * b
                    r = Self.encodeSRGB(max(0, min(1, 3.240454 * xx - 1.537139 * yy - 0.498531 * zz)))
                    g = Self.encodeSRGB(max(0, min(1, -0.969266 * xx + 1.876011 * yy + 0.041556 * zz)))
                    b = Self.encodeSRGB(max(0, min(1, 0.055643 * xx - 0.204026 * yy + 1.057225 * zz)))
                }
                let maximum = max(r, max(g, b)), minimum = min(r, min(g, b))
                let deltaRGB = maximum - minimum
                guard deltaRGB > 0.0001 else { continue }
                let lightness = (maximum + minimum) / 2
                var hue: Double = if maximum == r {
                    ((g - b) / deltaRGB).truncatingRemainder(dividingBy: 6)
                } else if maximum == g {
                    (b - r) / deltaRGB + 2
                } else {
                    (r - g) / deltaRGB + 4
                }
                hue *= 60
                if hue < 0 {
                    hue += 360
                }

                // MONO-Balance defaults: target hue 18.7°, skin range 5.74°,
                // and magenta/green deviation range 18.53°. Outside that
                // neighborhood the image remains unchanged.
                let skinRange = 2 + (0.5 * 0.4) * 18.7
                let deviationRange = 1.7 + (1.0 * 0.9) * 18.7
                let hueDelta = wrappedDegrees(hue - 18.7)
                let mappedHue: Double, mappedSaturation: Double
                if abs(hueDelta) < skinRange {
                    (mappedHue, mappedSaturation) = (60, 0.9)
                } else if hueDelta > 0, abs(hueDelta) < deviationRange {
                    (mappedHue, mappedSaturation) = (140, 0.6)
                } else if hueDelta < 0, abs(hueDelta) < deviationRange {
                    (mappedHue, mappedSaturation) = (300, 0.7)
                } else {
                    continue
                }

                let chroma = (1 - abs(2 * lightness - 1)) * mappedSaturation
                let sector = mappedHue / 60
                let xComponent = chroma * (1 - abs(sector.truncatingRemainder(dividingBy: 2) - 1))
                let match = lightness - chroma / 2
                let vivid: (Double, Double, Double) = switch sector {
                case ..<1: (chroma, xComponent, 0)
                case ..<2: (xComponent, chroma, 0)
                case ..<3: (0, chroma, xComponent)
                case ..<4: (0, xComponent, chroma)
                case ..<5: (xComponent, 0, chroma)
                default: (chroma, 0, xComponent)
                }
                let color = (vivid.0 + match, vivid.1 + match, vivid.2 + match)
                let offset = (y * width + x) * 4
                rgba[offset] = UInt8((color.0 * 255).rounded())
                rgba[offset + 1] = UInt8((color.1 * 255).rounded())
                rgba[offset + 2] = UInt8((color.2 * 255).rounded())
                rgba[offset + 3] = 255
            }
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    /// Highlights low-chroma pixels as neutral candidates on the finished
    /// preview. This viewing aid leaves image brightness visible for judging.
    static func neutralCandidateOverlay(_ surface: IOSurface) -> CGImage? {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              surface.planeCount <= 1, !Task.isCancelled else { return nil }
        let isRec2020 = EditorModel.displaySpace(of: surface) == "Rec. 2020 (sRGB transfer)"
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let sourceWidth = surface.width, sourceHeight = surface.height
        let scale = min(1.0, sqrt(Double(1 << 20) / Double(sourceWidth * sourceHeight)))
        let width = max(1, Int((Double(sourceWidth) * scale).rounded()))
        let height = max(1, Int((Double(sourceHeight) * scale).rounded()))
        let source = surface.baseAddress.assumingMemoryBound(to: UInt8.self)
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0 ..< height {
            if Task.isCancelled {
                return nil
            }
            let sy = min(sourceHeight - 1, Int((Double(y) + 0.5) * Double(sourceHeight) / Double(height)))
            for x in 0 ..< width {
                let sx = min(sourceWidth - 1, Int((Double(x) + 0.5) * Double(sourceWidth) / Double(width)))
                let src = sy * surface.bytesPerRow + sx * surface.bytesPerElement
                var red = Double(source[src + 2]) / 255
                var green = Double(source[src + 1]) / 255
                var blue = Double(source[src]) / 255
                if isRec2020 {
                    red = Self.srgbLinearByteTable[Int(source[src + 2])]
                    green = Self.srgbLinearByteTable[Int(source[src + 1])]
                    blue = Self.srgbLinearByteTable[Int(source[src])]
                    let xx = 0.636958 * red + 0.144617 * green + 0.168881 * blue
                    let yy = 0.262700 * red + 0.677998 * green + 0.059302 * blue
                    let zz = 0.028073 * red + 0.163020 * green + 0.808907 * blue
                    red = Self.encodeSRGB(max(0, min(1, 3.240454 * xx - 1.537139 * yy - 0.498531 * zz)))
                    green = Self.encodeSRGB(max(0, min(1, -0.969266 * xx + 1.876011 * yy + 0.041556 * zz)))
                    blue = Self.encodeSRGB(max(0, min(1, 0.055643 * xx - 0.204026 * yy + 1.057225 * zz)))
                }
                let brightness = (red + green + blue) / 3
                guard abs(red - green) < 0.02, abs(green - blue) < 0.02,
                      brightness > 0.1 else { continue }
                let index = (y * width + x) * 4
                rgba[index] = 0
                rgba[index + 1] = 230
                rgba[index + 2] = 0
                rgba[index + 3] = 255
            }
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }

    static func sample(_ surface: IOSurface, sourcePoint: CGPoint) -> ColorSample? {
        guard surface.width > 0, surface.height > 0, surface.bytesPerElement == 4,
              (0 ... 1).contains(sourcePoint.x), (0 ... 1).contains(sourcePoint.y) else { return nil }
        let x = min(Int(sourcePoint.x * CGFloat(surface.width)), surface.width - 1)
        let y = min(Int(sourcePoint.y * CGFloat(surface.height)), surface.height - 1)
        surface.lock(options: .readOnly, seed: nil)
        defer { surface.unlock(options: .readOnly, seed: nil) }
        let pixel = surface.baseAddress.assumingMemoryBound(to: UInt8.self) + y * surface.bytesPerRow + x * 4
        return ColorSample(red: pixel[2], green: pixel[1], blue: pixel[0])
    }
}

/// Filled channels and fine outlines echo Sawmill's histogram.
struct ColorPickerScopeView: View {
    let sample: ColorSample?
    private var swatchColor: Color {
        guard let sample else { return StudioStyle.plot }
        return Color(.sRGB, red: Double(sample.red) / 255, green: Double(sample.green) / 255,
                     blue: Double(sample.blue) / 255, opacity: 1)
    }

    var body: some View {
        HStack(spacing: 10) {
            RoundedRectangle(cornerRadius: 6).fill(swatchColor)
                .frame(width: 54, height: 54).overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 1))
            sampleDetails
            Spacer(minLength: 0)
        }
        .padding(10).frame(maxWidth: .infinity, alignment: .leading)
        .background(StudioStyle.panel, in: RoundedRectangle(cornerRadius: StudioStyle.Radius.panel))
        .overlay(RoundedRectangle(cornerRadius: StudioStyle.Radius.panel).strokeBorder(StudioStyle.outline, lineWidth: 0.8))
        .accessibilityElement(children: .combine)
        .accessibilityLabel(sample
            .map { "Color sample \($0.hex), red \($0.red), green \($0.green), blue \($0.blue)" } ??
            "Color picker. Click the photo to sample a color")
    }

    @ViewBuilder private var sampleDetails: some View {
        if let sample {
            VStack(alignment: .leading, spacing: 5) {
                Text(sample.hex).font(Theme.text(12, weight: 700)).foregroundStyle(Theme.label)
                Text(String(format: "R %3d   G %3d   B %3d", sample.red, sample.green, sample.blue))
                Text(String(format: "CIE xy   %.4f   %.4f", sample.xy.0, sample.xy.1))
            }.font(Theme.text(10, weight: 500)).monospacedDigit()
        } else {
            VStack(alignment: .leading, spacing: 5) {
                Text("Click the photo to sample a color").font(Theme.text(11, weight: 600)).foregroundStyle(Theme.label)
                Text("Samples the developed image").font(Theme.text(10)).foregroundStyle(Theme.dim)
            }
        }
    }
}


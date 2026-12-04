import CoreGraphics
import Foundation
import ImageIO
import SwiftUI

/// Relight's surface map and the light defaults the helper shares, so a light
/// added here starts at the same values the `negs-relight` crate documents.
enum Relight {
    enum MapError: LocalizedError {
        case depthUnreadable

        var errorDescription: String? {
            "the depth estimate could not be read"
        }
    }

    /// The helper's default light, as the dotted-path store holds it.
    static let defaultLight: JSONValue = .object([
        "kind": .string("point"),
        "color": .array([.number(1), .number(1), .number(1)]),
        "intensity": .number(40),
        "position": .array([.number(0.5), .number(0.5)]),
        "aim": .array([.number(0.5), .number(0.5)]),
        "depth": .number(0),
        "falloff": .number(30),
        "angle": .number(135),
        "elevation": .number(60),
        "cone": .number(40),
        "feather": .number(50),
        "temperature": .number(0),
        "tint": .number(0),
    ])

    /// Where a light's handle sits on the photograph: a point or spot's stored
    /// place, or, for the sun, the bearing it shines from, nearer the middle the
    /// higher it stands.
    static func handle(kind: String, angle: Double, elevation: Double, stored: CGPoint) -> CGPoint {
        guard kind == "directional" else { return stored }
        let bearing = angle * .pi / 180
        let reach = (90 - min(max(elevation, 0), 90)) / 180
        return CGPoint(x: 0.5 + cos(bearing) * reach, y: 0.5 - sin(bearing) * reach)
    }

    /// The sun's bearing and height for its handle dragged to `point`, the
    /// inverse of `handle(kind:angle:elevation:stored:)`.
    static func sunDirection(at point: CGPoint) -> (angle: Double, elevation: Double) {
        let dx = Double(point.x - 0.5), dy = Double(point.y - 0.5)
        let bearing = atan2(-dy, dx) * 180 / .pi
        return (bearing < 0 ? bearing + 360 : bearing,
                min(90, max(0, 90 - 180 * (dx * dx + dy * dy).squareRoot())))
    }

    /// The engine's surface map from a depth estimate: an 8-byte little-endian
    /// width and height header, then RGBA8 with the unit surface normal in RGB
    /// (0…255 mapping −1…1) and the relative depth in alpha.
    ///
    /// The normal comes from the depth field's own gradient, so shading follows
    /// the estimated shape of the scene. Depth 1 is nearest the camera.
    ///
    /// A depth estimate is smooth: it slopes across hundreds of pixels, so a
    /// fixed per-level slope leaves almost every normal facing the camera, and
    /// a light then only shifts the frame's overall brightness instead of
    /// landing on the surfaces that face it. The field is blurred to drop the
    /// 8-bit steps, and its gradient is scaled so the steepest tenth of it
    /// reads as a real 55° slope.
    static func surfaceMap(depthPNGBase64: String) -> Data? {
        guard let png = Data(base64Encoded: depthPNGBase64),
              let source = CGImageSourceCreateWithData(png as CFData, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { return nil }
        let longSide = max(image.width, image.height)
        let scale = min(1, Double(maxMapSide) / Double(max(longSide, 1)))
        let width = max(3, Int((Double(image.width) * scale).rounded()))
        let height = max(3, Int((Double(image.height) * scale).rounded()))

        // The depth estimate arrives as an 8-bit gray PNG; draw it into gray
        // bytes at the map's own resolution.
        var gray = [UInt8](repeating: 0, count: width * height)
        guard let context = CGContext(
            data: &gray, width: width, height: height, bitsPerComponent: 8,
            bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
            bitmapInfo: CGImageAlphaInfo.none.rawValue
        ) else { return nil }
        context.interpolationQuality = .high
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))

        // Core Graphics draws bottom-up; the map reads top-down like the frame.
        var field = [Float](repeating: 0, count: width * height)
        for y in 0..<height {
            let row = height - 1 - y
            for x in 0..<width {
                field[y * width + x] = Float(gray[row * width + x]) / 255
            }
        }
        let blurred = boxBlurred(field, width: width, height: height, radius: 2)

        var dx = [Float](repeating: 0, count: width * height)
        var dy = [Float](repeating: 0, count: width * height)
        var slopes: [Float] = []
        slopes.reserveCapacity(width * height / 16 + 1)
        for y in 0..<height {
            for x in 0..<width {
                let index = y * width + x
                let left = blurred[y * width + max(x - 1, 0)]
                let right = blurred[y * width + min(x + 1, width - 1)]
                let up = blurred[max(y - 1, 0) * width + x]
                let down = blurred[min(y + 1, height - 1) * width + x]
                dx[index] = (right - left) * 0.5
                dy[index] = (down - up) * 0.5
                if x % 4 == 0, y % 4 == 0 {
                    slopes.append((dx[index] * dx[index] + dy[index] * dy[index]).squareRoot())
                }
            }
        }
        slopes.sort()
        let steepest = slopes.isEmpty ? 0 : slopes[min(slopes.count - 1, slopes.count * 9 / 10)]
        let relief = steepest > 1e-6 ? Float(tan(55 * Double.pi / 180)) / steepest : 0

        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for index in 0..<(width * height) {
            let nx = -dx[index] * relief
            let ny = -dy[index] * relief
            let length = (nx * nx + ny * ny + 1).squareRoot()
            let out = index * 4
            rgba[out] = UInt8(clamping: Int(((nx / length) * 0.5 + 0.5) * 255))
            rgba[out + 1] = UInt8(clamping: Int(((ny / length) * 0.5 + 0.5) * 255))
            rgba[out + 2] = UInt8(clamping: Int(((1 / length) * 0.5 + 0.5) * 255))
            rgba[out + 3] = UInt8(clamping: Int((blurred[index] * 255).rounded()))
        }

        var data = Data()
        withUnsafeBytes(of: UInt32(width).littleEndian) { data.append(contentsOf: $0) }
        withUnsafeBytes(of: UInt32(height).littleEndian) { data.append(contentsOf: $0) }
        data.append(contentsOf: rgba)
        return data
    }

    /// The surface map's long side: enough relief for the shading pass, which
    /// works at 512 px, without carrying a full-size frame.
    private static let maxMapSide = 768

    /// A separable box blur, used to drop the 8-bit steps of a depth estimate
    /// before its gradient is read.
    private static func boxBlurred(_ values: [Float], width: Int, height: Int, radius: Int) -> [Float] {
        guard radius > 0, width > 2, height > 2 else { return values }
        var horizontal = [Float](repeating: 0, count: values.count)
        var result = [Float](repeating: 0, count: values.count)
        for y in 0..<height {
            let row = y * width
            for x in 0..<width {
                let lo = max(x - radius, 0), hi = min(x + radius, width - 1)
                var sum: Float = 0
                for sample in lo...hi { sum += values[row + sample] }
                horizontal[row + x] = sum / Float(hi - lo + 1)
            }
        }
        for y in 0..<height {
            let lo = max(y - radius, 0), hi = min(y + radius, height - 1)
            for x in 0..<width {
                var sum: Float = 0
                for sample in lo...hi { sum += horizontal[sample * width + x] }
                result[y * width + x] = sum / Float(hi - lo + 1)
            }
        }
        return result
    }
}

/// What the canvas draws for Relight: where each light sits on the
/// photograph (0…1 from its top left) and which one the panel edits.
struct RelightOverlay: Equatable {
    struct Light: Equatable {
        /// The bulb (point and spot) or the sun's bearing point.
        var position: CGPoint
        /// Where a spot's beam points; ignored by the other kinds.
        var aim: CGPoint
        var spot: Bool
        /// The spot's half angle in degrees (5…85).
        var halfAngle: CGFloat
    }

    var lights: [Light]
    var selection: Int
}

/// One light's controls: its type, its colour and the sliders that type uses.
///
/// A light lives in an array, which the dotted-path editor doesn't model, so
/// every control here writes through the model's light methods.
struct RelightLightEditor: View {
    var model: EditorModel
    let index: Int

    private struct Row {
        let title: String
        let field: String
        let range: ClosedRange<Double>
        let step: Double
        let defaultValue: Double
    }

    private var light: JSONValue { model.relightLight(index) }
    private var kind: String { light["kind"].string }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                RowLabel(title: "Light \(index + 1)")
                Spacer(minLength: 8)
                WordButton(title: "Remove") { model.removeRelightLight(at: index) }
            }
            .padding(.horizontal, Theme.Size.gutter)
            .frame(height: Theme.Size.row)
            ChoiceRow(
                title: "Type",
                items: [
                    .option("Point", tag: "point"),
                    .option("Spot", tag: "spot"),
                    .option("Directional", tag: "directional"),
                ],
                selection: kind,
                changed: kind != "point",
                help: "A point light spreads in every direction, a spot adds a cone, and a directional light is the sun: one direction and no falloff. Drag its handle on the photograph to move it.",
                choose: { model.setRelightLightKind(index, $0) }
            )
            ForEach(rows, id: \.field) { row in
                LabeledSlider(
                    title: row.title,
                    value: Binding(
                        get: { model.relightLightValue(index, row.field) },
                        set: { model.setRelightLight(index, row.field, $0) }
                    ),
                    range: row.range,
                    step: row.step,
                    defaultValue: row.defaultValue,
                    modified: model.relightLightValue(index, row.field) != row.defaultValue,
                    reset: { model.setRelightLight(index, row.field, row.defaultValue) },
                    editing: { $0 ? model.beginInteraction() : model.endInteraction() }
                )
            }
            HStack(spacing: 8) {
                RowLabel(title: "Colour")
                Spacer(minLength: 8)
                ColorPicker("", selection: color).labelsHidden()
            }
            .padding(.horizontal, Theme.Size.gutter)
            .frame(height: Theme.Size.row)
        }
        .padding(.vertical, 4)
        .background(model.relightSelection == index ? Color.primary.opacity(0.05) : Color.clear)
        .onTapGesture { model.selectRelight(index) }
    }

    /// The sliders this light type uses; the ones it ignores stay out of the
    /// way so a light reads as one idea rather than every knob at once.
    private var rows: [Row] {
        var rows: [Row] = [
            Row(title: "Intensity", field: "intensity", range: 0 ... 100, step: 1, defaultValue: 40),
        ]
        if kind != "directional" {
            rows += [
                Row(title: "Horizontal", field: "position.0", range: 0 ... 1, step: 0.01, defaultValue: 0.5),
                Row(title: "Vertical", field: "position.1", range: 0 ... 1, step: 0.01, defaultValue: 0.5),
                Row(title: "Depth", field: "depth", range: 0 ... 100, step: 1, defaultValue: 0),
                Row(title: "Falloff", field: "falloff", range: 0 ... 100, step: 1, defaultValue: 30),
            ]
        }
        if kind != "point" {
            rows += [
                Row(title: "Angle", field: "angle", range: 0 ... 360, step: 1, defaultValue: 135),
                Row(title: "Elevation", field: "elevation", range: -180 ... 180, step: 1, defaultValue: 60),
            ]
        }
        if kind == "spot" {
            rows += [
                Row(title: "Aim horizontal", field: "aim.0", range: 0 ... 1, step: 0.01, defaultValue: 0.5),
                Row(title: "Aim vertical", field: "aim.1", range: 0 ... 1, step: 0.01, defaultValue: 0.5),
                Row(title: "Cone", field: "cone", range: 0 ... 100, step: 1, defaultValue: 40),
                Row(title: "Feather", field: "feather", range: 0 ... 100, step: 1, defaultValue: 50),
            ]
        }
        rows += [
            Row(title: "Temperature", field: "temperature", range: -100 ... 100, step: 1, defaultValue: 0),
            Row(title: "Tint", field: "tint", range: -100 ... 100, step: 1, defaultValue: 0),
        ]
        return rows
    }

    private var color: Binding<Color> {
        Binding(
            get: {
                let channels = model.relightLightColor(index)
                guard channels.count == 3 else { return .white }
                return Color(.sRGB, red: channels[0], green: channels[1], blue: channels[2], opacity: 1)
            },
            set: { new in
                let srgb = NSColor(new).usingColorSpace(.sRGB) ?? .white
                model.setRelightLightColor(index, [
                    Double(srgb.redComponent), Double(srgb.greenComponent), Double(srgb.blueComponent),
                ])
            }
        )
    }
}

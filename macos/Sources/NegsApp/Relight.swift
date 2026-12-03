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
    static func surfaceMap(depthPNGBase64: String) -> Data? {
        guard let png = Data(base64Encoded: depthPNGBase64),
              let source = CGImageSourceCreateWithData(png as CFData, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil)
        else { return nil }
        let width = image.width
        let height = image.height
        guard width > 2, height > 2 else { return nil }

        // The depth estimate arrives as an 8-bit gray PNG; draw it into gray
        // bytes so the gradient is read at the estimate's own resolution.
        var depth = [UInt8](repeating: 0, count: width * height)
        guard let context = CGContext(
            data: &depth, width: width, height: height, bitsPerComponent: 8,
            bytesPerRow: width, space: CGColorSpaceCreateDeviceGray(),
            bitmapInfo: CGImageAlphaInfo.none.rawValue
        ) else { return nil }
        context.interpolationQuality = .high
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))

        // A depth step of one 8-bit level is a small height change; this scale
        // keeps slopes near 45° at the strongest edges without flattening the
        // gentle ones.
        let slope: Float = 4
        var rgba = [UInt8](repeating: 0, count: width * height * 4)
        for y in 0..<height {
            // Core Graphics draws bottom-up; the map reads top-down like the frame.
            let row = height - 1 - y
            for x in 0..<width {
                let index = row * width + x
                let h = Float(depth[index]) / 255
                let left = Float(depth[row * width + max(x - 1, 0)]) / 255
                let right = Float(depth[row * width + min(x + 1, width - 1)]) / 255
                let up = Float(depth[max(row - 1, 0) * width + x]) / 255
                let down = Float(depth[min(row + 1, height - 1) * width + x]) / 255
                let dx = (right - left) * 0.5 * slope
                let dy = (down - up) * 0.5 * slope
                let length = (dx * dx + dy * dy + 1).squareRoot()
                let out = index * 4
                rgba[out] = UInt8(clamping: Int(((-dx / length) * 0.5 + 0.5) * 255))
                rgba[out + 1] = UInt8(clamping: Int(((-dy / length) * 0.5 + 0.5) * 255))
                rgba[out + 2] = UInt8(clamping: Int(((1 / length) * 0.5 + 0.5) * 255))
                rgba[out + 3] = UInt8(clamping: Int((h * 255).rounded()))
            }
        }

        var data = Data()
        withUnsafeBytes(of: UInt32(width).littleEndian) { data.append(contentsOf: $0) }
        withUnsafeBytes(of: UInt32(height).littleEndian) { data.append(contentsOf: $0) }
        data.append(contentsOf: rgba)
        return data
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

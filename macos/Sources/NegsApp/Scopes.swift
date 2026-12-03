import CoreGraphics
import Foundation
import SwiftUI

/// The Develop panel's modes: the five ported scopes.
///
/// The raw values persist in `AppStorage`; they are the reference panel's
/// mode buttons, in its order.
enum ScopeMode: String, CaseIterable, Sendable {
    case luma, rgb, parade, vector, histogram
    /// Fork-only: the white-balance colour sample, reached from the picker.
    case picker

    /// The five ported modes, in hover-bar order.
    static let ported: [ScopeMode] = [.luma, .rgb, .parade, .vector, .histogram]

    /// What the selector offers: the five ported modes.
    ///
    /// The reference reveals them in a hover bar; this panel shows them
    /// always, so the current mode is never hidden. Colour sample is left out
    /// because the white-balance eyedropper sets it.
    static let selectable: [ScopeMode] = ported

    /// The short label the selector shows.
    var label: String {
        switch self {
        case .luma: "L"
        case .rgb: "RGB"
        case .parade: "P"
        case .vector: "V"
        case .histogram: "H"
        case .picker: "SAMPLE"
        }
    }

    /// The full name, for VoiceOver and menus.
    var title: String {
        switch self {
        case .luma: "Luma waveform"
        case .rgb: "RGB waveform"
        case .parade: "RGB parade"
        case .vector: "Vectorscope"
        case .histogram: "RGB histogram"
        case .picker: "Colour sample"
        }
    }

    var symbol: String {
        switch self {
        case .luma: "waveform.path"
        case .rgb: "waveform.path.ecg"
        case .parade: "chart.bar.xaxis"
        case .vector: "circle.hexagongrid"
        case .histogram: "chart.bar.fill"
        case .picker: "eyedropper"
        }
    }

    /// The raster the engine's packet carries, or nil where SwiftUI draws.
    var plane: Int? {
        switch self {
        case .rgb: 0
        case .luma: 1
        case .parade: 2
        case .vector: 3
        case .histogram, .picker: nil
        }
    }
}

/// One scope packet from the engine: four histograms and four 256×256 rasters.
///
/// The engine counts the displayed crop and quarter turns, so switching modes
/// never asks again. Colour is premultiplied here once, which is what Core
/// Graphics composites.
final class ScopeRaster: @unchecked Sendable {
    static let edge = 256
    static let bins = 256
    static let planeBytes = edge * edge * 4
    /// `NEGSSCP1`, two `u32`s (bins, edge), four bin arrays, four rasters.
    static let packetBytes = 16 + 4 * bins * 4 + 4 * planeBytes

    /// Bins in packet order: red, green, blue, luma.
    let channels: [[Float]]
    private let images: [CGImage?]

    init(channels: [[Float]], images: [CGImage?]) {
        self.channels = channels
        self.images = images
    }

    func image(for mode: ScopeMode) -> CGImage? {
        mode.plane.flatMap { images[$0] }
    }

    static func decode(_ data: Data) -> ScopeRaster? {
        guard data.count == packetBytes, data.prefix(8) == Data("NEGSSCP1".utf8) else { return nil }
        let header = data.withUnsafeBytes { raw in
            (
                raw.loadUnaligned(fromByteOffset: 8, as: UInt32.self),
                raw.loadUnaligned(fromByteOffset: 12, as: UInt32.self)
            )
        }
        guard header.0 == UInt32(bins), header.1 == UInt32(edge) else { return nil }

        let channels = (0 ..< 4).map { channel in
            (0 ..< bins).map { bin -> Float in
                let offset = 16 + (channel * bins + bin) * 4
                let bits = data.withUnsafeBytes { $0.loadUnaligned(fromByteOffset: offset, as: UInt32.self) }
                return Float(bitPattern: UInt32(littleEndian: bits))
            }
        }
        let planes = (0 ..< 4).compactMap { plane -> CGImage? in
            let start = 16 + 4 * bins * 4 + plane * planeBytes
            return image(Data(data[start ..< start + planeBytes]))
        }
        guard planes.count == 4 else { return nil }
        return ScopeRaster(channels: channels, images: planes)
    }

    private static func image(_ plane: Data) -> CGImage? {
        var rgba = [UInt8](plane)
        for offset in stride(from: 0, to: rgba.count, by: 4) {
            let alpha = Int(rgba[offset + 3])
            if alpha == 255 { continue }
            if alpha == 0 {
                rgba[offset] = 0; rgba[offset + 1] = 0; rgba[offset + 2] = 0
                continue
            }
            rgba[offset] = UInt8(Int(rgba[offset]) * alpha / 255)
            rgba[offset + 1] = UInt8(Int(rgba[offset + 1]) * alpha / 255)
            rgba[offset + 2] = UInt8(Int(rgba[offset + 2]) * alpha / 255)
        }
        guard let provider = CGDataProvider(data: Data(rgba) as CFData) else { return nil }
        return CGImage(
            width: edge, height: edge, bitsPerComponent: 8, bitsPerPixel: 32,
            bytesPerRow: edge * 4, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
            provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent
        )
    }
}

/// The panel: one square scope, a mode selector, and the display tools.
///
/// The reference reveals everything on hover; here the selector and the
/// exposure of the fork's overlays are always visible, because a hover bar
/// that appears over the trace is hard to hit and hides which mode is on.
struct ScopePanelView: View {
    let raster: ScopeRaster?
    var colorSample: ColorSample?
    var isUpdating = false
    var setScopeMode: (ScopeMode) -> Void = { _ in }
    var clippingEnabled = false
    var setClippingEnabled: (Bool) -> Void = { _ in }
    var falseColorEnabled = false
    var setFalseColorEnabled: (Bool) -> Void = { _ in }
    var saturationOverlayEnabled = false
    var setSaturationOverlayEnabled: (Bool) -> Void = { _ in }
    var skinToneOverlayEnabled = false
    var setSkinToneOverlayEnabled: (Bool) -> Void = { _ in }
    var neutralCandidatesEnabled = false
    var setNeutralCandidatesEnabled: (Bool) -> Void = { _ in }

    @AppStorage("scopeMode") private var mode = ScopeMode.luma
    /// Side of the square plot; dragged with the handle below and remembered.
    @AppStorage("scopeSide") private var side = ScopePanelView.defaultSide
    /// The height while the handle is dragged, saved to `side` when let go.
    @State private var dragSide: Double?

    /// A square plot never smaller than the selector, nor larger than the
    /// inspector's width (the layout clamps that).
    static let sides = 180.0 ... 640.0
    static let defaultSide = 300.0

    var body: some View {
        VStack(spacing: StudioStyle.Space.compact) {
            panel
            modeSelector
            toolRow
            resizeHandle
            if showsLegend {
                legends.padding(.horizontal, 3)
            }
        }
        .onAppear { setScopeMode(mode) }
        .onChange(of: mode) { _, value in setScopeMode(value) }
    }

    /// The plot fills the panel's width and uses the height the handle sets,
    /// as the reference's analytics graph does. The waveforms and the
    /// histogram stretch with the width (their horizontal axis is spatial or
    /// tonal); the vectorscope keeps a square drawing area inside it, so its
    /// circles are never ellipses.
    private var panel: some View {
        plot
            .frame(maxWidth: .infinity)
            .frame(height: CGFloat(dragSide ?? side))
            .background(StudioStyle.plot, in: RoundedRectangle(cornerRadius: 4))
            .clipShape(RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(Theme.line, lineWidth: 0.8))
            .animation(.easeInOut(duration: 0.18), value: mode)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Scope view")
    }

    @ViewBuilder private var plot: some View {
        switch mode {
        case .luma, .rgb, .parade:
            ScopePlot(image: raster?.image(for: mode))
        case .vector:
            ScopePlot(image: raster?.image(for: mode), keepsCircle: true)
        case .histogram:
            ScopeHistogramView(raster: raster)
        case .picker:
            ColorPickerScopeView(sample: colorSample)
        }
    }

    /// A full-width segmented selector: a real hit target per mode, and the
    /// current mode marked whether or not the pointer is over the plot.
    private var modeSelector: some View {
        HStack(spacing: 2) {
            ForEach(ScopeMode.selectable, id: \.self) { option in
                modeButton(option)
            }
        }
        .padding(2)
        .background(Theme.line.opacity(0.35), in: RoundedRectangle(cornerRadius: 6))
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Scope mode")
    }

    private var divider: some View {
        Rectangle().fill(Theme.line).frame(width: 1, height: 14)
    }

    /// The display tools sit under the selector — the clipping warning, this
    /// fork's diagnostic overlays, the busy spinner, and the named menu.
    private var toolRow: some View {
        HStack(spacing: 4) {
            iconButton(
                clippingEnabled ? "exclamationmark.triangle.fill" : "exclamationmark.triangle",
                on: clippingEnabled, label: "Clipping indicators",
                help: "Toggle clipping colours on the photograph. Red marks clipped highlights; blue marks crushed shadows."
            ) { setClippingEnabled(!clippingEnabled) }
            divider
            iconButton(
                "paintpalette", on: falseColorEnabled, label: "False Color",
                help: "Paint false colour over the photograph."
            ) { setFalseColorEnabled(!falseColorEnabled) }
            iconButton(
                "circle.lefthalf.filled", on: saturationOverlayEnabled, label: "Saturation overlay",
                help: "Saturation overlay: mark over-saturated areas on the photograph."
            ) { setSaturationOverlayEnabled(!saturationOverlayEnabled) }
            iconButton(
                "person.crop.circle", on: skinToneOverlayEnabled, label: "Skin tone overlay",
                help: "Skin tone overlay: mark skin tones outside the portrait range."
            ) { setSkinToneOverlayEnabled(!skinToneOverlayEnabled) }
            iconButton(
                "sun.max", on: neutralCandidatesEnabled, label: "Highlight neutrals",
                help: "Mark highlight pixels that can still be white balanced."
            ) { setNeutralCandidatesEnabled(!neutralCandidatesEnabled) }
            Spacer(minLength: 4)
            if isUpdating {
                ProgressView().controlSize(.mini).frame(width: 16)
            }
            extrasMenu
        }
        .padding(.horizontal, 2)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Scope display tools")
    }

    private func modeButton(_ option: ScopeMode) -> some View {
        let selected = active(option)
        return Button {
            mode = option
        } label: {
            Text(option.label)
                .font(.system(size: 11, weight: .semibold, design: .monospaced))
                .foregroundStyle(selected ? Color.black : Theme.label.opacity(0.85))
                .frame(maxWidth: .infinity, minHeight: 22)
                .contentShape(Rectangle())
                .background(selected ? Color.white.opacity(0.92) : Color.clear,
                            in: RoundedRectangle(cornerRadius: 4))
        }
        .buttonStyle(.plain)
        .help(option.title)
        .accessibilityLabel(option.title)
        .accessibilityValue(selected ? "Selected" : "")
        .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

    private func active(_ option: ScopeMode) -> Bool {
        mode == option
    }

    private func iconButton(_ symbol: String, on: Bool, label: String, help: String,
                            action: @escaping () -> Void) -> some View
    {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(on ? Color.cyan : Theme.label.opacity(0.8))
                .frame(width: 24, height: 20)
                .contentShape(Rectangle())
                .background(on ? Color.cyan.opacity(0.16) : Color.clear,
                            in: RoundedRectangle(cornerRadius: 4))
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(label)
        .accessibilityValue(on ? "On" : "Off")
    }

    /// The named list of the overlay toggles, for discovery and VoiceOver.
    private var extrasMenu: some View {
        Menu {
            Toggle("False colour", isOn: Binding(get: { falseColorEnabled }, set: setFalseColorEnabled))
            Toggle("Saturation overlay", isOn: Binding(get: { saturationOverlayEnabled }, set: setSaturationOverlayEnabled))
            Toggle("Skin tone overlay", isOn: Binding(get: { skinToneOverlayEnabled }, set: setSkinToneOverlayEnabled))
            Toggle("Highlight neutrals", isOn: Binding(get: { neutralCandidatesEnabled }, set: setNeutralCandidatesEnabled))
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(Theme.label.opacity(0.8))
                .frame(width: 24, height: 20)
                .contentShape(Rectangle())
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel("More scope tools")
    }

    private var showsLegend: Bool {
        falseColorEnabled || saturationOverlayEnabled || skinToneOverlayEnabled || neutralCandidatesEnabled
    }

    @ViewBuilder private var legends: some View {
        VStack(spacing: 4) {
            if falseColorEnabled { FalseColorLegend() }
            if saturationOverlayEnabled { SaturationOverlayLegend() }
            if skinToneOverlayEnabled { SkinToneOverlayLegend() }
            if neutralCandidatesEnabled { NeutralCandidateLegend() }
        }
    }

    /// A grabber under the plot: the square grows and shrinks with it.
    private var resizeHandle: some View {
        Capsule().fill(Theme.track).frame(width: 32, height: 3)
            .frame(maxWidth: .infinity, minHeight: 8)
            .contentShape(Rectangle())
            .onHover { inside in
                if inside {
                    NSCursor.resizeUpDown.push()
                } else {
                    NSCursor.pop()
                }
            }
            // Measured in the window: the handle moves with the panel, so in
            // its own coordinates the translation shrank as the panel grew.
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .global)
                .onChanged { drag in
                    dragSide = Self.clamped(side + drag.translation.height)
                }
                .onEnded { drag in
                    side = Self.clamped(side + drag.translation.height)
                    dragSide = nil
                })
            .onTapGesture(count: 2) { side = Self.defaultSide }
            .help("Drag to resize the scope")
            .accessibilityLabel("Scope size")
            .accessibilityValue("\(Int(side)) points")
            .accessibilityAdjustableAction { direction in
                side = Self.clamped(side + (direction == .increment ? 20 : -20))
            }
    }

    /// Whole points keep the trace's raster edges from shimmering mid-drag.
    private static func clamped(_ side: Double) -> Double {
        min(max(side.rounded(), sides.lowerBound), sides.upperBound)
    }

}

/// One 256×256 raster, drawn without smoothing so the trace stays crisp.
private struct ScopePlot: View {
    let image: CGImage?
    /// The vectorscope's graticule only stays circular in a square area.
    var keepsCircle = false

    var body: some View {
        ZStack {
            StudioStyle.plot
            if let image {
                if keepsCircle {
                    GeometryReader { proxy in
                        let edge = min(proxy.size.width, proxy.size.height)
                        Image(decorative: image, scale: 1)
                            .interpolation(.none)
                            .resizable()
                            .frame(width: edge, height: edge)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                } else {
                    Image(decorative: image, scale: 1)
                        .interpolation(.none)
                        .resizable()
                }
            } else {
                Text("No developed photograph")
                    .font(Theme.text(13, italic: true))
                    .foregroundStyle(Theme.dim)
            }
        }
        .accessibilityElement()
        .accessibilityLabel("Scope plot")
        .accessibilityValue(image == nil ? "No developed photograph" : "Developed photograph trace")
    }
}

/// The histogram mode: three channels, filled at 40% under a fine line, lightened.
private struct ScopeHistogramView: View {
    let raster: ScopeRaster?

    private static let colours = [
        Color(red: 1.0, green: 0.42, blue: 0.42),
        Color(red: 0.42, green: 0.80, blue: 0.47),
        Color(red: 0.30, green: 0.59, blue: 1.0),
    ]

    var body: some View {
        Canvas { context, size in
            guard let raster else { return }
            let channels = Array(raster.channels.prefix(3))
            let peak = max(channels.flatMap { $0 }.max() ?? 0, 0.0001)
            context.blendMode = .lighten
            for (colour, bins) in zip(Self.colours, channels) {
                guard bins.count > 1 else { continue }
                var line = Path()
                for (index, value) in bins.enumerated() {
                    let x = size.width * CGFloat(index) / CGFloat(bins.count - 1)
                    let y = size.height * (1 - CGFloat(min(Double(value) / Double(peak), 1)))
                    if index == 0 {
                        line.move(to: CGPoint(x: x, y: y))
                    } else {
                        line.addLine(to: CGPoint(x: x, y: y))
                    }
                }
                var fill = line
                fill.addLine(to: CGPoint(x: size.width, y: size.height))
                fill.addLine(to: CGPoint(x: 0, y: size.height))
                fill.closeSubpath()
                context.fill(fill, with: .color(colour.opacity(0.4)))
                context.stroke(line, with: .color(colour), lineWidth: 1.5)
            }
        }
        .background(StudioStyle.plot)
        .accessibilityElement()
        .accessibilityLabel("RGB histogram")
        .accessibilityValue(raster == nil ? "No developed photograph" : "Red, green and blue tones of the developed photograph")
    }
}

private struct NeutralCandidateLegend: View {
    var body: some View {
        HStack(spacing: 5) {
            Circle().fill(Color.green).frame(width: 7, height: 7)
            Text("RGB channel spread <2% · mean brightness >10%")
                .font(.system(size: 8, weight: .medium, design: .monospaced))
                .foregroundStyle(Theme.dim)
                .lineLimit(1)
                .minimumScaleFactor(0.72)
            Spacer(minLength: 0)
        }
    }
}

private struct FalseColorLegend: View {
    private let stops: [(String, Color)] = [
        (".02", Color(red: 0.00, green: 0.04, blue: 0.04)), (".08", Color(red: 0.05, green: 0.09, blue: 0.19)),
        (".14", Color(red: 0.05, green: 0.17, blue: 0.28)), (".22", Color(red: 0.13, green: 0.29, blue: 0.21)),
        (".33", Color(red: 0.18, green: 0.40, blue: 0.27)), (".46", Color(red: 0.46, green: 0.46, blue: 0.46)),
        (".60", Color(red: 0.67, green: 0.65, blue: 0.22)), (".73", Color(red: 0.62, green: 0.39, blue: 0.18)),
        (".91", Color(red: 0.33, green: 0.15, blue: 0.07)), (".96+", Color(red: 0.26, green: 0.05, blue: 0.05)),
    ]

    var body: some View {
        HStack(spacing: 3) {
            ForEach(Array(stops.enumerated()), id: \.offset) { _, stop in
                VStack(spacing: 3) {
                    RoundedRectangle(cornerRadius: 2).fill(stop.1).frame(height: 5)
                    Text(stop.0).font(.system(size: 8, weight: .medium, design: .monospaced)).foregroundStyle(.secondary)
                }
            }
            Text("Y").font(.system(size: 8, weight: .semibold, design: .monospaced)).foregroundStyle(.tertiary)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Rec.709 luma false color scale using the Mono Balance exposure bands")
    }
}

private struct SaturationOverlayLegend: View {
    var body: some View {
        let colors = [Color(red: 0.00, green: 0.04, blue: 0.04),
                      Color(red: 0.03, green: 0.06, blue: 0.12),
                      Color(red: 0.05, green: 0.09, blue: 0.19),
                      Color(red: 0.05, green: 0.17, blue: 0.28),
                      Color(red: 0.13, green: 0.29, blue: 0.21),
                      Color(red: 0.18, green: 0.40, blue: 0.27),
                      Color(red: 0.46, green: 0.46, blue: 0.46),
                      Color(red: 0.67, green: 0.65, blue: 0.22),
                      Color(red: 0.62, green: 0.39, blue: 0.18),
                      Color(red: 0.52, green: 0.25, blue: 0.22),
                      Color(red: 0.41, green: 0.19, blue: 0.16),
                      Color(red: 0.37, green: 0.07, blue: 0.07),
                      Color(red: 0.30, green: 0.01, blue: 0.01)]
        VStack(spacing: 3) {
            HStack(spacing: 6) {
                Text("SAT").font(.system(size: 8, weight: .semibold, design: .monospaced))
                    .foregroundStyle(.tertiary)
                HStack(spacing: 0) {
                    ForEach(Array(colors.enumerated()), id: \.offset) { _, color in
                        Rectangle().fill(color)
                    }
                }
                .frame(height: 7)
                Text("0–100%").font(.system(size: 8, weight: .medium, design: .monospaced))
                    .foregroundStyle(.secondary)
            }
            HStack(spacing: 3) {
                Text("0–1% near-neutral")
                Spacer(minLength: 2)
                Text("16–22% midrange").foregroundStyle(Color(red: 0.72, green: 0.72, blue: 0.44))
                Spacer(minLength: 2)
                Text("74%+ strong · no fixed target")
            }
            .font(.system(size: 7, weight: .medium, design: .monospaced))
            .foregroundStyle(.secondary)
            .lineLimit(1)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            "DCTL saturation bands from near neutral to high saturation. No fixed saturation level is an ideal for every image."
        )
    }
}

private struct SkinToneOverlayLegend: View {
    var body: some View {
        HStack(spacing: 5) {
            Circle().fill(Color.yellow).frame(width: 7, height: 7)
            Text("Skin-tone line")
            Circle().fill(Color(red: 0.92, green: 0.08, blue: 0.78)).frame(width: 7, height: 7)
            Text("Magenta")
            Circle().fill(Color.green).frame(width: 7, height: 7)
            Text("Green")
            Text("· hue guide, not a skin mask")
                .foregroundStyle(.tertiary)
            Spacer(minLength: 0)
        }
        .font(.system(size: 8, weight: .medium, design: .monospaced))
        .foregroundStyle(Theme.dim)
        .lineLimit(1)
        .minimumScaleFactor(0.72)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(
            "Skin hue guide: yellow is near the skin-tone line, magenta indicates magenta deviation, and green indicates green deviation. This is not a skin mask."
        )
    }
}

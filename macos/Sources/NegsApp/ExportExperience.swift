import AppKit
import CoreImage
import ImageIO
import Observation
import SwiftUI
import UniformTypeIdentifiers

// The export experience follows Fotufilm's 480 pt dialog: one format, one
// finished size, quality, metadata, a live delivered-pixel line, and Cancel
// beside Export. Its posting canvases — Cover, Square, Portrait and Story —
// are here as finish choices, so the photograph is fitted whole on display
// white rather than cropped to a feed.

/// A fixed-aspect posting canvas. The aspects and 5% margin are Fotufilm's;
/// Cover is the 16:9 screen shape the same family needs.
enum SocialCanvasPreset: String, CaseIterable, Codable, Identifiable, Sendable {
    case none, cover, square, portrait, story

    var id: String { rawValue }

    var title: String {
        switch self {
        case .none: "None"
        case .cover: "Cover"
        case .square: "Square Post"
        case .portrait: "Portrait Post"
        case .story: "Story"
        }
    }

    var shape: String? {
        switch self {
        case .none: nil
        case .cover: "16:9"
        case .square: "1:1"
        case .portrait: "4:5"
        case .story: "9:16"
        }
    }

    var detail: String? {
        switch self {
        case .none: nil
        case .cover: "A 16:9 landscape canvas with a white margin."
        case .square: "A square 1:1 canvas for posting."
        case .portrait: "A 4:5 portrait canvas for posting."
        case .story: "A 9:16 story canvas."
        }
    }

    var aspect: CGSize? {
        switch self {
        case .none: nil
        case .cover: CGSize(width: 16, height: 9)
        case .square: CGSize(width: 1, height: 1)
        case .portrait: CGSize(width: 4, height: 5)
        case .story: CGSize(width: 9, height: 16)
        }
    }

    /// The finished canvas around a photograph, exactly as
    /// `PrintFramePlacement.layout` in Fotufilm's engine computes it: the
    /// photograph is fitted whole, touching the 5%-of-short-side margin on
    /// the binding side. Never rotated or cropped.
    func canvasSize(for photo: CGSize) -> CGSize {
        guard let aspect, photo.width > 0, photo.height > 0 else { return photo }
        let ratio = aspect.width / aspect.height
        let margin = 0.05 * min(1, ratio)
        let height = max(photo.width / (ratio - 2 * margin), photo.height / (1 - 2 * margin))
        return CGSize(width: ceil(height * ratio), height: ceil(height))
    }

    /// Where the photograph sits in the canvas, its edges rounded outward the
    /// way the native compositor places it.
    func imageRect(for photo: CGSize) -> CGRect {
        let canvas = canvasSize(for: photo)
        guard canvas.width > 0, canvas.height > 0 else { return .zero }
        return CGRect(x: ((canvas.width - photo.width) / 2).rounded(),
                      y: ((canvas.height - photo.height) / 2).rounded(),
                      width: photo.width, height: photo.height)
    }
}

/// The sizes Fotufilm's dialog offers, measured on the finished picture.
struct ExportSizeChoice: Identifiable, Equatable, Sendable {
    enum Scale: Equatable, Sendable {
        case full
        case fraction(Double)
        case edge(Int)
    }

    let id: String
    let title: String
    let detail: String
    let scale: Scale

    var fraction: Double? {
        if case let .fraction(value) = scale { return value }
        return nil
    }

    func size(for photo: CGSize) -> ExportSize {
        let long = max(photo.width, photo.height)
        switch scale {
        case .full:
            return .full
        case let .fraction(fraction):
            guard long > 0 else { return .full }
            return .long(edge: max(1, Int((long * fraction).rounded())))
        case let .edge(edge):
            return .long(edge: edge)
        }
    }

    /// The pixels this size delivers of a finished picture.
    func pixels(for photo: CGSize) -> CGSize {
        guard photo.width > 0, photo.height > 0 else { return photo }
        let long = max(photo.width, photo.height)
        let edge: CGFloat = switch scale {
        case .full: long
        case let .fraction(fraction): (long * fraction).rounded()
        case let .edge(edge): min(CGFloat(edge), long)
        }
        guard edge < long - 0.5 else { return photo }
        func outward(_ value: CGFloat) -> CGFloat {
            max(1, ceil(value * edge / long - 1e-6))
        }
        return CGSize(width: outward(photo.width), height: outward(photo.height))
    }

    /// All the sizes the dialog lists for a finished picture. Fractions and
    /// fixed long edges only appear when they make a useful smaller file.
    static func options(for photo: CGSize, batch: Bool) -> [ExportSizeChoice] {
        let long = max(photo.width, photo.height)
        if long <= 0 {
            guard batch else {
                return [ExportSizeChoice(id: "full", title: "Full resolution", detail: "", scale: .full)]
            }
            // A batch is measured per photograph. Its card still lists the
            // common long-edge sizes, named plainly because no one dimensions
            // line can stand for the whole selection.
            return [ExportSizeChoice(id: "full", title: "Full resolution", detail: "", scale: .full)]
                + [("Large", 0.75), ("Medium", 0.5), ("Small", 0.25)].map { title, fraction in
                    ExportSizeChoice(id: "\(fraction)", title: title,
                                     detail: "\(Int(fraction * 100))%", scale: .fraction(fraction))
                }
                + [3840, 2048, 1600].map { edge in
                    ExportSizeChoice(id: "\(edge)", title: "\(edge) px long edge",
                                     detail: "Long edge", scale: .edge(edge))
                }
        }
        var choices = [ExportSizeChoice(id: "full", title: "Full resolution",
                                        detail: "\(Int(photo.width)) × \(Int(photo.height))", scale: .full)]
        if !batch {
            for (title, fraction) in [("Large", 0.75), ("Medium", 0.5), ("Small", 0.25)] {
                let edge = (long * fraction).rounded()
                guard edge >= 640, edge < long - 1 else { continue }
                let pixels = ExportSizeChoice(id: "\(fraction)", title: title, detail: "",
                                              scale: .fraction(fraction)).pixels(for: photo)
                choices.append(ExportSizeChoice(id: "\(fraction)", title: title,
                                                detail: "\(Int(pixels.width)) × \(Int(pixels.height))",
                                                scale: .fraction(fraction)))
            }
        } else {
            for (title, fraction) in [("Large", 0.75), ("Medium", 0.5), ("Small", 0.25)] {
                choices.append(ExportSizeChoice(id: "\(fraction)", title: title,
                                                detail: "\(Int(fraction * 100))%", scale: .fraction(fraction)))
            }
        }
        for edge in [3840, 2048, 1600] where CGFloat(edge) < long - 1 {
            let pixels = ExportSizeChoice(id: "\(edge)", title: "\(edge) px long edge", detail: "",
                                          scale: .edge(edge)).pixels(for: photo)
            choices.append(ExportSizeChoice(id: "\(edge)", title: "\(edge) px long edge",
                                            detail: "\(Int(pixels.width)) × \(Int(pixels.height))",
                                            scale: .edge(edge)))
        }
        return choices
    }

    static func choice(id: String, in options: [ExportSizeChoice]) -> ExportSizeChoice {
        options.first { $0.id == id } ?? options[0]
    }
}

private extension ExportSize {
    static func long(edge: Int) -> ExportSize {
        ExportSize(edge: .long, pixels: min(max(edge, pixelRange.lowerBound), pixelRange.upperBound))
    }
}

/// The dialog's choices, remembered for the next export.
struct ExportPreferences: Codable, Equatable, Sendable {
    var format = OutputFormat.png.rawValue
    var sizeID = "full"
    var quality = 95
    var metadata = SaveSettings.MetadataChoice.noLocation.rawValue
    var canvas = SocialCanvasPreset.none.rawValue
    /// 0 = sRGB. Social posts should start in sRGB, not the preview's P3.
    var colorSpace = 0
    /// nil uses the format's default: 16-bit TIFF, 8-bit PNG/JPEG.
    var bitDepth: Int?

    init() {}

    private enum CodingKeys: String, CodingKey {
        case format, sizeID, quality, metadata, canvas, colorSpace, bitDepth
    }

    /// Cards saved before colour/depth controls keep their old choices and
    /// take sRGB/8-bit for the two new fields.
    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        format = try container.decodeIfPresent(String.self, forKey: .format) ?? "png"
        sizeID = try container.decodeIfPresent(String.self, forKey: .sizeID) ?? "full"
        quality = try container.decodeIfPresent(Int.self, forKey: .quality) ?? 95
        metadata = try container.decodeIfPresent(String.self, forKey: .metadata)
            ?? SaveSettings.MetadataChoice.noLocation.rawValue
        canvas = try container.decodeIfPresent(String.self, forKey: .canvas) ?? "none"
        colorSpace = try container.decodeIfPresent(Int.self, forKey: .colorSpace) ?? 0
        bitDepth = try container.decodeIfPresent(Int.self, forKey: .bitDepth)
    }

    var outputFormat: OutputFormat {
        OutputFormat(rawValue: format) ?? .png
    }

    var metadataChoice: SaveSettings.MetadataChoice {
        SaveSettings.MetadataChoice(rawValue: metadata) ?? .noLocation
    }

    var socialCanvas: SocialCanvasPreset {
        SocialCanvasPreset(rawValue: canvas) ?? .none
    }

    /// JPEG cannot be 16-bit, whatever the menu holds.
    var effectiveDepth: Int {
        if outputFormat == .jpeg { return 8 }
        if let bitDepth { return bitDepth == 16 ? 16 : 8 }
        return outputFormat == .tiff ? 16 : 8
    }

    /// ProPhoto RGB needs 16 bits; SaveSettings substitutes Adobe RGB at 8.
    var effectiveColorSpace: Int {
        SaveSettings.effectiveSpace(colorSpace, bitDepth: effectiveDepth)
    }

    var saveSettings: SaveSettings {
        SaveSettings(bitDepth: effectiveDepth,
                     colorSpace: effectiveColorSpace,
                     jpegQuality: min(max(quality, SaveSettings.qualityRange.lowerBound),
                                      SaveSettings.qualityRange.upperBound),
                     metadata: metadataChoice)
    }

    func sizeChoice(for output: CGSize, batch: Bool) -> ExportSizeChoice {
        ExportSizeChoice.choice(id: sizeID, in: ExportSizeChoice.options(for: output, batch: batch))
    }

    func size(for output: CGSize, batch: Bool = false) -> ExportSize {
        sizeChoice(for: output, batch: batch).size(for: output)
    }

    static var defaults: ExportPreferences {
        let saved = lastExport
        var value = saved ?? ExportPreferences()
        value.format = OutputFormat.last.rawValue
        value.quality = SaveSettings.lastQuality
        value.metadata = SaveSettings.lastMetadata.rawValue
        return value
    }

    static var lastExport: ExportPreferences? {
        get {
            guard let data = UserDefaults.standard.data(forKey: "exportPreferences.v2") else { return nil }
            return try? JSONDecoder().decode(ExportPreferences.self, from: data)
        }
        set {
            if let newValue, let data = try? JSONEncoder().encode(newValue) {
                UserDefaults.standard.set(data, forKey: "exportPreferences.v2")
            } else {
                UserDefaults.standard.removeObject(forKey: "exportPreferences.v2")
            }
        }
    }

    func remember() {
        OutputFormat.last = outputFormat
        SaveSettings.lastQuality = quality
        SaveSettings.lastMetadata = metadataChoice
        Self.lastExport = self
    }
}

/// What the sheet exports: one open photograph, or the photographs chosen in
/// the Library or grid.
struct ExportSheetRequest {
    let targets: [URL]
    let single: Bool
    let outputSize: CGSize
    let suggestedName: String
    /// The open photograph's border, which the card starts from.
    var border = BorderSettings()
    /// The crop, turn and frame the card previews for a single export.
    var preview: ExportPreviewSource?
    /// Fresh per presentation: the presenter reuses its hosting view, and
    /// SwiftUI state must not carry a previous photo into this card.
    let identity = UUID()

    var count: Int { targets.count }
    var title: String { single ? "Export Image" : "Export \(count) Photo\(count == 1 ? "" : "s")" }
    var exportTitle: String {
        single ? "Export" : "Export \(count) Photo\(count == 1 ? "" : "s")"
    }
}


/// The export card, presented over the workspace like an alert.
@MainActor
struct ExportSheet: View {
    let request: ExportSheetRequest
    /// The card's frame settings go with the export; nil for a batch, which
    /// keeps each photograph's own frame.
    let commit: (ExportPreferences, BorderSettings?) -> Void
    let close: () -> Void

    @State private var preference: ExportPreferences
    @State private var last = ExportPreferences.lastExport
    @State private var border: BorderSettings
    /// The 35mm strip the preview needs when the card chooses that style.
    @State private var strip: FilmStrip?

    init(request: ExportSheetRequest, commit: @escaping (ExportPreferences, BorderSettings?) -> Void,
         close: @escaping () -> Void) {
        self.request = request
        self.commit = commit
        self.close = close
        _preference = State(initialValue: .defaults)
        _border = State(initialValue: request.border)
    }

    private var sizes: [ExportSizeChoice] {
        ExportSizeChoice.options(for: request.outputSize, batch: !request.single)
    }

    private var selectedSize: ExportSizeChoice {
        ExportSizeChoice.choice(id: preference.sizeID, in: sizes)
    }

    private var socialCanvas: SocialCanvasPreset { preference.socialCanvas }

    /// Whether the export gets a frame. The toggle owns both border flags,
    /// so the photograph's preview-only border starts out included here only
    /// when it was already meant for export.
    private var frameOn: Bool {
        request.single && border.exported(for: request.outputSize) != nil
    }

    private var frameExport: Binding<Bool> {
        Binding(get: { frameOn }, set: { on in
            border.enabled = on
            border.export = on
        })
    }

    private var sizedPixels: CGSize {
        request.single ? selectedSize.pixels(for: request.outputSize) : request.outputSize
    }

    private var delivered: CGSize {
        delivered(frameOn ? border : nil)
    }

    /// What the file measures: the chosen size, then the frame, Instagram's
    /// extension and the posting canvas, in the exporter's order.
    private func delivered(_ border: BorderSettings?) -> CGSize {
        guard request.single else { return request.outputSize }
        let sized = sizedPixels
        guard let border = border?.exported(for: request.outputSize) else {
            return socialCanvas == .none ? sized : socialCanvas.canvasSize(for: sized)
        }
        let canvas = border.canvas(for: sized, strip: strip)
        let extended = border.instagram ? border.instagramCanvas(for: canvas) : canvas
        return socialCanvas == .none ? extended : socialCanvas.canvasSize(for: extended)
    }

    private var formatBits: String { "\(preference.effectiveDepth)-bit" }

    private var formatDetail: String {
        "\(SaveSettings.colorSpaces[preference.effectiveColorSpace]) · \(formatBits)"
    }

    private var supportsQuality: Bool {
        preference.outputFormat == .jpeg
    }

    /// Render the preview through the selected export gamut, so sRGB clipping
    /// and P3/Adobe width are visible before writing.
    private var previewColorSpace: CGColorSpace? {
        switch preference.effectiveColorSpace {
        case 0: CGColorSpace(name: CGColorSpace.sRGB)
        case 1: CGColorSpace(name: CGColorSpace.displayP3)
        case 2: CGColorSpace(name: CGColorSpace.adobeRGB1998)
        default: nil
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            HStack(alignment: .top, spacing: 22) {
                VStack(alignment: .leading, spacing: 0) {
                    ScrollView {
                        settings
                            .padding(.top, 2)
                    }
                    .scrollIndicators(.never)
                    .frame(maxHeight: 470)
                    actions
                }
                .frame(width: 396, alignment: .leading)
                if request.single {
                    ExportPreviewPane(
                        source: request.preview,
                        border: border,
                        canvas: socialCanvas,
                        frameOn: frameOn,
                        sizedPixels: sizedPixels,
                        strip: strip,
                        framedPixels: delivered(frameOn ? border : nil),
                        plainPixels: delivered(nil),
                        colorSpace: previewColorSpace
                    )
                    .frame(width: 372)
                    .padding(.top, 4)
                }
            }
            .padding(.top, 10)
        }
        .padding(24)
        .frame(width: request.single ? 864 : 480, alignment: .leading)
        .task(id: border.style) { loadStrip() }
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.panel))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Theme.cardLine, lineWidth: 1))
        .shadow(color: .black.opacity(0.35 * Theme.shadowStrength), radius: 32, y: 14)
        .onExitCommand(perform: close)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(request.title)
    }

    private var header: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(request.title)
                .font(Theme.text(21, weight: 700))
                .foregroundStyle(Theme.paper)
                .accessibilityAddTraits(.isHeader)
            Text(summary)
                .font(Theme.ui(11))
                .foregroundStyle(Theme.dim)
                .monospacedDigit()
        }
    }

    @ViewBuilder
    private var settings: some View {
        VStack(alignment: .leading, spacing: 0) {
            lastSettings
            formatRow
            colorRow
            depthRow
            sizeRow
            if supportsQuality { qualityRow }
            metadataRow
            canvasPicker
            socialDetail
            if request.single { frameSection }
            ExportDetail(request.single
                         ? "Exports the finished image with the current crop, border and adjustments."
                         : "Exports every photo with its own film, crop, border and adjustments into one folder.")
        }
    }

    @ViewBuilder
    private var lastSettings: some View {
        if let last, last != preference {
            Button("Use Last Export Settings") { preference = last }
                .buttonStyle(ExportPillStyle())
                .padding(.top, 12)
        }
    }

    private var formatRow: some View {
        ExportSelectRow(title: "Format") {
            exportMenu(title: formatTitle(preference.outputFormat)) {
                ForEach([OutputFormat.png, .tiff, .jpeg], id: \.self) { format in
                    choice(formatTitle(format), selected: preference.format == format.rawValue) {
                        preference.format = format.rawValue
                        preference.bitDepth = nil
                        if format == .jpeg, preference.colorSpace == SaveSettings.prophoto {
                            preference.colorSpace = SaveSettings.prophotoFallback
                        }
                    }
                }
            }
        }
    }

    private var colorRow: some View {
        ExportSelectRow(title: "Colour") {
            exportMenu(title: SaveSettings.colorSpaces[preference.effectiveColorSpace]) {
                ForEach(Array(SaveSettings.colorSpaces.enumerated()), id: \.offset) { index, space in
                    choice(space, detail: index == SaveSettings.prophoto ? "16-bit" : nil,
                           selected: preference.effectiveColorSpace == index) {
                        preference.colorSpace = index
                        if index == SaveSettings.prophoto {
                            if preference.outputFormat == .jpeg {
                                preference.colorSpace = SaveSettings.prophotoFallback
                            } else {
                                preference.bitDepth = 16
                            }
                        }
                    }
                }
            }
        }
    }

    private var depthRow: some View {
        ExportSelectRow(title: "Depth") {
            if preference.outputFormat == .jpeg {
                Text("8-bit · JPEG")
                    .font(Theme.ui(13))
                    .foregroundStyle(Theme.dim)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 9)
            } else {
                exportMenu(title: "\(preference.effectiveDepth)-bit") {
                    ForEach([8, 16], id: \.self) { depth in
                        choice("\(depth)-bit", selected: preference.effectiveDepth == depth) {
                            preference.bitDepth = depth
                            if depth == 8, preference.colorSpace == SaveSettings.prophoto {
                                preference.colorSpace = SaveSettings.prophotoFallback
                            }
                        }
                    }
                }
            }
        }
    }

    private var sizeRow: some View {
        ExportSelectRow(title: "Size") {
            exportMenu(title: selectedSize.title) {
                ForEach(sizes) { size in
                    choice(size.title, detail: size.detail, selected: preference.sizeID == size.id) {
                        preference.sizeID = size.id
                    }
                }
            }
        }
    }

    private var qualityRow: some View {
        HStack(spacing: 12) {
            Text("Quality")
                .font(Theme.ui(13))
                .foregroundStyle(Theme.label)
                .frame(width: 82, alignment: .leading)
            Slider(value: Binding(get: { Double(preference.quality) },
                                  set: { preference.quality = Int($0.rounded()) }),
                   in: 1 ... 100, step: 1)
                .tint(Theme.accent)
                .accessibilityLabel("JPEG quality")
            Text("\(preference.quality)")
                .font(Theme.text(13))
                .foregroundStyle(Theme.paper)
                .frame(width: 30, alignment: .trailing)
        }
        .frame(height: 38)
    }

    private var metadataRow: some View {
        ExportSelectRow(title: "Metadata") {
            exportMenu(title: metadataTitle(preference.metadataChoice)) {
                ForEach(SaveSettings.MetadataChoice.allCases, id: \.rawValue) { metadata in
                    choice(metadataTitle(metadata), selected: preference.metadata == metadata.rawValue) {
                        preference.metadata = metadata.rawValue
                    }
                }
            }
        }
    }

    private var canvasPicker: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text("Canvas")
                .font(Theme.ui(13))
                .foregroundStyle(Theme.label)
            HStack(spacing: 7) {
                ForEach(SocialCanvasPreset.allCases) { preset in
                    SocialCanvasButton(preset: preset, selected: socialCanvas == preset) {
                        preference.canvas = preset.rawValue
                    }
                }
            }
        }
        .padding(.top, 10)
    }

    @ViewBuilder
    private var socialDetail: some View {
        if let detail = socialCanvas.detail {
            ExportDetail(detail + " The photograph is fitted whole, never cropped.")
        }
    }

    /// The frame the file gets. These choices belong to this export; the
    /// inspector's border stays the photograph's saved one.
    @ViewBuilder
    private var frameSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            Rectangle().fill(Theme.cardLine).frame(height: 1).padding(.top, 12)
            Toggle(isOn: frameExport) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Frame").font(Theme.ui(13)).foregroundStyle(Theme.label)
                    Text("This export only. The photograph's saved border is unchanged.")
                        .font(Theme.ui(10)).foregroundStyle(Theme.dim)
                }
            }
            .toggleStyle(.switch)
            .tint(Theme.accent)
            let photo = request.outputSize == .zero ? nil : request.outputSize
            BorderStylePicker(selection: $border.style, photo: photo,
                              colors: (border.color, border.lineColor))
                .inkDisabled(!frameOn)
            if frameOn {
                frameControls
                Toggle("Extend to 3:4 for Instagram", isOn: $border.instagram)
                    .font(Theme.ui(12))
                    .toggleStyle(.switch)
                    .tint(Theme.accent)
                    .foregroundStyle(Theme.label)
            }
        }
    }

    /// The chosen style's width and colours, as the inspector offers them.
    @ViewBuilder
    private var frameControls: some View {
        switch border.style {
        case .solid, .keyline:
            framePercent("Width", \.width)
            if border.style == .keyline {
                framePercent("Line", \.line, range: 0.05 ... 2, step: 0.05)
            }
            frameColor("Colour", \.color)
            if border.style == .keyline {
                frameColor("Line colour", \.lineColor)
            }
        case .film:
            framePercent("Width", \.filmWidth)
        case .film35:
            ExportDetail("A 35mm negative strip, in the photograph's 3:2 or 3:4 frame.")
        }
    }

    private func framePercent(_ title: String, _ key: WritableKeyPath<BorderSettings, Double>,
                              range: ClosedRange<Double> = 0 ... 15, step: Double = 0.1) -> some View {
        HStack(spacing: 10) {
            Text(title)
                .font(Theme.ui(12)).foregroundStyle(Theme.label)
                .frame(width: 64, alignment: .leading)
            Slider(value: Binding(get: { border[keyPath: key] * 100 },
                                  set: { border[keyPath: key] = $0 / 100 }),
                   in: range, step: step)
                .tint(Theme.accent)
            Text(String(format: "%.1f%%", border[keyPath: key] * 100))
                .font(Theme.ui(10)).foregroundStyle(Theme.dim).monospacedDigit()
                .frame(width: 40, alignment: .trailing)
        }
        .frame(height: 30)
        .accessibilityElement(children: .combine)
    }

    private func frameColor(_ title: String, _ key: WritableKeyPath<BorderSettings, BorderColor>) -> some View {
        ColorPicker(title, selection: Binding(
            get: { Color(cgColor: border[keyPath: key].cgColor) },
            set: { border[keyPath: key] = BorderColor(NSColor($0).cgColor) }
        ), supportsOpacity: false)
            .font(Theme.ui(12))
            .foregroundStyle(Theme.label)
            .frame(height: 30)
    }

    /// The strip the 35mm preview draws on, or nil when another style or
    /// frame is chosen. Only 35mm reads it.
    private func loadStrip() {
        guard request.single, border.style == .film35, let source = request.preview,
              let data = source.data,
              let format = FilmFormat(source.crop.size(of: source.size)) else {
            strip = nil
            return
        }
        strip = FilmStrip.load(data: data, film: source.film, format: format)
    }

    private var actions: some View {
        HStack(spacing: 8) {
            Spacer(minLength: 0)
            Button("Cancel", action: close)
                .buttonStyle(ExportPillStyle())
                .keyboardShortcut(.cancelAction)
            Button(request.exportTitle) {
                preference.remember()
                commit(preference, request.single ? border : nil)
            }
            .buttonStyle(ExportPillStyle(accent: true))
            .keyboardShortcut(.defaultAction)
            .disabled(request.targets.isEmpty)
        }
        .padding(.top, 20)
    }

    private var summary: String {
        if request.single {
            "\(Int(delivered.width)) × \(Int(delivered.height)) pixels · \(formatDetail)"
        } else {
            "\(request.count) photo\(request.count == 1 ? "" : "s") · \(formatDetail)"
        }
    }

    private func formatTitle(_ format: OutputFormat) -> String {
        switch format {
        case .png: "PNG"
        case .tiff: "TIFF"
        case .jpeg: "JPEG"
        }
    }

    private func metadataTitle(_ choice: SaveSettings.MetadataChoice) -> String {
        switch choice {
        case .preserve: "Include Location"
        case .noLocation: "Capture Details"
        case .strip: "No Metadata"
        }
    }

    private func exportMenu<Content: View>(title: String, @ViewBuilder content: () -> Content) -> some View {
        Menu(content: content) {
            ExportMenuLabel(title: title)
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
    }

    @ViewBuilder
    private func choice(_ title: String, detail: String? = nil, selected: Bool,
                        action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack {
                Text(title)
                if let detail, !detail.isEmpty {
                    Spacer()
                    Text(detail).foregroundStyle(Theme.dim)
                }
                if selected {
                    Image(systemName: "checkmark")
                }
            }
        }
    }
}

private struct ExportSelectRow<Control: View>: View {
    let title: String
    @ViewBuilder let control: Control

    var body: some View {
        HStack(spacing: 12) {
            Text(title)
                .font(Theme.ui(13))
                .foregroundStyle(Theme.label)
                .frame(width: 82, alignment: .leading)
            control
                .frame(maxWidth: 260)
        }
        .frame(height: 38)
    }
}

private struct ExportMenuLabel: View {
    let title: String

    var body: some View {
        HStack(spacing: 6) {
            Text(title)
                .font(Theme.ui(13))
                .foregroundStyle(Theme.paper)
                .lineLimit(1)
            Spacer(minLength: 0)
            Image(systemName: "chevron.down")
                .font(.system(size: 8, weight: .semibold))
                .foregroundStyle(Theme.dim)
        }
        .padding(.horizontal, 9)
        .frame(width: 260, height: 28)
        .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Theme.card))
        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Theme.cardLine, lineWidth: 1))
        .contentShape(Rectangle())
    }
}

private struct ExportDetail: View {
    let text: String
    init(_ text: String) { self.text = text }

    var body: some View {
        Text(text)
            .font(Theme.ui(11.5))
            .foregroundStyle(Theme.dim)
            .lineSpacing(3)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.top, 9)
    }
}

private struct SocialCanvasButton: View {
    let preset: SocialCanvasPreset
    let selected: Bool
    let action: () -> Void
    @State private var hovered = false

    var body: some View {
        Button(action: action) {
            VStack(spacing: 4) {
                ZStack {
                    RoundedRectangle(cornerRadius: 2)
                        .fill(Theme.dim.opacity(0.22))
                    RoundedRectangle(cornerRadius: 2)
                        .strokeBorder(selected ? Theme.accent : hovered ? Theme.label : Theme.track,
                                      lineWidth: selected ? 1.4 : 1)
                    if let aspect = preset.aspect {
                        let ratio = aspect.width / aspect.height
                        RoundedRectangle(cornerRadius: 1)
                            .fill(Theme.paper.opacity(0.8))
                            .frame(width: ratio >= 1 ? 25 : 25 * ratio,
                                   height: ratio >= 1 ? 25 / ratio : 25)
                    } else {
                        Image(systemName: "slash")
                            .font(.system(size: 12))
                            .foregroundStyle(Theme.dim)
                    }
                }
                .frame(width: 43, height: 35)
                Text(preset.title)
                    .font(Theme.ui(10.5, weight: selected ? .semibold : .regular))
                    .foregroundStyle(selected ? Theme.paper : Theme.dim)
                    .lineLimit(1)
                if let shape = preset.shape {
                    Text(shape).font(Theme.text(8.5)).foregroundStyle(Theme.dim.opacity(0.75))
                } else {
                    Text(" ").font(Theme.text(8.5))
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 5)
            .background(RoundedRectangle(cornerRadius: 7).fill(hovered ? Theme.card : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovered = $0 }
        .accessibilityLabel(preset.shape.map { "\(preset.title) \($0) canvas" } ?? "No social canvas")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

private struct ExportPillStyle: ButtonStyle {
    var accent = false
    func makeBody(configuration: Configuration) -> some View {
        Pill(configuration: configuration, accent: accent)
    }

    private struct Pill: View {
        let configuration: Configuration
        let accent: Bool
        @Environment(\.isEnabled) private var enabled
        @State private var hovered = false

        var body: some View {
            configuration.label
                .font(Theme.ui(13, weight: .medium))
                .foregroundStyle(accent ? Theme.onAccent : Theme.paper)
                .padding(.horizontal, 15)
                .frame(height: 30)
                .background(Capsule().fill(accent ? Theme.accent : Theme.card))
                .overlay(Capsule().strokeBorder(accent ? .clear : Theme.cardLine, lineWidth: 1))
                .brightness(configuration.isPressed ? -0.08 : hovered ? 0.03 : 0)
                .opacity(enabled ? 1 : Theme.disabledOpacity)
                .contentShape(Capsule())
                .onHover { hovered = $0 && enabled }
        }
    }
}

/// Shows the export card over the workspace, the way an alert hangs beneath
/// the title bar. It takes the window's keys while it is up and restores the
/// previous focus when it closes.
@MainActor
final class ExportSheetPresenter {
    private let model: EditorModel
    private weak var window: NSWindow?
    private let root: NSView
    private var cover: AlertCover?
    private var host: NSHostingView<AnyView>?
    private weak var returnFocus: NSResponder?
    private var request: ExportSheetRequest?

    init(model: EditorModel, window: NSWindow, root: NSView) {
        self.model = model
        self.window = window
        self.root = root
    }

    var isShown: Bool { cover?.superview != nil }

    func show(_ request: ExportSheetRequest) {
        guard let window else { return }
        self.request = request
        let cover = cover ?? {
            let cover = AlertCover(frame: root.bounds)
            cover.autoresizingMask = [.width, .height]
            cover.clipsToBounds = true
            self.cover = cover
            return cover
        }()
        if cover.superview == nil {
            cover.frame = root.bounds
            root.addSubview(cover, positioned: .above, relativeTo: nil)
            returnFocus = window.firstResponder
        }
        cover.dim.frame = cover.bounds
        cover.dim.autoresizingMask = [.width, .height]
        let view = AnyView(ExportSheet(
            request: request,
            commit: { [weak self] preference, border in
                guard let self else { return }
                let request = self.request
                self.close()
                guard let request else { return }
                self.model.exportFromSheet(request, preferences: preference, border: border)
            },
            close: { [weak self] in self?.close() }
        ).id(request.identity).padding(24))
        let host = host ?? NSHostingView(rootView: view)
        host.rootView = view
        self.host = host
        if host.superview !== cover {
            cover.addSubview(host)
        }
        let size = host.fittingSize
        let width = min(size.width, max(320, cover.bounds.width - 20))
        let height = min(size.height, max(320, cover.bounds.height - 28))
        host.frame = NSRect(x: ((cover.bounds.width - width) / 2).rounded(),
                            y: ((cover.bounds.height - height) / 2).rounded(),
                            width: width, height: height)
        host.autoresizingMask = [.minXMargin, .maxXMargin, .minYMargin, .maxYMargin]
        host.setAccessibilityLabel(request.title)
        window.standardWindowButton(.closeButton)?.isEnabled = false
        window.makeFirstResponder(host)
        cover.dim.alphaValue = 1
    }

    func close() {
        guard let cover, cover.superview != nil else { return }
        window?.standardWindowButton(.closeButton)?.isEnabled = true
        if let window, let returnFocus, (returnFocus as? NSView)?.window === window {
            window.makeFirstResponder(returnFocus)
        }
        cover.removeFromSuperview()
        request = nil
    }
}

/// Writes the engine's finished image onto the posting canvas without
/// touching its pixels. ImageIO carries the source metadata across; the
/// composite stays in the encoder's colour space and bit depth.
enum SocialCanvasComposer {
    static func compose(source: URL, destination: URL, preset: SocialCanvasPreset,
                        jpegQuality: Int) throws {
        guard preset != .none else {
            try FileManager.default.copyItem(at: source, to: destination)
            return
        }
        guard let imageSource = CGImageSourceCreateWithURL(source as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(imageSource, 0, nil),
              let type = CGImageSourceGetType(imageSource) else {
            throw EngineError(message: "Could not read the finished export for its social canvas.")
        }
        let photo = CGSize(width: image.width, height: image.height)
        let canvas = preset.canvasSize(for: photo)
        let rect = preset.imageRect(for: photo)
        let colorSpace = image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!
        let context = CIContext(options: [.workingColorSpace: colorSpace,
                                          .outputColorSpace: colorSpace,
                                          .cacheIntermediates: false])
        let white = CIImage(color: CIColor(red: 1, green: 1, blue: 1, alpha: 1))
            .cropped(to: CGRect(origin: .zero, size: canvas))
        let placed = CIImage(cgImage: image)
            .transformed(by: CGAffineTransform(translationX: rect.minX, y: rect.minY))
        let composite = placed.composited(over: white)
        let format: CIFormat = image.bitsPerComponent > 8 ? .RGBA16 : .RGBA8
        guard let rendered = context.createCGImage(composite, from: CGRect(origin: .zero, size: canvas),
                                                   format: format, colorSpace: colorSpace) else {
            throw EngineError(message: "Could not fit the photograph onto its social canvas.")
        }
        var properties = (CGImageSourceCopyPropertiesAtIndex(imageSource, 0, nil) as? [CFString: Any]) ?? [:]
        properties[kCGImagePropertyOrientation] = 1
        properties[kCGImageDestinationLossyCompressionQuality] = Double(jpegQuality) / 100
        guard let destinationSource = CGImageDestinationCreateWithURL(
            destination as CFURL, type, 1, nil
        ) else {
            throw EngineError(message: "Could not prepare the social canvas file.")
        }
        CGImageDestinationAddImage(destinationSource, rendered, properties as CFDictionary)
        guard CGImageDestinationFinalize(destinationSource) else {
            throw EngineError(message: "Could not write the social canvas file.")
        }
    }
}

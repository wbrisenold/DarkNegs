import AppKit
import CoreText
import os
import SwiftUI

/// The Negs studio design tokens. Keep the chrome neutral around the image;
/// use the warm Omarchy accent for navigation and selection, never image data.
enum Theme {
    // MARK: Colour, sRGB

    /// The chosen theme's palette.
    static var palette: Palette {
        ThemeStore.shared.palette
    }

    /// Darkroom's fixed 0xRRGGBB tokens: the viewer sheet's reference, the
    /// contrast tests and the palette seed. Live chrome reads `palette`.
    enum Hex {
        /// The sheet the photograph lies on (canvas, grid).
        static let bg: UInt32 = 0x060607
        static let panel: UInt32 = 0x111113
        /// Raised surface for inspector cards and selected rows.
        static let card: UInt32 = 0x19191C
        static let cardLine: UInt32 = 0x2A2A2F
        static let film: UInt32 = 0x040405
        static let line: UInt32 = 0x222226
        static let track: UInt32 = 0x3B3B42
        static let dim: UInt32 = 0x8B8B92
        static let label: UInt32 = 0xBEBEC3
        static let paper: UInt32 = 0xF2F2F2
        /// Omarchy / Gruvbox inspired amber over AfterFrame black.
        static let accent: UInt32 = 0xD79921
        static let warn: UInt32 = 0xEF7265
        /// Selection ring stays white, like AfterFrame; amber is action only.
        static let select: UInt32 = 0xEDEDEF
        static let onAccent: UInt32 = 0x17130A
        static let blank: UInt32 = 0x141416
    }

    // The live tokens follow the chosen palette. Theme.Hex stays the
    // Darkroom reference for the viewer sheet, tests and palette seeds.
    static var bg: Color { palette.colors.bg }
    static var panel: Color { palette.colors.panel }
    static var film: Color { palette.colors.film }
    static var card: Color { color(cardHex) }
    static var cardLine: Color { palette.colors.line }
    static var line: Color { palette.colors.line }
    static var track: Color { palette.colors.track }
    static var dim: Color { palette.colors.dim }
    static var label: Color { palette.colors.label }
    static var paper: Color { palette.colors.paper }
    static var accent: Color { palette.colors.accent }
    static var warn: Color { palette.colors.warn }
    static var onAccent: Color { palette.colors.onFill }
    static var blank: Color { palette.colors.blank }
    static var select: Color { color(selectHex) }

    /// A raised surface: a touch of paper over the panel on dark themes,
    /// the sheet itself on light ones.
    private static var cardHex: UInt32 {
        palette.dark ? blend(palette.hex.panel, palette.hex.paper, 0.04) : palette.hex.bg
    }

    /// White ring on dark, amber on light.
    private static var selectHex: UInt32 {
        palette.dark ? palette.hex.paper : palette.hex.accent
    }

    private static func blend(_ a: UInt32, _ b: UInt32, _ amount: Double) -> UInt32 {
        let (ar, ag, ab) = components(a), (br, bg, bb) = components(b)
        func channel(_ x: Double, _ y: Double) -> UInt32 {
            UInt32((x + (y - x) * amount) * 255 + 0.5)
        }
        return channel(ar, br) << 16 | channel(ag, bg) << 8 | channel(ab, bb)
    }

    /// The same tokens for AppKit and Core Animation. Colours set once on a
    /// view or layer must be set again on `Theme.didChange`.
    enum NS {
        static var bg: NSColor { nsColor(palette.hex.bg) }
        static var panel: NSColor { nsColor(palette.hex.panel) }
        static var film: NSColor { nsColor(palette.hex.film) }
        static var card: NSColor { nsColor(cardHex) }
        static var cardLine: NSColor { nsColor(palette.hex.line) }
        static var line: NSColor { nsColor(palette.hex.line) }
        static var track: NSColor { nsColor(palette.hex.track) }
        static var dim: NSColor { nsColor(palette.hex.dim) }
        static var label: NSColor { nsColor(palette.hex.label) }
        static var paper: NSColor { nsColor(palette.hex.paper) }
        static var accent: NSColor { nsColor(palette.hex.accent) }
        static var warn: NSColor { nsColor(palette.hex.warn) }
        static var onAccent: NSColor { nsColor(palette.hex.onFill) }
        static var blank: NSColor { nsColor(palette.hex.blank) }
        static var select: NSColor { nsColor(selectHex) }
    }

    /// The inks on the film (the strip, the tray, the leader). The same as
    /// the theme's, except in Contact sheet, where the film stays black.
    enum Film {
        static var paper: Color {
            palette.filmColors.paper
        }

        static var label: Color {
            palette.filmColors.label
        }

        static var dim: Color {
            palette.filmColors.dim
        }

        static var track: Color {
            palette.filmColors.track
        }

        static var line: Color {
            palette.filmColors.line
        }

        static var accent: Color {
            palette.filmColors.accent
        }

        static var blank: Color {
            palette.filmColors.blank
        }

        static var nsPaper: NSColor {
            palette.filmNS.paper
        }

        static var nsDim: NSColor {
            palette.filmNS.dim
        }
    }

    /// The appearance for menus, pop-overs and panels AppKit draws itself.
    static var appearance: NSAppearance? {
        NSAppearance(named: palette.dark ? .darkAqua : .aqua)
    }

    /// The same for SwiftUI.
    static var colorScheme: ColorScheme {
        palette.dark ? .dark : .light
    }

    /// Posted on the main thread after the theme changes, for AppKit views
    /// and layers that set their colours once.
    static let didChange = Notification.Name("NegsThemeDidChange")

    /// Text selection: the pencil at 0.32, never system blue (§4.9).
    static var selection: Color {
        accent.opacity(0.32)
    }

    /// Outside the crop box the photograph darkens with this (§4.10).
    static let cropShade = Color(.sRGB, red: 8 / 255, green: 7 / 255, blue: 6 / 255, opacity: 0.6)
    /// Disabled controls fade to this opacity (§2.1: 0.35–0.38).
    static let disabledOpacity = 0.36
    /// Strip frames other than the current one (§4.4).
    static let stripDim = 0.42

    static func color(_ hex: UInt32, opacity: Double = 1) -> Color {
        let (r, g, b) = components(hex)
        return Color(.sRGB, red: r, green: g, blue: b, opacity: opacity)
    }

    static func nsColor(_ hex: UInt32, alpha: CGFloat = 1) -> NSColor {
        let (r, g, b) = components(hex)
        return NSColor(srgbRed: r, green: g, blue: b, alpha: alpha)
    }

    static func components(_ hex: UInt32) -> (Double, Double, Double) {
        (Double((hex >> 16) & 0xFF) / 255, Double((hex >> 8) & 0xFF) / 255, Double(hex & 0xFF) / 255)
    }

    /// The WCAG 2 contrast ratio between two sRGB colours, 1…21.
    static func contrast(_ a: UInt32, _ b: UInt32) -> Double {
        let (hi, lo) = (max(luminance(a), luminance(b)), min(luminance(a), luminance(b)))
        return (hi + 0.05) / (lo + 0.05)
    }

    /// The WCAG 2 relative luminance of an sRGB colour, 0…1.
    static func luminance(_ hex: UInt32) -> Double {
        let (r, g, b) = components(hex)
        func linear(_ c: Double) -> Double {
            c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    // MARK: Layout, points

    enum Size {
        static let titleBar: CGFloat = 44
        static let inspector: CGFloat = 404
        static let inspectorSmallest: CGFloat = 340
        static let gutter: CGFloat = 22
        /// The pane's left and right inset, where a pane header or tab row
        /// starts; rows inside it add their own `gutter`.
        static let paneInset: CGFloat = 14
        static let row: CGFloat = 29
        /// Fitted to the longest slider label (“Developer exhaustion”, 122 pt)
        /// and the widest value in bold, so the track gets the rest (round 26);
        /// `InspectorLayoutTests` checks every slider still fits.
        static let sliderLabel: CGFloat = 96
        static let valueWidth: CGFloat = 40
        static let strip: CGFloat = 132
        static let stripTopPadding: CGFloat = 6
        static let stripRebate: CGFloat = 12
        static let stripGap: CGFloat = 4
        /// The develop workspace's thumbnail and stock rail.
        static let photoRail: CGFloat = 196
        static let photoRailThumbnail: CGFloat = 168
        static let statusLine: CGFloat = 28
        static let tray: CGFloat = strip + statusLine
        static let gridGap: CGFloat = 6
        static let gridThumbnail: CGFloat = 176
        /// Space round the photograph: the caption above, two label rows below, always.
        static let stageHorizontal: CGFloat = 48
        static let stageTop: CGFloat = 54
        static let stageBottom: CGFloat = 68
        static let smallestWindow = CGSize(width: 980, height: 560)
        static let sectionHead: CGFloat = 34
        static let tabRow: CGFloat = 50
        static let paneHeader: CGFloat = 42
        static let moduleRow: CGFloat = 37
        /// The keyboard focus box: 1.5 pt `paper`, 5 pt outside, radius 3 (§4.13).
        static let focusOutset: CGFloat = 5
        static let focusLine: CGFloat = 1.5
        static let focusRadius: CGFloat = 3
    }

    // MARK: Type

    /// JetBrains Mono supplies the compact, deliberate Omarchy typography.
    static func text(_ size: CGFloat, weight: CGFloat = 400, italic: Bool = false) -> Font {
        ensureJetBrainsMonoRegistered()
        let name = italic ? "JetBrainsMono-Italic" : "JetBrainsMono-Regular"
        return Font.custom(name, size: size, relativeTo: .body).weight(swiftWeight(weight)).monospacedDigit()
    }

    /// The same system face as a Core Text font, for AppKit controls.
    static func textFont(_ size: CGFloat, weight: CGFloat = 400, italic: Bool = false) -> CTFont {
        let key = FontKey(size: size, weight: weight, italic: italic)
        if let font = fontCache.withLock({ $0[key] }) {
            return font
        }
        ensureJetBrainsMonoRegistered()
        let name = italic ? "JetBrainsMono-Italic" : "JetBrainsMono-Regular"
        let font = NSFont(name: name, size: size) ?? NSFont.monospacedSystemFont(ofSize: size, weight: nsWeight(weight))
        let result = font as CTFont
        fontCache.withLock { $0[key] = result }
        return result
    }

    /// Compatibility for stored tests and older call sites during migration.
    static func serif(_ size: CGFloat, weight: CGFloat = 400, italic: Bool = false) -> Font {
        text(size, weight: weight, italic: italic)
    }

    static func serifFont(_ size: CGFloat, weight: CGFloat = 400, italic: Bool = false) -> CTFont {
        textFont(size, weight: weight, italic: italic)
    }

    /// Compact technical values such as dimensions, paths and render timings.
    static func metadata(_ size: CGFloat, weight: Font.Weight = .regular) -> Font {
        ensureJetBrainsMonoRegistered()
        return Font.custom("JetBrainsMono-Regular", size: size, relativeTo: .body).weight(weight).monospacedDigit()
    }

    private static func swiftWeight(_ value: CGFloat) -> Font.Weight {
        value >= 700 ? .bold : value >= 600 ? .semibold : value >= 500 ? .medium : .regular
    }

    private static func nsWeight(_ value: CGFloat) -> NSFont.Weight {
        value >= 700 ? .bold : value >= 600 ? .semibold : value >= 500 ? .medium : .regular
    }

    /// Proportional UI copy keeps controls and help readable; section heads
    /// and technical values use JetBrains Mono for the Omarchy character.
    static func ui(_ size: CGFloat, weight: Font.Weight = .regular) -> Font {
        .system(size: size, weight: weight).monospacedDigit()
    }

    private static let jetBrainsMonoRegistration: Void = {
        guard let directory = Fonts.directory() else { return }
        for name in ["JetBrainsMono-Negs.ttf", "JetBrainsMono-Negs-Italic.ttf"] {
            let fontURL = directory.appendingPathComponent(name)
            guard FileManager.default.fileExists(atPath: fontURL.path) else { continue }
            CTFontManagerRegisterFontsForURL(fontURL as CFURL, .process, nil)
        }
    }()

    private static func ensureJetBrainsMonoRegistered() {
        _ = jetBrainsMonoRegistration
    }

    struct FontKey: Hashable { let size: CGFloat, weight: CGFloat, italic: Bool }
    private static let fontCache = OSAllocatedUnfairLock(initialState: [FontKey: CTFont]())

    /// Finding and reading the bundled fonts.
    enum Fonts {
        static let upright = "Newsreader-Negs.ttf", italic = "Newsreader-Negs-Italic.ttf"

        /// The folder holding the fonts: Contents/Resources/Fonts in the app,
        /// else macos/Fonts under SPEKTRAFILM_ROOT or the working directory
        /// (`swift run`), else beside this source file (tests).
        static func directory(environment env: [String: String] = ProcessInfo.processInfo.environment,
                              resourceDir: URL? = Bundle.main.resourceURL,
                              workingDir: URL = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)) -> URL?
        {
            let root = env["SPEKTRAFILM_ROOT"].map { URL(fileURLWithPath: $0) } ?? workingDir
            let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../Fonts")
                .standardizedFileURL
            let candidates = [resourceDir?.appendingPathComponent("Fonts"), root.appendingPathComponent("macos/Fonts"),
                              root.appendingPathComponent("Fonts"), source].compactMap(\.self)
            return candidates.first {
                FileManager.default.fileExists(atPath: $0.appendingPathComponent("JetBrainsMono-Negs.ttf").path)
                    || FileManager.default.fileExists(atPath: $0.appendingPathComponent(upright).path)
            }
        }

        private static let descriptors = OSAllocatedUnfairLock<(upright: CTFontDescriptor, italic: CTFontDescriptor)?>(initialState: nil)
        private static let loading = DispatchGroup()
        private static let started = OSAllocatedUnfairLock(initialState: false)

        /// Starts reading Newsreader on another thread, at launch
        /// (applicationWillFinishLaunching). The fonts are made from the
        /// files' own descriptors, which needs no registration: registering
        /// for the process cost ≈10 ms of the main thread at launch, reading
        /// the descriptors ≈3 ms, and that now happens off it. The first font
        /// asked for waits for it (`make`).
        static func prepare(in directory: URL? = directory()) {
            guard started.withLock({ let was = $0; $0 = true; return !was }) else { return }
            loading.enter()
            DispatchQueue.global(qos: .userInteractive).async {
                load(in: directory)
                loading.leave()
            }
        }

        /// Reads both faces now. Returns whether both were found; without
        /// them the serif falls back to the system's serif (New York).
        @discardableResult
        static func load(in directory: URL? = directory()) -> Bool {
            guard let directory else { return false }
            let found = [upright, italic].compactMap {
                (CTFontManagerCreateFontDescriptorsFromURL(directory.appendingPathComponent($0) as CFURL) as? [CTFontDescriptor])?.first
            }
            guard found.count == 2 else { return false }
            let pair = (upright: found[0], italic: found[1])
            descriptors.withLock { $0 = pair }
            return true
        }

        static var loaded: Bool {
            descriptors.withLock { $0 != nil }
        }

        static func make(_ key: FontKey) -> CTFont {
            // A slow disk never holds a view up for long: past 0.2 s the
            // fallback draws, and later fonts are Newsreader once it's read.
            if started.withLock({ $0 }), !loaded {
                _ = loading.wait(timeout: .now() + 0.2)
            }
            let base = descriptors.withLock { $0.map { key.italic ? $0.italic : $0.upright } }
            guard let base else { return fallback(key) }
            let variation: [NSNumber: NSNumber] = [
                NSNumber(value: axis("wght")): NSNumber(value: Double(min(max(key.weight, 400), 700))),
                NSNumber(value: axis("opsz")): NSNumber(value: Double(min(max(key.size, 6), 72))),
            ]
            let features: [[CFString: Any]] = ["tnum", "lnum"].map { [kCTFontOpenTypeFeatureTag: $0, kCTFontOpenTypeFeatureValue: 1] }
            let descriptor = CTFontDescriptorCreateCopyWithAttributes(base, [
                kCTFontVariationAttribute: variation,
                kCTFontFeatureSettingsAttribute: features,
            ] as CFDictionary)
            return CTFontCreateWithFontDescriptor(descriptor, key.size, nil)
        }

        private static func fallback(_ key: FontKey) -> CTFont {
            let weight: NSFont.Weight = key.weight >= 650 ? .bold : key.weight >= 550 ? .semibold : key.weight >= 450 ? .medium : .regular
            var descriptor = NSFont.systemFont(ofSize: key.size, weight: weight).fontDescriptor
            descriptor = descriptor.withDesign(.serif) ?? descriptor
            if key.italic {
                descriptor = descriptor.withSymbolicTraits(.italic)
            }
            return (NSFont(descriptor: descriptor, size: key.size) ?? .systemFont(ofSize: key.size)) as CTFont
        }

        static func axis(_ tag: String) -> UInt32 {
            tag.utf8.reduce(0) { $0 << 8 | UInt32($1) }
        }
    }

    // MARK: Marks (§2.1)

    /// The pencil stroke's width: 2.1 pt, not scaled with the stroke.
    static let pencilWidth: CGFloat = 2.1
    /// The pencil's height under a word: drawn 5–6 pt tall under the baseline.
    /// The highlighter's width (Light table): r28-light.html's 11 pt band, less its round ends.
    static let highlighterWidth: CGFloat = 8.5
    static let pencilHeight: CGFloat = 6
}

/// The one hand-drawn stroke reused for every underline mark: the SVG path
/// `M1 3.6 C 22 1.2, 47 5.2, 70 2.6 S 93 2.2, 99 3.4` in a 100 × 6 box,
/// stretched to the rect. Stroke it with `Theme.pencilWidth`, round caps,
/// in `accent` (`.pencil()` below).
struct PencilStroke: Shape {
    func path(in rect: CGRect) -> Path {
        Path(Self.cgPath(in: rect))
    }

    /// For `CAShapeLayer`s: the same path, stretched to `rect`.
    static func cgPath(in rect: CGRect, plain: Bool = Theme.palette.plain) -> CGPath {
        if plain {
            let path = CGMutablePath()
            path.move(to: CGPoint(x: rect.minX + 1, y: rect.midY))
            path.addLine(to: CGPoint(x: rect.maxX - 1, y: rect.midY))
            return path
        }
        let sx = rect.width / 100, sy = rect.height / 6
        func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + x * sx, y: rect.minY + y * sy)
        }
        let path = CGMutablePath()
        path.move(to: p(1, 3.6))
        path.addCurve(to: p(70, 2.6), control1: p(22, 1.2), control2: p(47, 5.2))
        // S: the first control point mirrors (47, 5.2) about (70, 2.6).
        path.addCurve(to: p(99, 3.4), control1: p(93, 0), control2: p(93, 2.2))
        return path
    }
}

extension Shape {
    /// The mark under a word: the pencil, 2.1 pt in `accent` (the film's on
    /// the strip and tray), round caps. With no colour given, on a theme with
    /// a highlighter (Light table) it's a yellow swipe behind the lower half
    /// of the word instead, lifted `lift` pt from where the pencil would be.
    @ViewBuilder
    func pencil(_ color: Color? = nil, onFilm: Bool = false, highlighter: Bool? = nil, lift: CGFloat = 5,
                width: CGFloat = Theme.pencilWidth) -> some View
    {
        if color == nil, highlighter ?? Theme.palette.highlighter {
            stroke(Theme.color(Palette.highlighterInk, opacity: Palette.highlighterOpacity),
                   style: StrokeStyle(lineWidth: Theme.highlighterWidth, lineCap: .round, lineJoin: .round))
                .offset(y: -lift)
                .blendMode(.multiply)
        } else {
            stroke(
                color ?? (onFilm ? Theme.Film.accent : Theme.accent),
                style: StrokeStyle(lineWidth: width, lineCap: .round, lineJoin: .round)
            )
        }
    }

    /// A line struck through words (skipped, not printed): always a thin
    /// pencil line, never the highlighter.
    func strike(_ color: Color? = nil) -> some View {
        stroke(color ?? Theme.accent, style: StrokeStyle(lineWidth: Theme.pencilWidth, lineCap: .round, lineJoin: .round))
    }
}

/// A loose ellipse drawn in pencil: a rounded rectangle whose four corners
/// each have their own elliptical radii, as CSS `border-radius` draws them
/// (radii that don't fit are all scaled down together, as CSS does). Draw it
/// 2 pt wide in `accent`, rotated a little (`PencilRing.tilt`).
struct PencilRing: Shape {
    /// Horizontal and vertical radii per corner, clockwise from the top left.
    struct Radii: Equatable {
        var horizontal: (CGFloat, CGFloat, CGFloat, CGFloat)
        var vertical: (CGFloat, CGFloat, CGFloat, CGFloat)
        /// Whether the values are fractions of the width and height (CSS %)
        /// rather than points.
        var relative = false

        static func == (a: Radii, b: Radii) -> Bool {
            a.horizontal == b.horizontal && a.vertical == b.vertical && a.relative == b.relative
        }

        /// Round a picked frame, tile or thumbnail, 6–7 pt outside the
        /// picture: `30 40 28 44 / 34 26 40 28`.
        static let box = Radii(horizontal: (30, 40, 28, 44), vertical: (34, 26, 40, 28))
        /// Round a number: `47% 53% 50% 50% / 56% 44% 58% 42%`.
        static let number = Radii(horizontal: (0.47, 0.53, 0.50, 0.50), vertical: (0.56, 0.44, 0.58, 0.42), relative: true)
    }

    var radii: Radii = .box
    /// A plain rounded rectangle, or an ellipse round a number, drawn
    /// upright (Plain).
    var plain = Theme.palette.plain

    /// The rotation a ring is drawn at: −0.8° round thumbnails, −1° round
    /// tiles; none in Plain.
    static var tilt: Angle {
        tilt(-0.8)
    }

    static func tilt(_ degrees: Double) -> Angle {
        Theme.palette.plain ? .zero : .degrees(degrees)
    }

    static let lineWidth: CGFloat = 2
    /// How far a ring sits outside the picture it rings.
    static let outset = CGSize(width: 7, height: 6)

    func path(in rect: CGRect) -> Path {
        Path(Self.cgPath(in: rect, radii: radii))
    }

    static func cgPath(in rect: CGRect, radii: Radii = .box, plain: Bool = Theme.palette.plain) -> CGPath {
        if plain {
            let r = radii.relative ? min(rect.width, rect.height) / 2 : min(6, rect.width / 2, rect.height / 2)
            return CGPath(roundedRect: rect, cornerWidth: r, cornerHeight: r, transform: nil)
        }
        let (w, h) = (rect.width, rect.height)
        var rx = [radii.horizontal.0, radii.horizontal.1, radii.horizontal.2, radii.horizontal.3]
        var ry = [radii.vertical.0, radii.vertical.1, radii.vertical.2, radii.vertical.3]
        if radii.relative {
            rx = rx.map { $0 * w }
            ry = ry.map { $0 * h }
        }
        // CSS: scale every radius by the smallest side / (sum of its radii).
        let f = min(1, w / (rx[0] + rx[1]), w / (rx[3] + rx[2]), h / (ry[0] + ry[3]), h / (ry[1] + ry[2]))
        rx = rx.map { $0 * f }
        ry = ry.map { $0 * f }
        let path = CGMutablePath()
        // An elliptical quarter: from `start` round the corner, by a cubic
        // with the usual 0.5523 control length.
        let k: CGFloat = 0.5522847
        let (x0, y0, x1, y1) = (rect.minX, rect.minY, rect.maxX, rect.maxY)
        path.move(to: CGPoint(x: x0 + rx[0], y: y0))
        path.addLine(to: CGPoint(x: x1 - rx[1], y: y0))
        path.addCurve(
            to: CGPoint(x: x1, y: y0 + ry[1]),
            control1: CGPoint(x: x1 - rx[1] * (1 - k), y: y0),
            control2: CGPoint(x: x1, y: y0 + ry[1] * (1 - k))
        )
        path.addLine(to: CGPoint(x: x1, y: y1 - ry[2]))
        path.addCurve(
            to: CGPoint(x: x1 - rx[2], y: y1),
            control1: CGPoint(x: x1, y: y1 - ry[2] * (1 - k)),
            control2: CGPoint(x: x1 - rx[2] * (1 - k), y: y1)
        )
        path.addLine(to: CGPoint(x: x0 + rx[3], y: y1))
        path.addCurve(
            to: CGPoint(x: x0, y: y1 - ry[3]),
            control1: CGPoint(x: x0 + rx[3] * (1 - k), y: y1),
            control2: CGPoint(x: x0, y: y1 - ry[3] * (1 - k))
        )
        path.addLine(to: CGPoint(x: x0, y: y0 + ry[0]))
        path.addCurve(
            to: CGPoint(x: x0 + rx[0], y: y0),
            control1: CGPoint(x: x0, y: y0 + ry[0] * (1 - k)),
            control2: CGPoint(x: x0 + rx[0] * (1 - k), y: y0)
        )
        path.closeSubpath()
        return path
    }
}

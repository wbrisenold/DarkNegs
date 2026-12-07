import AppKit
import Observation
import SwiftUI

/// The built-in themes (round 28, design/proposals/IMPLEMENTATION-THEMES.md).
/// One is chosen in Settings › Look; Darkroom, the original dark design, is
/// the default. The theme doesn't follow the system's light or dark mode.
enum AppTheme: String, CaseIterable, Identifiable, Sendable {
    case darkroom, contactSheet, lightTable, daylight, plain, plainDark

    /// The choice in the user defaults.
    static let key = "appTheme"

    var id: String {
        rawValue
    }

    var title: String {
        switch self {
        case .darkroom: "Darkroom"
        case .contactSheet: "Contact sheet"
        case .lightTable: "Light table"
        case .daylight: "Daylight"
        case .plain: "Plain"
        case .plainDark: "Plain dark"
        }
    }

    /// The line under the swatches in Settings › Look.
    var hint: String {
        switch self {
        case .darkroom: "AfterFrame black, neutral ink and the amber pencil. The default."
        case .contactSheet: "Ivory paper and the red grease pencil; the strip stays black film."
        case .lightTable: "Lit white, graphite type and a yellow highlighter."
        case .daylight: "Soft grey with an amber pencil, the calmest of the light ones."
        case .plain: "Black on light grey in the system font, with plain blue marks. The easiest to read."
        case .plainDark: "Plain in macOS’s dark greys: light words in the system font, blue marks."
        }
    }

    var palette: Palette {
        Palette.all[self]!
    }

    /// The stored choice, Darkroom when there's none or it's unknown.
    static func stored(_ defaults: UserDefaults = .standard) -> AppTheme {
        defaults.string(forKey: key).flatMap(AppTheme.init(rawValue:)) ?? .darkroom
    }
}

/// One theme's colours, as hex for the contrast tests and as ready-made
/// SwiftUI and AppKit colours.
struct Palette: Sendable {
    /// 0xRRGGBB, sRGB.
    struct Hex: Equatable, Sendable {
        /// The sheet the photograph lies on, and the title band.
        var bg: UInt32
        /// The inspector, Settings and the alert.
        var panel: UInt32
        /// The strip, the tray and the leader.
        var film: UInt32
        /// Behind the grid.
        var grid: UInt32
        /// Raised card and selected row; own token so every theme names it.
        var card: UInt32
        /// Card outline; may differ from the plain rule.
        var cardLine: UInt32
        /// Selection ring: white on dark, the pencil colour on light.
        var select: UInt32
        var line, track, dim, label, paper: UInt32
        /// The pencil's thin marks: rings, dots, fills, lines.
        var accent: UInt32
        /// The Export and Done buttons, and the text on them.
        var fill, onFill: UInt32
        var warn: UInt32
        /// A tile not yet developed.
        var blank: UInt32
    }

    struct Colors: Sendable {
        let bg, panel, film, grid, card, cardLine, select, line, track, dim, label, paper, accent, fill, onFill, warn, blank: Color
        init(_ h: Hex) {
            func c(_ v: UInt32) -> Color {
                Theme.color(v)
            }
            (bg, panel, film, grid, card, cardLine, select, line, track) = (
                c(h.bg), c(h.panel), c(h.film), c(h.grid), c(h.card), c(h.cardLine),
                c(h.select), c(h.line), c(h.track))
            (dim, label, paper, accent, fill, onFill) = (c(h.dim), c(h.label), c(h.paper), c(h.accent), c(h.fill), c(h.onFill))
            (warn, blank) = (c(h.warn), c(h.blank))
        }
    }

    struct NSColors: @unchecked Sendable {
        let bg, panel, film, card, cardLine, select, line, track, dim, label, paper, accent, onFill, warn, blank: NSColor
        init(_ h: Hex) {
            func c(_ v: UInt32) -> NSColor {
                Theme.nsColor(v)
            }
            (bg, panel, film, card, cardLine, select, line, track, dim) = (
                c(h.bg), c(h.panel), c(h.film), c(h.card), c(h.cardLine),
                c(h.select), c(h.line), c(h.track), c(h.dim))
            (label, paper, accent, onFill, warn, blank) = (c(h.label), c(h.paper), c(h.accent), c(h.onFill), c(h.warn), c(h.blank))
        }
    }

    let hex: Hex
    /// Light ink on dark: AppKit draws menus and pop-overs dark.
    let dark: Bool
    /// The pencil under a word is a highlighter, swiped behind its lower
    /// half (Light table); strikes stay a pencil line in `accent`.
    let highlighter: Bool
    /// The system font for the serif and straight, upright marks for the
    /// pencil's (Plain): `Theme.serifFont`, `PencilStroke`, `PencilRing`.
    let plain: Bool
    let colors: Colors
    let ns: NSColors
    /// The words and marks on the film (strip, tray, leader): this palette's
    /// own, except where the film is dark under light panels (Contact sheet).
    let filmHex: Hex
    let filmColors: Colors
    let filmNS: NSColors

    init(_ hex: Hex, dark: Bool, highlighter: Bool = false, plain: Bool = false, filmInk: Hex? = nil) {
        self.hex = hex
        self.dark = dark
        self.highlighter = highlighter
        self.plain = plain
        filmHex = filmInk ?? hex
        colors = Colors(hex)
        ns = NSColors(hex)
        filmColors = Colors(filmHex)
        filmNS = NSColors(filmHex)
    }

    // AfterFrame's studio black, with Omarchy's amber pencil. Built from
    // Theme.Hex so chrome, the viewer sheet and the swatches cannot drift.
    private static let darkroomHex = Hex(bg: Theme.Hex.bg, panel: Theme.Hex.panel, film: Theme.Hex.film,
                                         grid: Theme.Hex.bg, card: Theme.Hex.card, cardLine: Theme.Hex.cardLine,
                                         select: Theme.Hex.select, line: Theme.Hex.line, track: Theme.Hex.track,
                                         dim: Theme.Hex.dim, label: Theme.Hex.label, paper: Theme.Hex.paper,
                                         accent: Theme.Hex.accent, fill: Theme.Hex.accent, onFill: Theme.Hex.onAccent,
                                         warn: Theme.Hex.warn, blank: Theme.Hex.blank)

    static let all: [AppTheme: Palette] = [
        // AfterFrame's near-black studio chrome, Omarchy's amber pencil.
        .darkroom: Palette(darkroomHex, dark: true),
        // Ivory paper and the red grease pencil of a Magnum contact sheet; the
        // strip stays black film, its inks Darkroom's with a brighter red.
        .contactSheet: Palette(Hex(bg: 0xF7F3EA, panel: 0xE9E2D3, film: 0x0C0B0A, grid: 0xF7F3EA,
                                   card: 0xF7F3EA, cardLine: 0xD6CDBB, select: 0xC63A26,
                                   line: 0xD6CDBB, track: 0xB3AA99, dim: 0x655C4E, label: 0x463F35, paper: 0x1D1A15,
                                   accent: 0xC63A26, fill: 0xC63A26, onFill: 0xFFF8EE, warn: 0x9A2F18, blank: 0xE2DCCD),
                               dark: false, filmInk: { var h = darkroomHex; h.accent = 0xE2492F; return h }()),
        // A lit white table, graphite type; the yellow stays as a highlighter
        // and in the Export button, ochre where it's a thin line.
        .lightTable: Palette(Hex(bg: 0xFFFFFF, panel: 0xEDEDEB, film: 0xF3F3F1, grid: 0xF3F3F1,
                                 card: 0xFFFFFF, cardLine: 0xDCDCD9, select: 0xAD7B00,
                                 line: 0xDCDCD9, track: 0xBDBDBA, dim: 0x666663, label: 0x41413F, paper: 0x151514,
                                 accent: 0xAD7B00, fill: 0xFFD23F, onFill: 0x14120C, warn: 0xB4381E, blank: 0xE4E4E1),
                             dark: false, highlighter: true),
        // Soft warm grey with an amber pencil.
        .daylight: Palette(Hex(bg: 0xE8E6E1, panel: 0xD8D5CF, film: 0xC9C6BF, grid: 0xC9C6BF,
                               card: 0xE8E6E1, cardLine: 0xC6C2BB, select: 0xA35000,
                               line: 0xC6C2BB, track: 0xA29E96, dim: 0x57524B, label: 0x3A3631, paper: 0x161411,
                               accent: 0xA35000, fill: 0xA35000, onFill: 0xFFFFFF, warn: 0x912A16, blank: 0xD0CDC7), dark: false),
        // Near native: neutral greys, near-black words (7 : 1 and up on every
        // ground), a plain blue mark and the system font.
        .plain: Palette(Hex(bg: 0xF7F7F7, panel: 0xECECEC, film: 0xE2E2E2, grid: 0xF7F7F7,
                            card: 0xF7F7F7, cardLine: 0xD2D2D2, select: 0x0058D0,
                            line: 0xD2D2D2, track: 0xA6A6A6, dim: 0x4A4A4A, label: 0x1D1D1D, paper: 0x000000,
                            accent: 0x0058D0, fill: 0x0062D9, onFill: 0xFFFFFF, warn: 0xB0160A, blank: 0xE0E0E0),
                        dark: false, plain: true),
        // Plain in the system's dark greys: the sheet is macOS's dark window
        // (1e1e1e), the panel its under-page grey, a tone lighter as in
        // Darkroom, the strip darker. Words 7 : 1 and up on every ground,
        // the system blue (dark) for marks, Apple's readable dark red.
        .plainDark: Palette(Hex(bg: 0x1E1E1E, panel: 0x282828, film: 0x141414, grid: 0x1E1E1E,
                                card: 0x303030, cardLine: 0x3A3A3A, select: 0xF5F5F5,
                                line: 0x3A3A3A, track: 0x5E5E5E, dim: 0xB4B4B4, label: 0xDCDCDC, paper: 0xF5F5F5,
                                accent: 0x0091FF, fill: 0x0059D1, onFill: 0xFFFFFF, warn: 0xFF6961, blank: 0x2E2E2E),
                            dark: true, plain: true),
    ]

    /// The highlighter's yellow and strength (Light table).
    static let highlighterInk: UInt32 = 0xFFD23F
    static let highlighterOpacity = 0.85
}

/// The chosen theme, observed: SwiftUI views that read a `Theme` colour in
/// their body redraw when it changes.
@Observable
final class ThemeStore: @unchecked Sendable {
    static let shared = ThemeStore()

    private(set) var theme: AppTheme
    private(set) var palette: Palette

    init(theme: AppTheme = AppTheme.stored()) {
        self.theme = theme
        palette = theme.palette
    }

    /// Chooses a theme, stores it and tells AppKit's views (`Theme.didChange`).
    @MainActor
    func choose(_ theme: AppTheme, defaults: UserDefaults = .standard) {
        defaults.set(theme.rawValue, forKey: AppTheme.key)
        guard theme != self.theme else { return }
        self.theme = theme
        palette = theme.palette
        NotificationCenter.default.post(name: Theme.didChange, object: nil)
    }
}

extension Theme {
    /// What dims the window under an alert: black at 0.28 on a dark theme, a
    /// warm brown at 0.12 on a light one (r28-light.html).
    static var dimming: NSColor {
        palette.dark ? NSColor.black.withAlphaComponent(0.28) : NSColor(srgbRed: 0.24, green: 0.16, blue: 0.08, alpha: 0.12)
    }

    /// Words on a dark badge laid over a photograph: Darkroom's `paper` in
    /// every theme, since the badge stays dark.
    static var onPhoto: Color {
        AppTheme.darkroom.palette.colors.paper
    }

    /// The colour of shadows under alerts and tags: black, softer on a light theme.
    static var shadowStrength: Double {
        palette.dark ? 1 : 0.3
    }

    /// Calls `apply` now and again after every theme change, for as long as
    /// `owner` lives: for AppKit views and layers that set their colours once.
    @MainActor static func follow(_ owner: AnyObject, _ apply: @escaping @MainActor () -> Void) {
        apply()
        let token = NotificationCenter.default.addObserver(forName: didChange, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { apply() }
        }
        let box = ThemeFollower(token)
        objc_setAssociatedObject(owner, Unmanaged.passUnretained(box).toOpaque(), box, .OBJC_ASSOCIATION_RETAIN)
    }
}

/// Removes its observer when its owner goes.
private final class ThemeFollower {
    let token: NSObjectProtocol
    init(_ token: NSObjectProtocol) {
        self.token = token
    }

    deinit { NotificationCenter.default.removeObserver(token) }
}

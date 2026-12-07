@testable import NegsApp
import SwiftUI
import XCTest

final class ViewerSheetTests: XCTestCase {
    /// Darkroom is today's sheet: the canvas draws with `Theme`'s tokens, to the byte.
    func testDarkroomInksAreTheThemeTokens() {
        let ink = ViewerSheet.darkroom.ink
        XCTAssertEqual(ViewerSheet.darkroom.hex, Theme.Hex.bg)
        XCTAssertEqual(ink, .themes)
        XCTAssertEqual(ViewerSheet.theme.ink, ink, "on Darkroom, the theme's own sheet is Darkroom")
        XCTAssertEqual(ink.hex, SheetInk.Hex(sheet: Theme.Hex.bg, paper: Theme.Hex.paper, label: Theme.Hex.label, dim: Theme.Hex.dim,
                                             track: Theme.Hex.track, line: Theme.Hex.line, accent: Theme.Hex.accent))
        XCTAssertTrue(ink.light)
        XCTAssertEqual(EnvironmentValues().sheetInk, .themes, "outside the canvas, Theme's inks")
    }

    /// Each theme's own sheet draws with that theme's tokens exactly; the
    /// Darkroom sheet keeps Darkroom's inks under a light theme, with the
    /// theme's pencil where it holds 3 : 1.
    @MainActor func testThemesOwnSheetUsesItsTokens() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "ViewerSheetTests.themes"))
        defer { ThemeStore.shared.choose(.darkroom, defaults: defaults) }
        for theme in AppTheme.allCases {
            ThemeStore.shared.choose(theme, defaults: defaults)
            let t = theme.palette.hex, ink = ViewerSheet.theme.ink
            XCTAssertEqual(
                ink.hex,
                SheetInk.Hex(sheet: t.bg, paper: t.paper, label: t.label, dim: t.dim, track: t.track, line: t.line, accent: t.accent),
                theme.title
            )
            XCTAssertEqual(ink.light, theme.palette.dark, theme.title)
            XCTAssertEqual(ink.highlighter, theme == .lightTable, theme.title)
            let dark = ViewerSheet.darkroom.ink.hex, d = AppTheme.darkroom.palette.hex
            XCTAssertEqual([dark.paper, dark.label, dark.dim], [d.paper, d.label, d.dim], theme.title)
            XCTAssertGreaterThanOrEqual(Theme.contrast(dark.sheet, dark.accent), 3, theme.title)
        }
    }

    /// design/proposals/r27-sheets.html fixes the neutral ramp. The pencil
    /// follows the chosen theme while it holds a mark's 3 : 1 on the sheet;
    /// where it cannot, SheetInk solves one. This is the policy, not the
    /// proposal's old fixed yellow.
    @MainActor func testFixedSheetsKeepTheProposalRampAndAMarkablePencil() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "ViewerSheetTests.fixed"))
        defer { ThemeStore.shared.choose(.darkroom, defaults: defaults) }
        ThemeStore.shared.choose(.darkroom, defaults: defaults)
        let expected: [ViewerSheet: (light: Bool, inks: [UInt32])] = [
            .black: (true, [0xEBE4D6, 0xB9B0A1, 0x8C8578, 0x424039, 0x25241F]),
            .charcoal: (true, [0xFFFFFF, 0xD0C7B8, 0xA09A8B, 0x55524A, 0x3B3934]),
            .grey22: (true, [0xFFFFFF, 0xD5CDBD, 0xAAA294, 0x636058, 0x4B4944]),
            .middleGrey: (false, [0x000000, 0x0B0601, 0x0B0601, 0x605C55, 0x6E6B67]),
            .lightGrey: (false, [0x000000, 0x342D21, 0x4C463A, 0x88847D, 0xA19E99]),
            .paper: (false, [0x0F0A03, 0x3E382B, 0x615A4D, 0xABA79F, 0xCFCCC6]),
        ]
        for (sheet, want) in expected {
            let ink = sheet.ink.hex
            XCTAssertEqual(sheet.ink.light, want.light, sheet.title)
            XCTAssertEqual([ink.paper, ink.label, ink.dim, ink.track, ink.line].map { String($0, radix: 16) },
                           want.inks.map { String($0, radix: 16) }, sheet.title)
            XCTAssertGreaterThanOrEqual(Theme.contrast(sheet.hex, ink.accent), SheetInk.markFloor,
                                        "\(sheet.title) pencil")
            if [.black, .charcoal, .grey22].contains(sheet) {
                XCTAssertEqual(ink.accent, Theme.Hex.accent, "\(sheet.title) uses the theme's pencil")
            } else if sheet == .paper {
                XCTAssertEqual(ink.accent, SheetInk.grease, "paper uses the grease pencil")
            }
        }
    }

    /// Words reach 4.5 : 1 (middle grey can't quite: as near as it allows);
    /// the pencil 3 : 1; the ramp keeps its order.
    func testEverySheetsInksRead() {
        for sheet in ViewerSheet.allCases {
            let ink = sheet.ink.hex
            let words = sheet == .middleGrey ? 4.4 : 4.5
            for (name, hex) in [("paper", ink.paper), ("label", ink.label), ("dim", ink.dim)] {
                XCTAssertGreaterThanOrEqual(Theme.contrast(sheet.hex, hex), words, "\(sheet.title) \(name)")
            }
            XCTAssertGreaterThanOrEqual(Theme.contrast(sheet.hex, ink.accent), 3, "\(sheet.title) pencil")
            let ramp = [ink.paper, ink.label, ink.dim, ink.track, ink.line].map { Theme.contrast(sheet.hex, $0) }
            XCTAssertEqual(ramp, ramp.sorted(by: >), sheet.title)
            XCTAssertGreaterThan(ramp[4], 1.1, "\(sheet.title) line shows")
        }
    }

    func testStoredChoiceRoundTrips() {
        for sheet in ViewerSheet.allCases {
            XCTAssertEqual(ViewerSheet(rawValue: sheet.rawValue), sheet)
        }
        XCTAssertEqual(Set(ViewerSheet.allCases.map(\.title)).count, ViewerSheet.allCases.count)
    }

    func testOKLCHLightness() {
        XCTAssertEqual(OKLCH.lightness(0x000000), 0, accuracy: 1e-6)
        XCTAssertEqual(OKLCH.lightness(0xFFFFFF), 1, accuracy: 1e-4)
        XCTAssertEqual(OKLCH.color(lightness: 1, chroma: 0, hue: 0), 0xFFFFFF)
        XCTAssertEqual(OKLCH.color(lightness: 0, chroma: 0.1, hue: 85), 0x000000)
    }
}

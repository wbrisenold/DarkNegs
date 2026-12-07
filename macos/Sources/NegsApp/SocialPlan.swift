import AppKit
import Foundation

/// An Instagram post plan: carousel slides in posting order, each a collage
/// with its own photos, text and caption. Geometry mirrors the open-source
/// mkgrid planner's real Instagram ratios (4:5 feed posts, 3:4 grid
/// thumbnails) and AfterFrame's normalized collage cells.
struct SocialPlan: Codable, Equatable {
    var slides: [SocialSlide] = []
    var aspect = SocialAspect.portrait
    /// Gaps, padding and corners are fractions of the canvas short side.
    var gap = 0.012
    var padding = 0.0
    var cornerRadius = 0.0
    var background = SocialColor.white
    var handle = "yourstudio"

    var pixels: CGSize { aspect.pixels }

    static let url = AppDataLocations.supportDirectory.appendingPathComponent("instagram-plan.json")

    static func load() -> SocialPlan {
        guard let data = try? Data(contentsOf: url),
              let plan = try? JSONDecoder().decode(SocialPlan.self, from: data) else { return SocialPlan() }
        return plan
    }

    func save() {
        try? FileManager.default.createDirectory(at: Self.url.deletingLastPathComponent(),
                                                 withIntermediateDirectories: true)
        guard let data = try? JSONEncoder().encode(self) else { return }
        try? data.write(to: Self.url, options: .atomic)
    }
}

enum SocialAspect: String, CaseIterable, Codable, Identifiable {
    case portrait, square, story

    var id: String { rawValue }

    var title: String {
        switch self {
        case .portrait: "4:5 Post"
        case .square: "1:1 Square"
        case .story: "9:16 Story"
        }
    }

    var short: String {
        switch self {
        case .portrait: "4:5"
        case .square: "1:1"
        case .story: "9:16"
        }
    }

    var pixels: CGSize {
        switch self {
        case .portrait: CGSize(width: 1080, height: 1350)
        case .square: CGSize(width: 1080, height: 1080)
        case .story: CGSize(width: 1080, height: 1920)
        }
    }
}

struct SocialPhoto: Codable, Equatable, Identifiable {
    var id = UUID()
    var url: URL
    var panX = 0.0
    var panY = 0.0
    var zoom = 1.0
}

struct SocialSlide: Codable, Equatable, Identifiable {
    var id = UUID()
    /// Slides that share a post ID are one carousel post, one caption, one
    /// profile-grid tile.
    var postID = UUID()
    var photos: [SocialPhoto] = []
    var templateID = "1-full"
    var text: [SocialTextLayer] = []
    var caption = ""

    var template: SocialTemplate {
        SocialTemplate.named(templateID) ?? SocialTemplate.all[0]
    }
}

/// A post as Instagram sees it: ordered slides, one caption, one grid cover.
struct SocialPost: Identifiable, Equatable {
    let id: UUID
    var slides: [SocialSlide]

    var caption: String { slides.first?.caption ?? "" }
    var cover: SocialSlide? { slides.first }
}

extension SocialPlan {
    /// Posts in authored order; slides keep their carousel order.
    var posts: [SocialPost] {
        var order: [UUID] = []
        var grouped: [UUID: [SocialSlide]] = [:]
        for slide in slides {
            if grouped[slide.postID] == nil { order.append(slide.postID) }
            grouped[slide.postID, default: []].append(slide)
        }
        return order.compactMap { id in grouped[id].map { SocialPost(id: id, slides: $0) } }
    }

    func post(containing slideID: UUID?) -> SocialPost? {
        guard let slideID else { return nil }
        return posts.first { $0.slides.contains { $0.id == slideID } }
    }
}

struct SocialTextLayer: Codable, Equatable, Identifiable {
    enum Fill: String, CaseIterable, Codable, Identifiable {
        case solid, gradient
        var id: String { rawValue }
        var title: String { rawValue.capitalized }
    }

    enum Align: String, CaseIterable, Codable, Identifiable {
        case left, center, right
        var id: String { rawValue }
        var title: String { rawValue.capitalized }
        var nsAlignment: NSTextAlignment {
            switch self {
            case .left: .left
            case .center: .center
            case .right: .right
            }
        }
    }

    var id = UUID()
    var text = "Your text"
    var fontName = "Helvetica Neue"
    /// Fraction of the canvas short side.
    var size = 0.075
    var bold = false
    var italic = false
    var underline = false
    var align = Align.center
    var color = SocialColor.white
    var fill = Fill.solid
    var gradientStart = SocialColor(red: 1, green: 0.85, blue: 0.4)
    var gradientEnd = SocialColor(red: 0.93, green: 0.35, blue: 0.55)
    /// Degrees: 0 left to right, 90 top to bottom.
    var gradientAngle = 90.0
    var glow = false
    var glowColor = SocialColor.white
    /// Fraction of the canvas short side.
    var glowRadius = 0.02
    var opacity = 1.0
    /// Centre, as fractions of the canvas.
    var x = 0.5
    var y = 0.8
    var rotation = 0.0
    var stroke = false
    var strokeColor = SocialColor.black
    /// Fraction of the canvas short side.
    var strokeWidth = 0.004
    var shadow = true
    var shadowColor = SocialColor.black
    var shadowOpacity = 0.55
    /// Fractions of the canvas short side.
    var shadowX = 0.004
    var shadowY = 0.006
    var shadowBlur = 0.012
    var background = false
    var backgroundColor = SocialColor.black
    var backgroundOpacity = 0.5

    static func new(size: CGSize) -> SocialTextLayer {
        var layer = SocialTextLayer()
        layer.y = min(0.86, 1 - (size.height > size.width ? 0.12 : 0.16))
        return layer
    }
}

/// An 8-bit sRGB colour, so a preview and the exported PNG/JPEG agree.
struct SocialColor: Codable, Equatable, Hashable {
    var red: Double
    var green: Double
    var blue: Double
    var alpha = 1.0

    static let white = SocialColor(red: 1, green: 1, blue: 1)
    static let black = SocialColor(red: 0, green: 0, blue: 0)

    init(red: Double, green: Double, blue: Double, alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    init(_ nsColor: NSColor) {
        let srgb = nsColor.usingColorSpace(.sRGB) ?? .white
        self.init(red: Double(srgb.redComponent), green: Double(srgb.greenComponent),
                  blue: Double(srgb.blueComponent), alpha: Double(srgb.alphaComponent))
    }

    var cgColor: CGColor {
        CGColor(srgbRed: CGFloat(red), green: CGFloat(green), blue: CGFloat(blue), alpha: CGFloat(alpha))
    }

    var nsColor: NSColor {
        NSColor(srgbRed: CGFloat(red), green: CGFloat(green), blue: CGFloat(blue), alpha: CGFloat(alpha))
    }
}

/// Normalized cell rectangles (0–1). Gap is applied by the renderer, not
/// baked into a template, as in AfterFrame's `collageTemplates.js`.
struct SocialTemplate: Identifiable, Equatable {
    let id: String
    let name: String
    let cells: [CGRect]

    static func named(_ id: String) -> SocialTemplate? {
        all.first { $0.id == id }
    }

    private static func grid(_ columns: Int, _ rows: Int) -> [CGRect] {
        (0 ..< rows).flatMap { row in
            (0 ..< columns).map { column in
                CGRect(x: Double(column) / Double(columns), y: Double(row) / Double(rows),
                       width: 1 / Double(columns), height: 1 / Double(rows))
            }
        }
    }

    /// One photograph per cell. The set is a curated port of AfterFrame's
    /// 80-template collage maker, covering 1–9 photo posts.
    static let all: [SocialTemplate] = [
        SocialTemplate(id: "1-full", name: "Full", cells: [CGRect(x: 0, y: 0, width: 1, height: 1)]),
        SocialTemplate(id: "2-lr", name: "Left / Right", cells: [
            CGRect(x: 0, y: 0, width: 0.5, height: 1),
            CGRect(x: 0.5, y: 0, width: 0.5, height: 1),
        ]),
        SocialTemplate(id: "2-tb", name: "Top / Bottom", cells: [
            CGRect(x: 0, y: 0, width: 1, height: 0.5),
            CGRect(x: 0, y: 0.5, width: 1, height: 0.5),
        ]),
        SocialTemplate(id: "2-big-left", name: "Big Left", cells: [
            CGRect(x: 0, y: 0, width: 0.65, height: 1),
            CGRect(x: 0.65, y: 0, width: 0.35, height: 1),
        ]),
        SocialTemplate(id: "3-cols", name: "3 Columns", cells: [
            CGRect(x: 0, y: 0, width: 1 / 3, height: 1),
            CGRect(x: 1 / 3, y: 0, width: 1 / 3, height: 1),
            CGRect(x: 2 / 3, y: 0, width: 1 / 3, height: 1),
        ]),
        SocialTemplate(id: "3-rows", name: "3 Rows", cells: [
            CGRect(x: 0, y: 0, width: 1, height: 1 / 3),
            CGRect(x: 0, y: 1 / 3, width: 1, height: 1 / 3),
            CGRect(x: 0, y: 2 / 3, width: 1, height: 1 / 3),
        ]),
        SocialTemplate(id: "3-left-2r", name: "1 Left + 2 Right", cells: [
            CGRect(x: 0, y: 0, width: 0.5, height: 1),
            CGRect(x: 0.5, y: 0, width: 0.5, height: 0.5),
            CGRect(x: 0.5, y: 0.5, width: 0.5, height: 0.5),
        ]),
        SocialTemplate(id: "3-top-2b", name: "1 Top + 2 Bottom", cells: [
            CGRect(x: 0, y: 0, width: 1, height: 0.5),
            CGRect(x: 0, y: 0.5, width: 0.5, height: 0.5),
            CGRect(x: 0.5, y: 0.5, width: 0.5, height: 0.5),
        ]),
        SocialTemplate(id: "3-sandwich", name: "1 + Wide + 1", cells: [
            CGRect(x: 0, y: 0, width: 1, height: 0.3),
            CGRect(x: 0, y: 0.3, width: 1, height: 0.4),
            CGRect(x: 0, y: 0.7, width: 1, height: 0.3),
        ]),
        SocialTemplate(id: "4-grid", name: "2×2 Grid", cells: grid(2, 2)),
        SocialTemplate(id: "4-big-3r", name: "1 Big + 3 Right", cells: [
            CGRect(x: 0, y: 0, width: 0.6, height: 1),
            CGRect(x: 0.6, y: 0, width: 0.4, height: 1 / 3),
            CGRect(x: 0.6, y: 1 / 3, width: 0.4, height: 1 / 3),
            CGRect(x: 0.6, y: 2 / 3, width: 0.4, height: 1 / 3),
        ]),
        SocialTemplate(id: "4-big-3b", name: "1 Big + 3 Bottom", cells: [
            CGRect(x: 0, y: 0, width: 1, height: 0.6),
            CGRect(x: 0, y: 0.6, width: 1 / 3, height: 0.4),
            CGRect(x: 1 / 3, y: 0.6, width: 1 / 3, height: 0.4),
            CGRect(x: 2 / 3, y: 0.6, width: 1 / 3, height: 0.4),
        ]),
        SocialTemplate(id: "5-2top-3bottom", name: "2 Top + 3 Bottom", cells: [
            CGRect(x: 0, y: 0, width: 0.5, height: 0.5),
            CGRect(x: 0.5, y: 0, width: 0.5, height: 0.5),
            CGRect(x: 0, y: 0.5, width: 1 / 3, height: 0.5),
            CGRect(x: 1 / 3, y: 0.5, width: 1 / 3, height: 0.5),
            CGRect(x: 2 / 3, y: 0.5, width: 1 / 3, height: 0.5),
        ]),
        SocialTemplate(id: "5-big-4r", name: "1 Big + 4 Right", cells: [
            CGRect(x: 0, y: 0, width: 0.6, height: 1),
            CGRect(x: 0.6, y: 0, width: 0.4, height: 0.25),
            CGRect(x: 0.6, y: 0.25, width: 0.4, height: 0.25),
            CGRect(x: 0.6, y: 0.5, width: 0.4, height: 0.25),
            CGRect(x: 0.6, y: 0.75, width: 0.4, height: 0.25),
        ]),
        SocialTemplate(id: "6-2x3", name: "2×3 Grid", cells: grid(2, 3)),
        SocialTemplate(id: "6-3x2", name: "3×2 Grid", cells: grid(3, 2)),
        SocialTemplate(id: "6-big-5r", name: "1 Big + 5 Right", cells: [
            CGRect(x: 0, y: 0, width: 0.6, height: 1),
            CGRect(x: 0.6, y: 0, width: 0.4, height: 0.2),
            CGRect(x: 0.6, y: 0.2, width: 0.4, height: 0.2),
            CGRect(x: 0.6, y: 0.4, width: 0.4, height: 0.2),
            CGRect(x: 0.6, y: 0.6, width: 0.4, height: 0.2),
            CGRect(x: 0.6, y: 0.8, width: 0.4, height: 0.2),
        ]),
        SocialTemplate(id: "7-3top-4bottom", name: "3 Top + 4 Bottom", cells: [
            CGRect(x: 0, y: 0, width: 1 / 3, height: 0.5),
            CGRect(x: 1 / 3, y: 0, width: 1 / 3, height: 0.5),
            CGRect(x: 2 / 3, y: 0, width: 1 / 3, height: 0.5),
            CGRect(x: 0, y: 0.5, width: 0.25, height: 0.5),
            CGRect(x: 0.25, y: 0.5, width: 0.25, height: 0.5),
            CGRect(x: 0.5, y: 0.5, width: 0.25, height: 0.5),
            CGRect(x: 0.75, y: 0.5, width: 0.25, height: 0.5),
        ]),
        SocialTemplate(id: "8-4x2", name: "4×2 Grid", cells: grid(4, 2)),
        SocialTemplate(id: "9-3x3", name: "3×3 Grid", cells: grid(3, 3)),
    ]

    /// Templates that hold `count` photos exactly, then the nearest larger.
    static func choices(for count: Int) -> [SocialTemplate] {
        let exact = all.filter { $0.cells.count == count }
        if !exact.isEmpty { return exact }
        return all.filter { $0.cells.count >= count }
    }
}

/// Instagram's real display ratios, used by the preview surfaces.
enum InstagramRules {
    /// Feed posts are shown at most 4:5 portrait; taller is cropped.
    static let feedAspect: CGFloat = 4.0 / 5.0
    /// Profile grid thumbnails are 3:4 portrait.
    static let gridAspect: CGFloat = 3.0 / 4.0
    static let gridColumns = 3
}

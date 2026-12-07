import Foundation

// OpenPhotoCull's records and verdicts, mirrored field for field from
// `index/store.rs` and `store/index.ts`. The Rust helper measures; these
// types store, display and re-derive with the user's thresholds.

struct CullBlur: Codable, Hashable, Sendable {
    var laplacianVariance = 0.0
    var meanTileVariance = 0.0
    var maxTileVariance = 0.0
    var p95TileVariance = 0.0
    var sharpTileFraction = 0.0
    var largestSharpCluster = 0.0
    var bokehLikely = false
    var shakeRisk = false
    var isBlurry = true
}

struct CullExposure: Codable, Hashable, Sendable {
    var meanLuminance = 0.0
    var pctUnderexposed = 0.0
    var pctOverexposed = 0.0
    var verdict = "Normal"
}

struct CullFaceEye: Codable, Hashable, Sendable {
    var leftEyeOpen = 1.0
    var rightEyeOpen = 1.0
    var eyesClosed = false
    /// Vision's normalized box, bottom-left origin.
    var boundingBox: [Double]?
}

struct CullClosedEyes: Codable, Hashable, Sendable {
    var faceCount = 0
    var faces: [CullFaceEye] = []
    var hasClosedEyes = false
}

struct CullSubjectFocus: Codable, Hashable, Sendable {
    var subjectBlurVariance = 0.0
    var backgroundBlurVariance = 0.0
    var focusRatio = 0.0
    /// SubjectSharp | SubjectBlurry | BackFocus | AllBlurry.
    var verdict = "AllBlurry"
    /// `face` or `saliency`.
    var subjectSource = "face"
}

struct CullFace: Codable, Hashable, Sendable {
    var faceIndex = 0
    var boundingBox: [Double] = [0, 0, 0, 0]
    var personID: String?
    var faceThumbnailPath: String?
}

/// Everything the Library keeps for one analyzed frame.
struct CullAnalysis: Codable, Hashable, Sendable {
    var blur: CullBlur?
    var exposure: CullExposure?
    var duplicateGroupID: String?
    var sceneGroupID: String?
    var closedEyes: CullClosedEyes?
    var subjectFocus: CullSubjectFocus?
    var faces: [CullFace]?
    /// dHash hex; the only input duplicate grouping needs.
    var phash: String?
    /// EXIF DateTimeOriginal, else the file's modification time.
    var captureTimestamp: Int64?
    /// EXIF local calendar day (`yyyy-MM-dd`) before time-zone conversion.
    var captureDay: String?
    /// Display values read with the frame, not used by any verdict.
    var pixelWidth: Int?
    var pixelHeight: Int?
    var camera: String?
    var lens: String?
    var iso: Int?
    var aperture: Double?
    var shutterSpeed: String?
    var focalLengthMM: Double?

    /// Camera and lens trimmed for grouping; nil when the frame has none.
    var cameraName: String? {
        guard let camera else { return nil }
        var words = camera.split(whereSeparator: \.isWhitespace).map(String.init)
        while words.count > 1, words[0].caseInsensitiveCompare(words[1]) == .orderedSame {
            words.removeFirst()
        }
        return words.isEmpty ? nil : words.joined(separator: " ")
    }

    var lensName: String? {
        guard let lens else { return nil }
        let name = lens.trimmingCharacters(in: .whitespacesAndNewlines)
        return name.isEmpty ? nil : name
    }

    var isEmpty: Bool {
        blur == nil && exposure == nil && closedEyes == nil && subjectFocus == nil
    }
}

/// OpenPhotoCull's four thresholds; defaults are upstream's.
struct CullSettings: Codable, Equatable, Sendable {
    var blurThreshold = 100.0
    var exposureThreshold = 0.3
    var duplicateThreshold = 10
    var sceneWindowSecs = 60

    static let storageKey = "negs.cull.settings"

    static func load(_ defaults: UserDefaults = .standard) -> CullSettings {
        guard let data = defaults.data(forKey: storageKey),
              let saved = try? JSONDecoder().decode(CullSettings.self, from: data)
        else { return CullSettings() }
        return saved
    }

    func save(_ defaults: UserDefaults = .standard) {
        if let data = try? JSONEncoder().encode(self) {
            defaults.set(data, forKey: Self.storageKey)
        }
    }
}

// MARK: - Verdicts, ported from `store/index.ts`

private func hasStrongSharpRegion(_ blur: CullBlur) -> Bool {
    let peak = blur.bokehLikely ? 700.0 : 900.0
    let fraction = blur.bokehLikely ? 0.04 : 0.12
    let cluster = blur.bokehLikely ? 0.025 : 0.06
    if blur.maxTileVariance >= peak { return true }
    return blur.sharpTileFraction >= fraction && blur.largestSharpCluster >= cluster
}

/// Subject-focus verdicts are semantic evidence and win over tile heuristics.
func cullIsBlurry(_ blur: CullBlur?, _ focus: CullSubjectFocus?, _ settings: CullSettings) -> Bool {
    guard let blur else { return false }
    if let focus {
        switch focus.verdict {
        case "AllBlurry", "SubjectBlurry": return true
        case "SubjectSharp": return false
        default: break // BackFocus has its own filter; the tile rule decides.
        }
    }
    if hasStrongSharpRegion(blur) { return false }
    let globalScore = blur.meanTileVariance != 0 ? blur.meanTileVariance : blur.laplacianVariance
    return globalScore < settings.blurThreshold
}

enum CullBlurIntent: String, Sendable {
    case sharp = "Sharp"
    case intentionalBokeh = "IntentionalBokeh"
    case shakeBlur = "ShakeBlur"
    case outOfFocus = "OutOfFocus"
    case unknown = "Unknown"

    var title: String {
        switch self {
        case .sharp: "Sharp"
        case .intentionalBokeh: "Intentional bokeh"
        case .shakeBlur: "Shake blur"
        case .outOfFocus: "Out of focus"
        case .unknown: "Unknown"
        }
    }
}

func cullBlurIntent(_ blur: CullBlur?, _ focus: CullSubjectFocus?) -> CullBlurIntent {
    guard let blur else { return .unknown }
    if let focus {
        switch focus.verdict {
        case "AllBlurry", "SubjectBlurry":
            return blur.shakeRisk ? .shakeBlur : .outOfFocus
        case "SubjectSharp":
            return blur.bokehLikely || blur.meanTileVariance < 100 ? .intentionalBokeh : .sharp
        default: break
        }
    }
    if hasStrongSharpRegion(blur) {
        if blur.meanTileVariance >= 100 && !blur.bokehLikely { return .sharp }
        return .intentionalBokeh
    }
    return blur.shakeRisk ? .shakeBlur : .outOfFocus
}

func cullHasExposureIssue(_ exposure: CullExposure?, _ settings: CullSettings) -> Bool {
    guard let exposure else { return false }
    return exposure.pctUnderexposed > settings.exposureThreshold
        || exposure.pctOverexposed > settings.exposureThreshold
}

func cullExposureVerdict(_ exposure: CullExposure?, _ settings: CullSettings) -> String {
    guard let exposure else { return "Normal" }
    let under = exposure.pctUnderexposed > settings.exposureThreshold
    let over = exposure.pctOverexposed > settings.exposureThreshold
    if under && over { return "HighContrast" }
    if under { return "Underexposed" }
    if over { return "Overexposed" }
    return "Normal"
}

/// Upstream's twelve duplicate colours.
enum CullDuplicatePalette {
    static let colors: [UInt32] = [
        0x818CF8, 0xF472B6, 0x34D399, 0xFBBF24, 0x60A5FA, 0xA78BFA,
        0xFB923C, 0x2DD4BF, 0xF87171, 0x4ADE80, 0xE879F9, 0x38BDF8,
    ]

    static func label(_ groupID: String) -> String {
        let number = groupID.filter(\.isNumber)
        return number.isEmpty ? String(groupID.prefix(4)) : number
    }

    static func colorIndex(_ groupID: String) -> Int {
        let number = Int(groupID.filter(\.isNumber)) ?? 0
        return ((number - 1) % colors.count + colors.count) % colors.count
    }
}

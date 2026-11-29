import Foundation

struct RapidRetouchControl: Identifiable {
    let title: String
    let path: String
    let range: ClosedRange<Double>
    var step = 0.01
    var initial = 0.0
    var id: String { path }
}

enum RapidRetouchPreset: String, CaseIterable, Identifiable {
    case naturalPortrait, eyeDefinition, cleanSkin, teethAndLips, studioBackdrop
    var id: String { rawValue }
    var title: String {
        switch self {
        case .naturalPortrait: "Natural Portrait"
        case .eyeDefinition: "Eye Definition"
        case .cleanSkin: "Clean Skin"
        case .teethAndLips: "Teeth & Lips"
        case .studioBackdrop: "Studio Backdrop"
        }
    }

    /// Only the controls this preset owns are changed, so applying another
    /// preset adds its treatment while preserving the existing look.
    var adjustments: [(path: String, amount: Double)] {
        switch self {
        case .naturalPortrait:
            [("skin.face.blemishes", 0.18), ("skin.face.smooth", 0.12), ("skin.face.even", 0.12),
             ("eyes.dark_circles", 0.16), ("eyes.eye_bags", 0.10), ("eyes.whites", 0.12),
             ("eyes.iris", 0.08), ("opacity.skin", 0.72), ("opacity.eyes", 0.75)]
        case .eyeDefinition:
            [("eyes.whites", 0.18), ("eyes.iris", 0.16), ("eyes.catchlight", 0.12),
             ("eyes.lashes", 0.12), ("opacity.eyes", 0.82)]
        case .cleanSkin:
            [("skin.face.acne", 0.18), ("skin.face.blemishes", 0.25),
             ("skin.face.smooth", 0.14), ("skin.face.even", 0.18), ("opacity.skin", 0.72)]
        case .teethAndLips:
            [("mouth.teeth_whiten", 0.18), ("mouth.lip_smooth", 0.12), ("opacity.mouth", 0.8)]
        case .studioBackdrop:
            [("backdrop.strength", 0.18), ("backdrop.evenness", 0.14), ("backdrop.exposure", 0.04)]
        }
    }

    var enabledGroups: [String] {
        switch self {
        case .naturalPortrait: ["skin", "eyes"]
        case .eyeDefinition: ["eyes"]
        case .cleanSkin: ["skin"]
        case .teethAndLips: ["mouth"]
        case .studioBackdrop: ["backdrop"]
        }
    }
}

enum RapidRetouchToneCurve: String, CaseIterable, Identifiable {
    case linear, softContrast, matte
    var id: String { rawValue }
    var title: String {
        switch self {
        case .linear: "Linear"
        case .softContrast: "Soft contrast"
        case .matte: "Matte"
        }
    }
    var points: JSONValue {
        let values: [[Double]]
        switch self {
        case .linear: values = [[0, 0], [1, 1]]
        case .softContrast: values = [[0, 0], [0.25, 0.22], [0.5, 0.5], [0.75, 0.78], [1, 1]]
        case .matte: values = [[0, 0.045], [0.25, 0.24], [0.5, 0.52], [0.75, 0.79], [1, 0.98]]
        }
        return .array(values.map { .array($0.map(JSONValue.number)) })
    }
}

enum RapidRetouchSettings {
    static let enabledPath = "portrait_retouch.enabled"
    static let lookPath = "portrait_retouch.look"
    static let enabledGroupsPath = "portrait_retouch.enabled_groups"
    static let maskReanalysisPath = "portrait_retouch.session.reanalyze_masks"
    static let identityEnabledGroups: JSONValue = .object([
        "skin": .bool(true), "eyes": .bool(true), "mouth": .bool(true), "backdrop": .bool(true),
        "dodge_burn": .bool(true), "clothes": .bool(true), "tone": .bool(true), "relight": .bool(true)
    ])

    static func activeLook(in params: JSONValue) -> [String: JSONValue] {
        var look = params[lookPath].object ?? [:]
        let sections = ["skin": "skin", "eyes": "eyes", "mouth": "mouth", "backdrop": "backdrop",
                        "dodge_burn": "dodge_burn", "clothes": "clothes", "tone": "tone", "relight": "relight"]
        for (group, section) in sections where params["\(enabledGroupsPath).\(group)"] == .bool(false) {
            look[section] = .null
        }
        return look
    }

    static let identityLook: JSONValue = .object([
        "backdrop": .object(["strength": .number(0), "smoothness": .number(1.5), "evenness": .number(0),
                              "grain": .number(1), "edge_protect": .number(0.4), "exposure": .number(0), "seed": .number(0)]),
        "eyes": .object(["dark_circles": .number(0), "eye_bags": .number(0), "wrinkles": .number(0),
                          "whites": .number(0), "iris": .number(0), "iris_saturation": .number(0),
                          "iris_hue": .number(0), "catchlight": .number(0), "veins": .number(0), "lashes": .number(0)]),
        "skin": .object([
            "face": .object(["acne": .number(0), "blemishes": .number(0), "smooth": .number(0), "even": .number(0), "shine": .number(0),
                             "texture": .number(0), "pores": .number(0), "forehead_lines": .number(0), "frown_lines": .number(0), "smile_lines": .number(0), "chin_lines": .number(0)]),
            "neck": .object(["smooth": .number(0), "even": .number(0), "neck_lines": .number(0)]),
            "body": .object(["smooth": .number(0), "even": .number(0)])
        ]),
        "dodge_burn": .object(["contour": .number(0), "highlights": .number(0), "shadows": .number(0)]),
        "mouth": .object(["teeth_whiten": .number(0), "lip_smooth": .number(0), "lip_hue": .number(0), "lip_saturation": .number(0)]),
        "clothes": .object(["creases": .number(0)]),
        "tone": .object(["ev": .number(0), "temperature": .number(0), "tint": .number(0),
                          "dehaze": .number(0), "vibrance": .number(0), "curve": .null]),
        "person": .null,
        "relight": .object(["cx": .number(0.5), "cy": .number(0.5), "rx": .number(0.2), "ry": .number(0.25),
                             "angle": .number(0), "feather": .number(0.6), "exposure": .number(0), "warmth": .number(0), "invert": .bool(false)]),
        "opacity": .object(["skin": .number(1), "dodge_burn": .number(1), "eyes": .number(1), "mouth": .number(1)]),
        "model": .null,
        "removals": .bool(true)
    ])

    static let eyeControls = [
        RapidRetouchControl(title: "Dark circles", path: "eyes.dark_circles", range: 0...1),
        RapidRetouchControl(title: "Eye bags", path: "eyes.eye_bags", range: 0...1),
        RapidRetouchControl(title: "Under-eye wrinkles", path: "eyes.wrinkles", range: 0...1),
        RapidRetouchControl(title: "Whites", path: "eyes.whites", range: 0...1),
        RapidRetouchControl(title: "Iris enhancement", path: "eyes.iris", range: 0...1),
        RapidRetouchControl(title: "Iris saturation", path: "eyes.iris_saturation", range: -1...1),
        RapidRetouchControl(title: "Iris hue", path: "eyes.iris_hue", range: -1...1),
        RapidRetouchControl(title: "Catchlight", path: "eyes.catchlight", range: 0...1),
        RapidRetouchControl(title: "Veins", path: "eyes.veins", range: 0...1),
        RapidRetouchControl(title: "Lashes", path: "eyes.lashes", range: 0...1)
    ]

    static let faceSkinControls = [
        RapidRetouchControl(title: "Acne", path: "skin.face.acne", range: 0...1),
        RapidRetouchControl(title: "Blemishes", path: "skin.face.blemishes", range: 0...1),
        RapidRetouchControl(title: "Smoothing", path: "skin.face.smooth", range: 0...1),
        RapidRetouchControl(title: "Even tone", path: "skin.face.even", range: 0...1),
        RapidRetouchControl(title: "Texture", path: "skin.face.texture", range: 0...1),
        RapidRetouchControl(title: "Pores", path: "skin.face.pores", range: 0...1),
        RapidRetouchControl(title: "Shine", path: "skin.face.shine", range: -1...1),
        RapidRetouchControl(title: "Forehead lines", path: "skin.face.forehead_lines", range: 0...1),
        RapidRetouchControl(title: "Frown lines", path: "skin.face.frown_lines", range: 0...1),
        RapidRetouchControl(title: "Smile lines", path: "skin.face.smile_lines", range: 0...1),
        RapidRetouchControl(title: "Chin lines", path: "skin.face.chin_lines", range: 0...1)
    ]

    static let neckBodyControls = [
        RapidRetouchControl(title: "Neck smoothing", path: "skin.neck.smooth", range: 0...1),
        RapidRetouchControl(title: "Neck tone", path: "skin.neck.even", range: 0...1),
        RapidRetouchControl(title: "Neck lines", path: "skin.neck.neck_lines", range: 0...1),
        RapidRetouchControl(title: "Body smoothing", path: "skin.body.smooth", range: 0...1),
        RapidRetouchControl(title: "Body tone", path: "skin.body.even", range: 0...1)
    ]
    static let mouthControls = [
        RapidRetouchControl(title: "Teeth whitening", path: "mouth.teeth_whiten", range: 0...1),
        RapidRetouchControl(title: "Lip smoothing", path: "mouth.lip_smooth", range: 0...1),
        RapidRetouchControl(title: "Lip hue", path: "mouth.lip_hue", range: -1...1),
        RapidRetouchControl(title: "Lip saturation", path: "mouth.lip_saturation", range: -1...1)
    ]
    static let backdropControls = [
        RapidRetouchControl(title: "Strength", path: "backdrop.strength", range: 0...1),
        RapidRetouchControl(title: "Smoothness", path: "backdrop.smoothness", range: 0...5),
        RapidRetouchControl(title: "Evenness", path: "backdrop.evenness", range: 0...1),
        RapidRetouchControl(title: "Grain", path: "backdrop.grain", range: 0...2),
        RapidRetouchControl(title: "Edge protection", path: "backdrop.edge_protect", range: 0...1),
        RapidRetouchControl(title: "Backdrop exposure", path: "backdrop.exposure", range: -3...3)
    ]
    static let toneControls = [
        RapidRetouchControl(title: "Temperature", path: "tone.temperature", range: -1...1),
        RapidRetouchControl(title: "Tint", path: "tone.tint", range: -1...1),
        RapidRetouchControl(title: "Exposure", path: "tone.ev", range: -3...3),
        RapidRetouchControl(title: "Dehaze", path: "tone.dehaze", range: -1...1),
        RapidRetouchControl(title: "Vibrance", path: "tone.vibrance", range: -1...1)
    ]
    static let relightControls = [
        RapidRetouchControl(title: "Horizontal position", path: "relight.cx", range: 0...1),
        RapidRetouchControl(title: "Vertical position", path: "relight.cy", range: 0...1),
        RapidRetouchControl(title: "Width", path: "relight.rx", range: 0.02...0.75),
        RapidRetouchControl(title: "Height", path: "relight.ry", range: 0.02...0.75),
        RapidRetouchControl(title: "Rotation", path: "relight.angle", range: -180...180, step: 1),
        RapidRetouchControl(title: "Feather", path: "relight.feather", range: 0...1),
        RapidRetouchControl(title: "Exposure", path: "relight.exposure", range: -3...3),
        RapidRetouchControl(title: "Warmth", path: "relight.warmth", range: -1...1)
    ]
}

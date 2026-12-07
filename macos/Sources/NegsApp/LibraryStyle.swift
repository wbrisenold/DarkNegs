import AppKit
import SwiftUI

struct LibraryActionButton: ButtonStyle {
    enum Kind { case primary, secondary, danger }
    var kind: Kind
    var fill = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.ui(10, weight: .medium))
            .padding(.horizontal, 9).padding(.vertical, 5)
            .foregroundStyle(foreground)
            .background(background, in: RoundedRectangle(cornerRadius: 5, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(border, lineWidth: 0.7))
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Rectangle())
    }

    private var foreground: Color {
        switch kind {
        case .primary: fill ? Theme.onAccent : Theme.accent
        case .secondary: Theme.label
        case .danger: Theme.warn
        }
    }

    private var background: Color {
        switch kind {
        case .primary: fill ? Theme.accent : Theme.accent.opacity(0.13)
        case .secondary: Theme.card
        case .danger: Theme.warn.opacity(0.10)
        }
    }

    private var border: Color {
        switch kind {
        case .primary: Theme.accent.opacity(fill ? 0 : 0.45)
        case .secondary: Theme.cardLine
        case .danger: Theme.warn.opacity(0.35)
        }
    }
}

struct LibraryTextButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.ui(10, weight: .medium))
            .foregroundStyle(configuration.isPressed ? Theme.accent : Theme.label)
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Rectangle())
    }
}

/// Dimensions · file size · type, the line under a tile and on Review's stage.
func libraryAssetTechnicalLine(_ item: LibraryAsset) -> String {
    var parts: [String] = []
    if let analysis = item.analysis, let width = analysis.pixelWidth, let height = analysis.pixelHeight {
        parts.append("\(width) × \(height)")
    }
    if let size = item.file.size {
        parts.append(ByteCountFormatter.string(fromByteCount: Int64(size), countStyle: .file))
    }
    parts.append(item.url.pathExtension.uppercased())
    return parts.joined(separator: "  ·  ")
}

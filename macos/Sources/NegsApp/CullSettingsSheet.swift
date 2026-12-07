import AppKit
import SwiftUI

struct CullSettingsSheet: View {
    @Environment(\.dismiss) private var dismiss
    @State private var settings: CullSettings
    let save: (CullSettings) -> Void

    init(settings: CullSettings, save: @escaping (CullSettings) -> Void) {
        _settings = State(initialValue: settings)
        self.save = save
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("CULL SETTINGS")
                .font(Theme.text(11, weight: 700)).tracking(1.4)
                .foregroundStyle(Theme.accent)
            Text("OpenPhotoCull’s thresholds. Changing duplicate or scene settings regroups stored results without decoding photographs again.")
                .font(Theme.ui(10.5)).foregroundStyle(Theme.dim)
                .fixedSize(horizontal: false, vertical: true)

            row("Blur threshold", value: $settings.blurThreshold, range: 10 ... 500, step: 5,
                help: "Laplacian variance below this reads as blurry.")
            row("Exposure threshold", value: Binding(
                get: { settings.exposureThreshold * 100 },
                set: { settings.exposureThreshold = $0 / 100 }
            ), range: 5 ... 90, step: 1, help: "Percentage of pixels in either luma tail.")
            row("Duplicate distance", value: Binding(
                get: { Double(settings.duplicateThreshold) },
                set: { settings.duplicateThreshold = Int($0) }
            ), range: 0 ... 30, step: 1, help: "Hamming distance within the 5 s window.")
            row("Scene window", value: Binding(
                get: { Double(settings.sceneWindowSecs) },
                set: { settings.sceneWindowSecs = Int($0) }
            ), range: 5 ... 300, step: 5, help: "Seconds between scene breaks.")

            HStack {
                Spacer()
                Button("Cancel") { dismiss() }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
                Button("Save") {
                    save(settings)
                    dismiss()
                }
                .buttonStyle(LibraryActionButton(kind: .primary))
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 420)
        .background(Theme.panel)
        .preferredColorScheme(Theme.colorScheme)
    }

    private func row(_ title: String, value: Binding<Double>, range: ClosedRange<Double>, step: Double,
                     help: String) -> some View
    {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text(title).font(Theme.ui(11)).foregroundStyle(Theme.label)
                Spacer()
                Text(value.wrappedValue.formatted(.number.precision(.fractionLength(0))))
                    .font(Theme.ui(11, weight: .medium)).monospacedDigit()
                    .foregroundStyle(Theme.paper)
            }
            Slider(value: value, in: range, step: step)
                .tint(Theme.accent)
            Text(help).font(Theme.ui(9)).foregroundStyle(Theme.dim)
        }
    }
}

// MARK: - Buttons

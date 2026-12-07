import AppKit
import SwiftUI

/// The selected photograph's inspector: preview, identity and the shared
/// details stack. The Library supplies the empty state and the panel frame.
struct LibraryInspectorPanel: View {
    let item: LibraryAsset
    let settings: CullSettings
    let isAnalyzing: Bool
    let canDelete: Bool
    let onHide: () -> Void
    let actions: LibraryDetailsActions

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 15) {
                ZStack(alignment: .topTrailing) {
                    LibraryInspectorPreview(file: item.file, missing: item.missing)
                    Button(action: onHide) {
                        Image(systemName: "xmark")
                            .font(.system(size: 9, weight: .semibold))
                            .frame(width: 20, height: 20)
                            .background(.black.opacity(0.45), in: Circle())
                    }
                    .buttonStyle(.plain).foregroundStyle(Theme.paper.opacity(0.8))
                    .padding(6)
                    .help("Hide Inspector")
                }
                VStack(alignment: .leading, spacing: 4) {
                    Text(item.file.name)
                        .font(Theme.ui(12.5, weight: .semibold)).foregroundStyle(Theme.paper)
                        .lineLimit(2).textSelection(.enabled)
                    Text(item.folderLabel).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                        .lineLimit(2).textSelection(.enabled)
                    if item.missing {
                        Label("File not found", systemImage: "externaldrive.badge.exclamationmark")
                            .font(Theme.ui(10)).foregroundStyle(Theme.warn)
                    }
                    if let problem = item.problem {
                        Label(problem, systemImage: "exclamationmark.triangle")
                            .font(Theme.ui(9.5)).foregroundStyle(Theme.warn)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                LibraryDetails(item: item, settings: settings, isAnalyzing: isAnalyzing,
                               canDelete: canDelete, actions: actions)
            }
            .padding(14)
        }
        .scrollIndicators(.hidden)
    }
}

struct LibraryInspectorPreview: View {
    let file: PhotoFile
    let missing: Bool
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Theme.film)
            if missing {
                VStack(spacing: 5) {
                    Image(systemName: "externaldrive.badge.exclamationmark")
                        .font(.system(size: 22, weight: .light))
                    Text("File not found").font(Theme.ui(9))
                }
                .foregroundStyle(Theme.warn)
            } else if let image {
                Image(decorative: image, scale: 2).resizable().scaledToFit().padding(5)
            } else {
                ProgressView().controlSize(.small).tint(Theme.dim)
            }
        }
        .frame(height: 184)
        .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).stroke(Theme.line, lineWidth: 0.7))
        .task(id: file) {
            guard !missing else { image = nil; return }
            let task = Task.detached(priority: .utility) {
                await PhotoThumbnails.shared.image(for: file, size: .large)
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
        }
    }
}



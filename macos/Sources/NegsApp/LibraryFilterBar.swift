import AppKit
import SwiftUI

/// The Library's filter chips: the active scope, flags, ratings and cull
/// reasons, each one click from off. Delete still clears every filter.
struct LibraryFilterBar: View {
    let library: MediaLibrary
    let visibleCount: Int
    let onHide: () -> Void

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 5) {
                chip("All", count: visibleCount, active: !library.hasBrowseFilter,
                     symbol: "square.grid.2x2") {
                    library.clearFilters()
                }
                if let scope = library.cameraFilter ?? library.lensFilter ?? library.statFilter?.title {
                    chip(scope, count: visibleCount, active: true,
                         symbol: library.statFilter != nil ? "chart.bar.xaxis" : "camera") {
                        library.cameraFilter = nil
                        library.lensFilter = nil
                        library.statFilter = nil
                        library.pruneSelection()
                    }
                }
                if library.unknownCameraFilter {
                    chip("Unknown camera", count: visibleCount, active: true, symbol: "camera") {
                        library.unknownCameraFilter = false
                        library.pruneSelection()
                    }
                }
                if let folder = library.folderFilter {
                    chip(folder.isEmpty ? "Library root" : URL(fileURLWithPath: folder).lastPathComponent,
                         count: visibleCount, active: true, symbol: "folder") {
                        library.folderFilter = nil
                        library.pruneSelection()
                    }
                }
                if let person = library.personFilter {
                    chip(MediaLibrary.personLabel(person), count: visibleCount, active: true,
                         symbol: "person.crop.square") {
                        library.personFilter = nil
                        library.pruneSelection()
                    }
                }
                if library.requiresCaptureDate || library.dateFilter != nil {
                    chip(library.dateFilter?.title ?? "With capture date",
                         count: visibleCount, active: true, symbol: "calendar") {
                        library.requiresCaptureDate = false
                        library.dateFilter = nil
                        library.pruneSelection()
                    }
                }
                chip("Unflagged", count: library.count(.unflagged), active: library.filter == .unflagged, symbol: "flag") {
                    library.filter = .unflagged; library.reviewFilters = []
                    library.pruneSelection()
                }
                chip("Picks", count: library.count(.picked), active: library.filter == .picked, symbol: "flag.fill") {
                    library.filter = .picked; library.reviewFilters = []
                    library.pruneSelection()
                }
                chip("Rejected", count: library.count(.rejected), active: library.filter == .rejected, symbol: "xmark.circle") {
                    library.filter = .rejected; library.reviewFilters = []
                    library.pruneSelection()
                }
                chip("Unrated", count: library.count(.unrated), active: library.filter == .unrated, symbol: "star") {
                    library.filter = .unrated; library.reviewFilters = []
                    library.pruneSelection()
                }
                Rectangle().fill(Theme.line).frame(width: 1, height: 16).padding(.horizontal, 3)
                ForEach(CullFilter.allCases) { filter in
                    chip(filter.title, count: library.count(filter),
                         active: library.reviewFilters.contains(filter), symbol: filter.symbol, tint: Theme.warn) {
                        if library.reviewFilters.contains(filter) {
                            library.reviewFilters.remove(filter)
                        } else {
                            library.reviewFilters.insert(filter)
                        }
                        library.pruneSelection()
                    }
                }
                Spacer(minLength: 0)
                if library.hasBrowseFilter {
                    Button("Clear") { library.clearFilters() }
                        .buttonStyle(LibraryTextButton())
                        .padding(.horizontal, 4)
                }
                Button(action: onHide) {
                    Image(systemName: "xmark").font(.system(size: 9, weight: .semibold))
                        .frame(width: 20, height: 20)
                }
                .buttonStyle(.plain)
                .foregroundStyle(Theme.dim)
                .help("Hide filters")
            }
            .padding(.horizontal, 12).padding(.vertical, 6)
        }
        .scrollIndicators(.hidden)
        .background(Theme.panel)
        .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    private func chip(_ title: String, count: Int, active: Bool, symbol: String,
                      tint: Color = Theme.accent, action: @escaping () -> Void) -> some View
    {
        Button(action: action) {
            HStack(spacing: 5) {
                Image(systemName: symbol).font(.system(size: 8.5, weight: .semibold))
                Text(title).font(Theme.ui(9.5, weight: .medium))
                Text("\(count)").font(Theme.ui(8.5)).foregroundStyle(Theme.dim).monospacedDigit()
            }
            .foregroundStyle(active ? tint : Theme.label)
            .padding(.horizontal, 8).padding(.vertical, 3.5)
            .background(active ? tint.opacity(0.11) : .clear,
                        in: Capsule(style: .continuous))
            .overlay(Capsule().stroke(active ? tint.opacity(0.5) : Theme.line, lineWidth: 0.7))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }
}

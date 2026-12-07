import AppKit
import SwiftUI

// MARK: - Browser

enum LibraryViewMode: String, CaseIterable, Identifiable {
    case mosaic, grid, waterfall

    var id: String { rawValue }
    var title: String {
        switch self {
        case .mosaic: "Justified"
        case .grid: "Grid"
        case .waterfall: "Waterfall"
        }
    }
    var symbol: String {
        switch self {
        case .mosaic: "rectangle.split.3x1"
        case .grid: "square.grid.3x3"
        case .waterfall: "rectangle.grid.1x2"
        }
    }
}

/// The three contact-sheet layouts share one tile, one menu and one scroll
/// frame. Add a layout here, not another copy of the cells.
struct LibraryBrowser: View {
    let mode: LibraryViewMode
    let items: [LibraryAsset]
    let displayScale: CGFloat
    let selectedURLs: Set<URL>
    let currentURL: URL?
    let settings: CullSettings
    let tileSize: Double
    let actions: LibraryTileActions

    var body: some View {
        GeometryReader { geometry in
            ScrollView {
                let width = max(1, geometry.size.width - 28)
                switch mode {
                case .mosaic:
                    MosaicGrid(items: items, width: width, displayScale: displayScale,
                               selectedURLs: selectedURLs, currentURL: currentURL,
                               settings: settings, actions: actions)
                case .grid:
                    LibrarySquareGrid(items: items, width: width, tileSize: tileSize,
                                      displayScale: displayScale, selectedURLs: selectedURLs,
                                      currentURL: currentURL, settings: settings, actions: actions)
                case .waterfall:
                    WaterfallGrid(items: items, width: width, displayScale: displayScale,
                                  selectedURLs: selectedURLs, currentURL: currentURL,
                                  settings: settings, actions: actions)
                }
            }
            .padding(.horizontal, 14).padding(.top, 14).padding(.bottom, 20)
            .scrollIndicators(.hidden)
        }
    }
}

/// One set of tile commands for every layout and the Review strip.
struct LibraryTileActions {
    let select: (URL) -> Void
    let open: (URL) -> Void
    let delete: (URL) -> Void
    let analyze: (URL) -> Void
    let setFlag: (LibraryFlag, URL) -> Void
    let setRating: (Int, URL) -> Void

    func select(_ item: LibraryAsset) -> Void { select(item.url) }
    func open(_ item: LibraryAsset) -> Void { open(item.url) }
    func delete(_ item: LibraryAsset) -> Void { delete(item.url) }
    func analyze(_ item: LibraryAsset) -> Void { analyze(item.url) }
    func setFlag(_ flag: LibraryFlag, _ item: LibraryAsset) { setFlag(flag, item.url) }
    func setRating(_ rating: Int, _ item: LibraryAsset) { setRating(rating, item.url) }
}

// MARK: - Mosaic

private struct MosaicRow: Identifiable {
    var id: URL
    var items: [LibraryAsset]
    var height: CGFloat
}

private struct MosaicGrid: View {
    let items: [LibraryAsset]
    let width: CGFloat
    let displayScale: CGFloat
    let selectedURLs: Set<URL>
    let currentURL: URL?
    let settings: CullSettings
    let actions: LibraryTileActions

    private func tileAspect(_ item: LibraryAsset) -> CGFloat {
        min(2.6, max(0.62, item.aspect))
    }

    private var rows: [MosaicRow] {
        let gap: CGFloat = 10
        let target: CGFloat = 205
        var result: [MosaicRow] = []
        var pending: [LibraryAsset] = []
        var sum: CGFloat = 0
        func flush(fill: Bool) {
            guard !pending.isEmpty else { return }
            let gaps = CGFloat(max(0, pending.count - 1)) * gap
            let natural = (max(1, width - gaps)) / max(0.2, sum)
            let height = fill ? min(286, natural) : min(232, natural)
            result.append(MosaicRow(id: pending[0].url, items: pending, height: height))
            pending = []; sum = 0
        }
        for item in items {
            pending.append(item)
            sum += tileAspect(item)
            let gaps = CGFloat(max(0, pending.count - 1)) * gap
            if (max(1, width - gaps)) / max(0.2, sum) <= target {
                flush(fill: true)
            }
        }
        flush(fill: false)
        return result
    }

    var body: some View {
        LazyVStack(spacing: 10) {
            ForEach(rows) { row in
                HStack(alignment: .top, spacing: 10) {
                    ForEach(row.items) { item in
                        LibraryTile(
                            item: item,
                            width: row.height * tileAspect(item),
                            height: row.height,
                            selected: selectedURLs.contains(item.url),
                            current: currentURL == item.url,
                            displayScale: displayScale,
                            settings: settings,
                            actions: actions
                        )
                    }
                    Spacer(minLength: 0)
                }
            }
        }
    }
}

// MARK: - Waterfall

/// Fixed-width columns, each new photograph in the shortest one. The
/// heights follow the photographs' own aspects, as AfterFrame's waterfall.
private struct WaterfallGrid: View {
    let items: [LibraryAsset]
    let width: CGFloat
    let displayScale: CGFloat
    let selectedURLs: Set<URL>
    let currentURL: URL?
    let settings: CullSettings
    let actions: LibraryTileActions

    private let gap: CGFloat = 10
    private let target: CGFloat = 210

    private func tileAspect(_ item: LibraryAsset) -> CGFloat {
        min(2.6, max(0.62, item.aspect))
    }

    private var columns: Int {
        max(2, Int((width + gap) / (target + gap)))
    }

    private var columnWidth: CGFloat {
        max(1, (width - CGFloat(columns - 1) * gap) / CGFloat(columns))
    }

    private var buckets: [[LibraryAsset]] {
        var result = Array(repeating: [LibraryAsset](), count: columns)
        var heights = Array(repeating: CGFloat.zero, count: columns)
        for item in items {
            let column = heights.indices.min { heights[$0] < heights[$1] } ?? 0
            result[column].append(item)
            // Match the cell's own floor, then its 31 pt caption and the
            // stack's 12 pt gap.
            heights[column] += max(84, columnWidth / tileAspect(item)) + 43
        }
        return result
    }

    var body: some View {
        HStack(alignment: .top, spacing: gap) {
            ForEach(buckets.indices, id: \.self) { column in
                LazyVStack(spacing: 12) {
                    ForEach(buckets[column]) { item in
                        LibraryTile(
                            item: item,
                            width: columnWidth,
                            height: max(84, columnWidth / tileAspect(item)),
                            selected: selectedURLs.contains(item.url),
                            current: currentURL == item.url,
                            displayScale: displayScale,
                            settings: settings,
                            actions: actions
                        )
                    }
                }
                .frame(width: columnWidth)
            }
        }
        .frame(width: width, alignment: .leading)
    }
}

// MARK: - Square grid

private struct LibrarySquareGrid: View {
    let items: [LibraryAsset]
    let width: CGFloat
    let tileSize: Double
    let displayScale: CGFloat
    let selectedURLs: Set<URL>
    let currentURL: URL?
    let settings: CullSettings
    let actions: LibraryTileActions

    private var layout: (columns: Int, side: CGFloat) {
        let columns = max(2, Int((width + 10) / (tileSize + 10)))
        let side = max(1, (width - CGFloat(columns - 1) * 10) / CGFloat(columns))
        return (columns, side)
    }

    var body: some View {
        let layout = layout
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: layout.columns),
                  spacing: 12) {
            ForEach(items) { item in
                LibraryTile(
                    item: item,
                    width: layout.side,
                    height: layout.side,
                    selected: selectedURLs.contains(item.url),
                    current: currentURL == item.url,
                    displayScale: displayScale,
                    settings: settings,
                    actions: actions
                )
                .frame(width: layout.side)
            }
        }
    }
}

// MARK: - Cell

/// Every layout and the Review filmstrip draw this one tile, so a command
/// added to its menu reaches all of them.
private struct LibraryTile: View {
    let item: LibraryAsset
    let width: CGFloat
    let height: CGFloat
    let selected: Bool
    let current: Bool
    let displayScale: CGFloat
    let settings: CullSettings
    let actions: LibraryTileActions
    @State private var hovered = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            LibraryThumbnail(item: item, displayScale: displayScale, settings: settings,
                             large: max(width, height) > 360)
                .frame(width: width, height: height)
                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay { selectionBorder(selected: selected, current: current, hovered: hovered, radius: 6) }
            LibraryCardCaption(item: item, selected: selected)
        }
        .frame(width: width, alignment: .leading)
        .contentShape(Rectangle())
        .onHover { hovered = $0 }
        .onTapGesture(count: 2) { actions.open(item) }
        .onTapGesture { actions.select(item) }
        .contextMenu { menu }
        .help(item.file.name)
        .accessibilityLabel(item.file.name)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder private var menu: some View {
        Button("Open in Develop", systemImage: "slider.horizontal.3") { actions.open(item) }
            .disabled(item.missing)
        Divider()
        Button("Pick", systemImage: "flag.fill") { actions.setFlag(.picked, item) }
        Button("Reject", systemImage: "xmark") { actions.setFlag(.rejected, item) }
        Button("Unflag", systemImage: "flag.slash") { actions.setFlag(.none, item) }
        Menu("Rating") {
            ForEach(0 ... 5, id: \.self) { stars in
                Button(stars == 0 ? "None" : String(repeating: "★", count: stars)) {
                    actions.setRating(stars, item)
                }
            }
        }
        Divider()
        Button("Analyze", systemImage: "sparkle.magnifyingglass") { actions.analyze(item) }
            .disabled(item.missing)
        Button("Show in Finder", systemImage: "folder") {
            NSWorkspace.shared.activateFileViewerSelecting([item.url])
        }
        .disabled(item.missing)
        Button("Move to Trash…", systemImage: "trash", role: .destructive) { actions.delete(item) }
            .disabled(item.missing)
    }
}

struct LibraryThumbnail: View {
    let item: LibraryAsset
    let displayScale: CGFloat
    let settings: CullSettings
    let large: Bool
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            Rectangle().fill(Theme.film)
            if let image {
                Image(decorative: image, scale: displayScale)
                    .resizable().scaledToFill()
                    .clipped()
            } else if item.missing {
                VStack(spacing: 5) {
                    Image(systemName: "externaldrive.badge.exclamationmark")
                        .font(.system(size: large ? 24 : 17, weight: .light))
                    Text("Missing").font(Theme.ui(9))
                }
                .foregroundStyle(Theme.warn)
            } else {
                ProgressView().controlSize(.small).tint(Theme.dim)
            }
            VStack {
                HStack(alignment: .top) {
                    flagBadge
                    Spacer(minLength: 2)
                    cullBadges
                }
                Spacer(minLength: 2)
            }
            .padding(6)
            if item.flag == .rejected {
                Rectangle().fill(Theme.bg.opacity(0.42))
            }
        }
        .clipped()
        .task(id: item.url) {
            guard !item.missing else { image = nil; return }
            let file = item.file
            let size = PhotoThumbnails.Size.medium
            let task = Task.detached(priority: .utility) {
                await PhotoThumbnails.shared.image(for: file, size: size)
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
        }
    }

    @ViewBuilder private var flagBadge: some View {
        switch item.flag {
        case .picked:
            Image(systemName: "flag.fill")
                .font(.system(size: 9, weight: .bold))
                .foregroundStyle(Theme.accent)
                .padding(3)
                .background(.black.opacity(0.55), in: Circle())
        case .rejected:
            Image(systemName: "xmark")
                .font(.system(size: 9, weight: .heavy))
                .foregroundStyle(Theme.paper)
                .padding(4)
                .background(Theme.warn.opacity(0.9), in: Circle())
        case .none:
            EmptyView()
        }
    }

    private var cullBadges: some View {
        HStack(spacing: 3) {
            if let group = item.analysis?.duplicateGroupID {
                Text(CullDuplicatePalette.label(group))
                    .font(Theme.ui(7.5, weight: .bold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 4).padding(.vertical, 2)
                    .background(cullDuplicateColor(CullDuplicatePalette.colorIndex(group)))
                    .clipShape(Capsule())
            }
            if cullIsBlurry(item.analysis?.blur, item.analysis?.subjectFocus, settings) {
                badge("camera.metering.unknown")
            }
            if cullHasExposureIssue(item.analysis?.exposure, settings) {
                badge("circle.lefthalf.filled")
            }
            if item.analysis?.closedEyes?.hasClosedEyes == true {
                badge("eye.slash")
            }
        }
    }

    private func badge(_ symbol: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 7.5, weight: .bold))
            .foregroundStyle(Theme.paper)
            .padding(3)
            .background(.black.opacity(0.55), in: Circle())
    }
}

private struct LibraryCardCaption: View {
    let item: LibraryAsset
    let selected: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            HStack(spacing: 4) {
                Text(item.file.name)
                    .font(Theme.ui(10.5, weight: selected ? .medium : .regular))
                    .foregroundStyle(selected ? Theme.paper : Theme.label)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer(minLength: 2)
                if item.rating > 0 {
                    Text(String(repeating: "★", count: item.rating))
                        .font(Theme.ui(7.5, weight: .semibold))
                        .foregroundStyle(Theme.accent)
                        .lineLimit(1)
                        .fixedSize()
                }
                if item.flag == .picked {
                    Image(systemName: "flag.fill")
                        .font(.system(size: 6.5, weight: .bold)).foregroundStyle(Theme.accent)
                } else if item.flag == .rejected {
                    Image(systemName: "xmark")
                        .font(.system(size: 6.5, weight: .bold)).foregroundStyle(Theme.warn)
                }
            }
            Text(libraryAssetTechnicalLine(item))
                .font(Theme.ui(8.5))
                .foregroundStyle(Theme.dim)
                .lineLimit(1)
        }
        .padding(.top, 6)
        .padding(.horizontal, 1)
        .frame(height: 31, alignment: .topLeading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .help(item.file.name)
    }

}

private func cullDuplicateColor(_ index: Int) -> Color {
    let color = CullDuplicatePalette.colors[max(0, min(CullDuplicatePalette.colors.count - 1, index))]
    return Color(.sRGB,
                 red: Double((color >> 16) & 0xFF) / 255,
                 green: Double((color >> 8) & 0xFF) / 255,
                 blue: Double(color & 0xFF) / 255)
}

private func selectionBorder(selected: Bool, current: Bool, hovered: Bool = false,
                             radius: CGFloat = 6) -> some View {
    let active = selected || current
    return RoundedRectangle(cornerRadius: radius, style: .continuous)
        .strokeBorder(active ? Theme.select : hovered ? Theme.paper.opacity(0.24) : .clear,
                      lineWidth: active ? 1.6 : 0.7)
}

import AppKit
import SwiftUI

// AfterFrame's three-pane library: catalog rail, justified contact sheet,
// inspector, and a full-stage Review page. One folder tree with explicit
// import into it. Every mark is written to the photograph's `.negs` file.

enum LibraryPage {
    case photos, review, statistics
}

/// One folder row in the sidebar: every distinct folder in the scanned tree,
/// with its photograph count.
struct LibraryFolderEntry: Identifiable {
    let path: String
    let name: String
    let depth: Int
    let count: Int
    var id: String { path }
}

struct LibraryWorkspaceView: View {
    let model: EditorModel
    @Bindable private var library: MediaLibrary

    @State private var viewMode: LibraryViewMode = .mosaic
    @State private var page: LibraryPage = .photos
    @State private var showingSettings = false
    @State private var confirmingDelete = false
    @State private var showingFilters = false
    @State private var showingNewFolder = false
    @State private var newFolderName = ""
    @State private var newFolderParent: String?
    @State private var operationMessage: String?
    @State private var operationFailed = false
    /// Review's details rail: whether the reader chose its state, and whether
    /// a narrow window closed it automatically.
    @State private var reviewDetailsPinned = false
    @State private var reviewDetailsAutoCollapsed = false
    @State private var reviewDetails = true
    @State private var tileSize = 176.0
    @FocusState private var gridFocused: Bool
    @FocusState private var reviewFocused: Bool
    @FocusState private var searchFocused: Bool
    @Environment(\.displayScale) private var displayScale

    init(model: EditorModel) {
        self.model = model
        _library = Bindable(wrappedValue: model.mediaLibrary)
    }

    private var visible: [LibraryAsset] { library.visibleItems }

    private var selected: LibraryAsset? {
        if let current = library.currentItem, visible.contains(where: { $0.url == current.url }) {
            return current
        }
        return library.selectedItems.first
    }

    /// The photograph Review is showing: the current one when it belongs to
    /// the filtered set, else the first. Review never invents a second order.
    private var reviewItem: LibraryAsset? {
        if let current = library.currentItem, visible.contains(where: { $0.url == current.url }) {
            return current
        }
        return visible.first
    }

    private var reviewIndex: Int {
        guard let reviewItem else { return 0 }
        return visible.firstIndex(where: { $0.url == reviewItem.url }) ?? 0
    }

    private var filtersAreActive: Bool { library.hasBrowseFilter }
    private var hasNarrowingFilters: Bool { library.hasNarrowingFilters }

    private var folders: [LibraryFolderEntry] {
        var counts: [String: Int] = [:]
        for item in library.items {
            counts[item.folder, default: 0] += 1
        }
        // Empty folders are still part of the tree: a folder just created
        // must be visible before it has photographs.
        for path in library.folderPaths {
            counts[path, default: 0] += 0
        }
        return counts.map { path, count in
            let depth = min(3, path.split(separator: "/").count)
            return LibraryFolderEntry(
                path: path,
                name: path.isEmpty ? "Library root" : URL(fileURLWithPath: path).lastPathComponent,
                depth: depth,
                count: count)
        }
        // Relative paths sort parents before their children, root first.
        .sorted { $0.path.localizedStandardCompare($1.path) == .orderedAscending }
    }

    private var title: String {
        if let camera = library.cameraFilter { return camera }
        if library.unknownCameraFilter { return "Unknown camera" }
        if let lens = library.lensFilter { return lens }
        if let stat = library.statFilter { return stat.title }
        if let folder = library.folderFilter {
            return folder.isEmpty ? "Library root" : URL(fileURLWithPath: folder).lastPathComponent
        }
        if let person = library.personFilter { return MediaLibrary.personLabel(person) }
        if library.requiresCaptureDate {
            return library.dateFilter?.title ?? "With capture date"
        }
        if let cull = library.reviewFilters.first, library.reviewFilters.count == 1 {
            return cull.title
        }
        if !library.search.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return "Search"
        }
        return library.filter.title
    }

    private var deleteTargets: [URL] {
        library.targetItems.filter { !$0.missing }.map(\.url)
    }

    var body: some View {
        HStack(spacing: 0) {
            sidebar
                .frame(width: 220)
            Rectangle().fill(Theme.line).frame(width: 1)
            centre
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            if library.inspectorShown, page == .photos {
                Rectangle().fill(Theme.line).frame(width: 1)
                inspector
                    .frame(width: 300)
            }
        }
        .background(Theme.bg)
        .font(Theme.ui(12))
        .preferredColorScheme(Theme.colorScheme)
        .onChange(of: page) { _, next in
            switch next {
            case .review: reviewFocused = true
            case .photos: if !searchFocused { gridFocused = true }
            case .statistics: break
            }
        }
        .task(id: model.workspace) {
            guard model.workspace == .library else { return }
            await model.prepareMediaLibrary()
            gridFocused = true
        }
        .onChange(of: library.filter) { _, _ in
            library.pruneSelection()
            if !searchFocused { gridFocused = true }
        }
        .onChange(of: library.reviewFilters) { _, _ in
            library.pruneSelection()
            if !searchFocused { gridFocused = true }
        }
        .onChange(of: library.search) { _, _ in library.pruneSelection() }
        .onChange(of: library.isLoading) { _, loading in
            guard !loading, !searchFocused else { return }
            gridFocused = true
        }
        .onChange(of: model.librarySearchFocusRequest) { _, _ in searchFocused = true }
        .alert("Move to Trash?", isPresented: $confirmingDelete) {
            Button("Move to Trash", role: .destructive) {
                model.deleteMediaItems(deleteTargets)
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(deleteTargets.count == 1
                 ? "This moves the photograph and its .negs sidecar to the Trash. Undo puts them back."
                 : "This moves \(deleteTargets.count) photographs and their sidecars to the Trash. Undo puts them back.")
        }
        .sheet(isPresented: $showingSettings) {
            CullSettingsSheet(settings: library.cullSettings) { settings in
                library.cullSettings = settings
                model.regroupMediaLibrary()
            }
        }
    }

    // MARK: Sidebar

    private var sidebar: some View {
        LibrarySidebarView(
            library: library,
            page: $page,
            visibleCount: visible.count,
            folders: folders,
            showingNewFolder: $showingNewFolder,
            newFolderName: $newFolderName,
            folderDestinationName: folderDestinationName,
            onReview: beginReview,
            onOpenFolder: openFolder,
            onNewFolder: newFolder,
            onImport: importPhotos,
            onCreateFolder: createFolder,
            onReviewFocus: { reviewFocused = true })
    }

    // MARK: Centre

    private var centre: some View {
        VStack(spacing: 0) {
            // Import and New Folder are reachable from every page. A failure
            // must stay visible when the page does not switch back to Photos.
            if let message = operationMessage {
                operationBanner(message)
                    .task(id: message) {
                        guard !operationFailed else { return }
                        try? await Task.sleep(for: .seconds(4))
                        if operationMessage == message { operationMessage = nil }
                    }
            }
            Group {
                if page == .review {
                    reviewPage
                } else if page == .statistics {
                    LibraryStatsView(library: library) { selection, dateFilter in
                        openStats(selection, dateFilter: dateFilter)
                    }
                } else {
                    VStack(spacing: 0) {
                        LibraryToolbar(
                            library: library,
                            model: model,
                            title: title,
                            visibleCount: visible.count,
                            viewMode: $viewMode,
                            tileSize: $tileSize,
                            showingFilters: $showingFilters,
                            showingSettings: $showingSettings,
                            searchFocused: $searchFocused,
                            onReview: beginReview,
                            onImport: { importPhotos(into: $0) },
                            onNewFolder: { newFolder(in: $0) },
                            focusGrid: { gridFocused = true },
                            focusGridIfSearchIsIdle: { if !searchFocused { gridFocused = true } })
                        if let failure = library.cullFailureMessage {
                            failureBanner(failure)
                        }
                        if showingFilters || filtersAreActive {
                            LibraryFilterBar(library: library, visibleCount: visible.count) {
                                showingFilters = false
                                gridFocused = true
                            }
                        }
                        content
                        if !library.selectedURLs.isEmpty {
                            selectionBar
                        }
                    }
                }
            }
        }
    }

    private func failureBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .font(.system(size: 10)).foregroundStyle(Theme.warn)
            Text(message).font(Theme.ui(10)).foregroundStyle(Theme.label)
                .lineLimit(2)
            Spacer(minLength: 8)
            Button {
                library.clearCullFailure()
            } label: {
                Image(systemName: "xmark").font(.system(size: 9, weight: .bold))
            }
            .buttonStyle(.plain).foregroundStyle(Theme.dim)
        }
        .padding(.horizontal, 14).padding(.vertical, 6)
        .background(Theme.warn.opacity(0.10))
    }

    private func operationBanner(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: operationFailed ? "exclamationmark.triangle" : "folder.badge.checkmark")
                .font(.system(size: 10)).foregroundStyle(operationFailed ? Theme.warn : Theme.accent)
            Text(message).font(Theme.ui(10)).foregroundStyle(Theme.label)
                .lineLimit(2)
            Spacer(minLength: 8)
            Button {
                operationMessage = nil
                operationFailed = false
            } label: {
                Image(systemName: "xmark").font(.system(size: 9, weight: .bold))
            }
            .buttonStyle(.plain).foregroundStyle(Theme.dim)
        }
        .padding(.horizontal, 14).padding(.vertical, 6)
        .background(operationFailed ? Theme.warn.opacity(0.10) : Theme.card)
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    @ViewBuilder private var content: some View {
        if library.rootURL == nil {
            emptyRoot
        } else if library.isLoading {
            VStack(spacing: 10) {
                ProgressView()
                Text("Reading Library…").font(Theme.ui(11)).foregroundStyle(Theme.dim)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if let error = library.loadError {
            VStack(spacing: 10) {
                Image(systemName: "exclamationmark.triangle").font(.system(size: 24))
                    .foregroundStyle(Theme.warn)
                Text(error).font(Theme.ui(11)).foregroundStyle(Theme.label)
                    .multilineTextAlignment(.center).frame(maxWidth: 360)
                Button("Choose Another Folder…") { library.chooseRoot() }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if visible.isEmpty {
            emptyGrid
        } else {
            LibraryBrowser(
                mode: viewMode,
                items: visible,
                displayScale: displayScale,
                selectedURLs: library.selectedURLs,
                currentURL: library.currentURL,
                settings: library.cullSettings,
                tileSize: tileSize,
                actions: LibraryTileActions(
                    select: select,
                    open: { model.openLibraryPhoto($0) },
                    delete: { requestDelete([$0]) },
                    analyze: { model.analyzeMediaItem($0) },
                    setFlag: { library.setFlag($0, for: [$1]) },
                    setRating: { library.setRating($0, for: [$1]) }
                )
            )
            .focusable()
            .focused($gridFocused)
            .onKeyPress(phases: [.down, .repeat]) { press in keyboard(press) }
        }
    }

    private var emptyRoot: some View {
        VStack(spacing: 14) {
            Image(systemName: "rectangle.stack.badge.plus")
                .font(.system(size: 34, weight: .light)).foregroundStyle(Theme.dim)
            Text("Choose a folder").font(Theme.text(17, weight: 700)).foregroundStyle(Theme.paper)
            Text("Negs reads it and every folder inside it. Import copies photographs into it; originals stay put.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                .multilineTextAlignment(.center).frame(maxWidth: 380)
            Button("Choose Folder…") { library.chooseRoot() }
                .buttonStyle(LibraryActionButton(kind: .primary))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyGrid: some View {
        VStack(spacing: 10) {
            Image(systemName: hasNarrowingFilters ? "line.3.horizontal.decrease.circle" : "photo.on.rectangle")
                .font(.system(size: 26, weight: .light)).foregroundStyle(Theme.dim)
            Text(hasNarrowingFilters ? "Nothing matches" : "No photographs here")
                .font(Theme.text(15, weight: 700)).foregroundStyle(Theme.paper)
            Text(hasNarrowingFilters
                 ? "Clear filters to see the rest of the Library."
                 : "This folder has no supported photographs.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
            if hasNarrowingFilters {
                Button("Clear Filters") { clearAllFilters() }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
            } else if library.rootURL != nil {
                LibraryAddActions(
                    presentation: .empty,
                    hasRoot: library.rootURL != nil,
                    isImporting: library.isImporting,
                    importPhotos: { importPhotos(into: library.folderFilter) },
                    newFolder: { newFolder(in: library.folderFilter) })
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var selectionBar: some View {
        HStack(spacing: 7) {
            Text("\(library.selectionCount) selected")
                .font(Theme.ui(10, weight: .medium)).foregroundStyle(Theme.label)
            Rectangle().fill(Theme.line).frame(width: 1, height: 18)
            Button("Pick") { library.setFlag(.picked) }
                .buttonStyle(LibraryActionButton(kind: .secondary))
            Button("Reject") { library.setFlag(.rejected) }
                .buttonStyle(LibraryActionButton(kind: .secondary))
            Button("Unflag") { library.setFlag(.none) }
                .buttonStyle(LibraryActionButton(kind: .secondary))
            Menu {
                ForEach(0 ... 5, id: \.self) { stars in
                    Button(stars == 0 ? "No Rating" : String(repeating: "★", count: stars)) {
                        library.setRating(stars)
                    }
                }
            } label: {
                Label("Rating", systemImage: "star")
                    .font(Theme.ui(10, weight: .medium))
                    .padding(.horizontal, 8).padding(.vertical, 4)
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            Button("Analyze") { model.analyzeMediaItems(library.targetItems.map(\.url)) }
                .buttonStyle(LibraryActionButton(kind: .secondary))
                .disabled(library.isAnalyzing || model.cullEngine == nil)
            Spacer(minLength: 6)
            Button("Move to Trash…") { confirmingDelete = true }
                .buttonStyle(LibraryActionButton(kind: .danger))
                .disabled(deleteTargets.isEmpty || !model.canDelete)
            Button("Clear") { library.deselectAll() }
                .buttonStyle(LibraryTextButton())
        }
        .padding(.horizontal, 12).padding(.vertical, 7)
        .background(Theme.panel)
        .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    // MARK: Review

    private var reviewPage: some View {
        Group {
            if let item = reviewItem {
                LibraryReviewPage(
                    item: item,
                    items: visible,
                    index: reviewIndex,
                    displayScale: displayScale,
                    settings: library.cullSettings,
                    isAnalyzing: library.isAnalyzing,
                    canDelete: model.canDelete,
                    details: $reviewDetails,
                    detailsPinned: $reviewDetailsPinned,
                    detailsAutoCollapsed: $reviewDetailsAutoCollapsed,
                    focus: $reviewFocused,
                    onBack: {
                        page = .photos
                        gridFocused = true
                    },
                    onStep: stepReview,
                    onSelect: { library.open($0) },
                    onOpen: { model.openLibraryPhoto($0) },
                    detailsActions: detailsActions(item)
                )
                .focusable()
                .focused($reviewFocused)
                .onKeyPress(phases: [.down, .repeat]) { press in reviewKeyboard(press) }
            } else {
                emptyGrid
            }
        }
        .background(Theme.bg)
    }

    private func detailsActions(_ item: LibraryAsset) -> LibraryDetailsActions {
        LibraryDetailsActions(
            setRating: { library.setRating($0, for: [item.url]); focusReviewIfNeeded() },
            setFlag: { library.setFlag($0, for: [item.url]); focusReviewIfNeeded() },
            open: { model.openLibraryPhoto(item.url) },
            analyze: { model.analyzeMediaItem(item.url); focusReviewIfNeeded() },
            reveal: {
                NSWorkspace.shared.activateFileViewerSelecting([item.url])
                focusReviewIfNeeded()
            },
            delete: { requestDelete([item.url]) },
            pickBestDuplicate: { model.pickBestMediaDuplicate(item.url); focusReviewIfNeeded() }
        )
    }

    private var inspector: some View {
        Group {
            if let item = selected {
                LibraryInspectorPanel(
                    item: item,
                    settings: library.cullSettings,
                    isAnalyzing: library.isAnalyzing,
                    canDelete: model.canDelete,
                    onHide: { library.inspectorShown = false },
                    actions: detailsActions(item)
                )
            } else {
                VStack(spacing: 9) {
                    Image(systemName: "cursorarrow.click.2")
                        .font(.system(size: 24, weight: .light)).foregroundStyle(Theme.dim)
                    Text("Select a photograph")
                        .font(Theme.ui(11, weight: .medium)).foregroundStyle(Theme.label)
                    Text("P picks · X rejects · U unflags · 0–5 rates · R reviews · Return develops")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                        .multilineTextAlignment(.center)
                }
                .padding(24)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Theme.panel)
    }

    // MARK: Actions

    private func focusReviewIfNeeded() {
        if page == .review { reviewFocused = true }
    }

    private var folderDestinationName: String {
        let path = newFolderParent ?? library.folderFilter
        guard let path, !path.isEmpty else { return "In the Library root" }
        return "In \(URL(fileURLWithPath: path).lastPathComponent)"
    }

    private func newFolder(in parent: String?) {
        guard library.rootURL != nil else { return }
        newFolderParent = parent
        newFolderName = ""
        showingNewFolder = true
    }

    private func createFolder() {
        let name = newFolderName
        let parent = newFolderParent
        Task {
            do {
                let path = try await library.createFolder(named: name, in: parent)
                library.clearFilters()
                library.folderFilter = path
                library.pruneSelection()
                page = .photos
                operationMessage = "Created \(URL(fileURLWithPath: path).lastPathComponent)"
                operationFailed = false
                gridFocused = true
            } catch {
                operationMessage = error.localizedDescription
                operationFailed = true
            }
        }
    }

    private func importPhotos(into parent: String?) {
        guard library.rootURL != nil else {
            library.chooseRoot()
            return
        }
        let destination = parent ?? library.folderFilter
        let name = destination.flatMap { $0.isEmpty ? nil : URL(fileURLWithPath: $0).lastPathComponent }
            ?? library.rootURL?.lastPathComponent ?? "Library"
        let panel = NSOpenPanel()
        panel.title = "Import Photos"
        panel.prompt = "Import"
        panel.message = "Copies photographs and folders into \(name). Their originals stay where they are."
        panel.canChooseFiles = true
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = true
        panel.canCreateDirectories = false
        panel.allowedContentTypes = [.image, .folder]
        guard panel.runModal() == .OK, !panel.urls.isEmpty else { return }
        let urls = panel.urls
        Task {
            let report = await library.importPhotos(from: urls, into: destination)
            operationMessage = report.summary
            operationFailed = !report.failures.isEmpty || (report.imported == 0 && report.skipped > 0)
            if report.imported > 0 {
                library.clearFilters()
                if let destination { library.folderFilter = destination.isEmpty ? nil : destination }
                library.pruneSelection()
                page = .photos
                gridFocused = true
            }
        }
    }

    private func beginReview() {
        guard let first = visible.first else { return }
        page = .review
        reviewDetails = true
        reviewDetailsPinned = false
        reviewDetailsAutoCollapsed = false
        searchFocused = false
        let target = reviewItem ?? first
        library.open(target.url)
        reviewFocused = true
    }

    private func openFolder(_ path: String) {
        page = .photos
        library.clearFilters()
        library.folderFilter = path
        library.pruneSelection()
        gridFocused = true
    }

    private func stepReview(_ offset: Int) {
        let order = visible.map(\.url)
        guard !order.isEmpty else { return }
        let index = library.currentURL.flatMap { order.firstIndex(of: $0) } ?? reviewIndex
        let next = (index + offset + order.count) % order.count
        library.open(order[next])
        reviewFocused = true
    }

    private func reviewKeyboard(_ press: KeyPress) -> KeyPress.Result {
        guard !searchFocused else { return .ignored }
        if !press.modifiers.intersection([.command, .option, .control]).isEmpty {
            return .ignored
        }
        if press.key == .escape {
            page = .photos
            gridFocused = true
            return .handled
        }
        guard let item = reviewItem else { return .ignored }
        if let star = Int(press.characters), (0 ... 5).contains(star) {
            library.setRating(star, for: [item.url])
            if model.advanceAfterRating { stepReview(1) }
            return .handled
        }
        switch press.characters.lowercased() {
        case "p":
            library.setFlag(.picked, for: [item.url]); return .handled
        case "x":
            library.setFlag(.rejected, for: [item.url]); return .handled
        case "u":
            library.setFlag(.none, for: [item.url]); return .handled
        case "g":
            page = .photos; gridFocused = true; return .handled
        default:
            break
        }
        switch press.key {
        case .leftArrow, .upArrow:
            stepReview(-1); return .handled
        case .rightArrow, .downArrow:
            stepReview(1); return .handled
        case .space, .return:
            guard !item.missing else { return .handled }
            model.openLibraryPhoto(item.url); return .handled
        case .delete, .deleteForward:
            guard !item.missing else { return .ignored }
            requestDelete([item.url]); return .handled
        default:
            return .ignored
        }
    }

    private func clearAllFilters() {
        library.clearFilters()
    }

    private func openStats(_ selection: LibraryStatsSelection, dateFilter: LibraryStatsDateFilter?) {
        page = .photos
        library.applyStatsSelection(selection, dateFilter: dateFilter)
        gridFocused = true
    }

    private func select(_ url: URL) {
        let flags = NSEvent.modifierFlags
        library.click(url, command: flags.contains(.command) || flags.contains(.control),
                      shift: flags.contains(.shift))
        gridFocused = true
    }

    private func requestDelete(_ urls: [URL]) {
        guard !urls.isEmpty else { return }
        library.selectedURLs = Set(urls)
        library.currentURL = urls.first
        confirmingDelete = true
    }

    private func keyboard(_ press: KeyPress) -> KeyPress.Result {
        guard !searchFocused else { return .ignored }
        if press.modifiers.contains(.command), press.characters.lowercased() == "a" {
            library.selectAll()
            return .handled
        }
        if !press.modifiers.intersection([.command, .option, .control]).isEmpty {
            return .ignored
        }
        if press.key == .escape {
            if filtersAreActive {
                clearAllFilters()
            } else {
                library.deselectAll()
            }
            return .handled
        }
        if let star = Int(press.characters), (0 ... 5).contains(star) {
            library.setRating(star)
            if model.advanceAfterRating { step(1, extend: false) }
            return .handled
        }
        switch press.characters.lowercased() {
        case "r":
            beginReview(); return .handled
        case "p":
            library.setFlag(.picked); return .handled
        case "x":
            library.setFlag(.rejected); return .handled
        case "u":
            library.setFlag(.none); return .handled
        default:
            break
        }
        switch press.key {
        case .leftArrow:
            step(-1, extend: press.modifiers.contains(.shift)); return .handled
        case .rightArrow:
            step(1, extend: press.modifiers.contains(.shift)); return .handled
        case .upArrow:
            step(-4, extend: press.modifiers.contains(.shift)); return .handled
        case .downArrow:
            step(4, extend: press.modifiers.contains(.shift)); return .handled
        case .space, .return:
            if let current = library.currentItem {
                model.openLibraryPhoto(current.url)
                return .handled
            }
        case .delete, .deleteForward:
            guard !deleteTargets.isEmpty else { return .ignored }
            confirmingDelete = true
            return .handled
        default:
            return .ignored
        }
        return .ignored
    }

    private func step(_ offset: Int, extend: Bool) {
        let order = visible.map(\.url)
        guard !order.isEmpty else { return }
        let index = library.currentURL.flatMap { order.firstIndex(of: $0) } ?? 0
        let next = max(0, min(order.count - 1, index + offset))
        let url = order[next]
        if extend {
            library.selectedURLs.insert(url)
            library.currentURL = url
        } else {
            library.open(url)
        }
    }
}

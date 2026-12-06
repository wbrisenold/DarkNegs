import AppKit
import SwiftUI

// A flat, single-root library: sidebar facets, a dense mosaic, a cull strip,
// one inspector, and OpenPhotoCull's keyboard. Albums and catalogs are gone;
// every mark is written to the photograph's `.negs` file.

private enum LibraryViewMode: String, CaseIterable, Identifiable {
    case mosaic, grid

    var id: String { rawValue }
    var title: String { self == .mosaic ? "Mosaic" : "Grid" }
    var symbol: String { self == .mosaic ? "square.grid.3x3" : "square.grid.2x2" }
}

struct LibraryWorkspaceView: View {
    let model: EditorModel
    @Bindable private var library: MediaLibrary

    @State private var viewMode: LibraryViewMode = .mosaic
    @State private var showingSettings = false
    @State private var confirmingDelete = false
    @State private var tileSize = 168.0
    @FocusState private var gridFocused: Bool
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

    private var title: String {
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
                .frame(width: 218)
            Rectangle().fill(Theme.line).frame(width: 1)
            centre
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            if library.inspectorShown {
                Rectangle().fill(Theme.line).frame(width: 1)
                inspector
                    .frame(width: 300)
            }
        }
        .background(Theme.bg)
        .font(Theme.ui(12))
        .preferredColorScheme(Theme.colorScheme)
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
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 3) {
                Text("NEGS")
                    .font(Theme.text(10, weight: 700)).tracking(2.2)
                    .foregroundStyle(Theme.accent)
                Text("LIBRARY")
                    .font(Theme.text(18, weight: 700)).tracking(0.6)
                    .foregroundStyle(Theme.paper)
                if let root = library.rootURL {
                    Text(root.lastPathComponent)
                        .font(Theme.ui(10)).foregroundStyle(Theme.dim)
                        .lineLimit(1).truncationMode(.middle)
                        .help(root.path)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 14).padding(.top, 18).padding(.bottom, 14)

            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    sidebarSection("LIBRARY") {
                        sidebarRow(.all, count: library.count(.all))
                        sidebarRow(.unflagged, count: library.count(.unflagged))
                        sidebarRow(.picked, count: library.count(.picked))
                        sidebarRow(.rejected, count: library.count(.rejected))
                        Button {
                            library.filter = .all
                            library.reviewFilters = []
                            library.sort = .newest
                            library.pruneSelection()
                        } label: {
                            sidebarLabel("Recently Added", symbol: "clock", count: library.count(.all),
                                         selected: library.filter == .all && library.sort == .newest && library.reviewFilters.isEmpty)
                        }
                        .buttonStyle(.plain)
                        sidebarRow(.fiveStar, count: library.count(.fiveStar))
                        sidebarRow(.unrated, count: library.count(.unrated))
                        if library.count(.missing) > 0 {
                            sidebarRow(.missing, count: library.count(.missing))
                        }
                    }

                    sidebarSection("CULL") {
                        ForEach(CullFilter.allCases) { filter in
                            cullRow(filter, count: library.count(filter))
                        }
                        if !library.reviewFilters.isEmpty {
                            Button("Clear Cull Filters") {
                                library.reviewFilters = []
                                library.pruneSelection()
                            }
                            .buttonStyle(LibraryTextButton())
                            .padding(.horizontal, 6)
                        }
                    }

                    sidebarSection("SOURCE") {
                        Button {
                            library.chooseRoot()
                        } label: {
                            sidebarLabel("Choose Folder…", symbol: "folder.badge.plus", count: nil, selected: false)
                        }
                        .buttonStyle(.plain)
                        Button {
                            Task { await library.scan() }
                        } label: {
                            sidebarLabel("Rescan", symbol: "arrow.clockwise", count: nil, selected: false)
                        }
                        .buttonStyle(.plain)
                        .disabled(library.rootURL == nil || library.isLoading)
                    }
                }
                .padding(.horizontal, 8)
                .padding(.bottom, 20)
            }
            .scrollIndicators(.hidden)

            Spacer(minLength: 0)
            HStack(spacing: 8) {
                Circle()
                    .fill(library.isAnalyzing ? Theme.accent : library.analyzedCount > 0 ? Theme.accent.opacity(0.55) : Theme.track)
                    .frame(width: 5, height: 5)
                Text("\(library.analyzedCount)/\(library.items.count) analyzed")
                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 14).padding(.vertical, 10)
            .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
        }
        .background(Theme.panel)
    }

    private func sidebarSection<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title)
                .font(Theme.text(9, weight: 700)).tracking(1.4)
                .foregroundStyle(Theme.dim)
                .padding(.horizontal, 7).padding(.bottom, 2)
            content()
        }
    }

    private func sidebarRow(_ filter: LibraryFilter, count: Int) -> some View {
        Button {
            library.filter = filter
            library.reviewFilters = []
            library.pruneSelection()
        } label: {
            sidebarLabel(filter.title, symbol: filter.symbol, count: count, selected: library.filter == filter)
        }
        .buttonStyle(.plain)
    }

    private func sidebarLabel(_ title: String, symbol: String, count: Int?, selected: Bool) -> some View {
        HStack(spacing: 8) {
            Image(systemName: symbol)
                .font(.system(size: 10, weight: .medium))
                .frame(width: 14)
                .foregroundStyle(selected ? Theme.accent : Theme.dim)
            Text(title).lineLimit(1)
            Spacer(minLength: 4)
            if let count {
                Text("\(count)").font(Theme.ui(9.5)).foregroundStyle(Theme.dim).monospacedDigit()
            }
        }
        .foregroundStyle(selected ? Theme.paper : Theme.label)
        .padding(.horizontal, 7).padding(.vertical, 5)
        .background(selected ? Theme.accent.opacity(0.14) : .clear,
                    in: RoundedRectangle(cornerRadius: 4, style: .continuous))
        .contentShape(Rectangle())
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func cullRow(_ filter: CullFilter, count: Int) -> some View {
        let active = library.reviewFilters.contains(filter)
        return Button {
            if active { library.reviewFilters.remove(filter) } else { library.reviewFilters.insert(filter) }
            library.pruneSelection()
        } label: {
            HStack(spacing: 8) {
                Image(systemName: filter.symbol)
                    .font(.system(size: 10))
                    .frame(width: 14)
                    .foregroundStyle(active ? Theme.warn : Theme.dim)
                Text(filter.title).lineLimit(1)
                Spacer(minLength: 4)
                Text("\(count)").font(Theme.ui(9.5)).foregroundStyle(Theme.dim).monospacedDigit()
            }
            .foregroundStyle(active ? Theme.paper : Theme.label)
            .padding(.horizontal, 7).padding(.vertical, 5)
            .background(active ? Theme.warn.opacity(0.12) : .clear,
                        in: RoundedRectangle(cornerRadius: 4, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }

    // MARK: Centre

    private var centre: some View {
        VStack(spacing: 0) {
            header
            Rectangle().fill(Theme.line).frame(height: 1)
            if let failure = library.cullFailureMessage {
                failureBanner(failure)
            }
            filterBar
            Rectangle().fill(Theme.line).frame(height: 1)
            content
            if !library.selectedURLs.isEmpty {
                selectionBar
            }
        }
    }

    private var header: some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(alignment: .leading, spacing: 1) {
                Text(title)
                    .font(Theme.text(15, weight: 700)).tracking(0.2)
                    .foregroundStyle(Theme.paper)
                Text("\(visible.count) of \(library.items.count) photographs")
                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            }
            Spacer(minLength: 8)
            searchField
            Menu {
                Picker("Sort", selection: $library.sort) {
                    ForEach(LibrarySort.allCases) { sort in
                        Text(sort.title).tag(sort)
                    }
                }
                .pickerStyle(.inline)
                Divider()
                Button("Show Inspector", systemImage: "sidebar.right") {
                    library.inspectorShown.toggle()
                }
                Button("Cull Settings…", systemImage: "slider.horizontal.3") {
                    showingSettings = true
                }
            } label: {
                Image(systemName: "line.3.horizontal.decrease")
                    .font(.system(size: 12, weight: .medium))
                    .frame(width: 26, height: 24)
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .help("Sort and cull settings")
            viewModeControl
            analyzeControl
        }
        .padding(.horizontal, 14).padding(.vertical, 9)
        .background(Theme.panel)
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

    private var searchField: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 10)).foregroundStyle(Theme.dim)
            TextField("Search photographs", text: $library.search)
                .textFieldStyle(.plain)
                .font(Theme.ui(11))
                .focused($searchFocused)
                .onSubmit { gridFocused = true }
            if !library.search.isEmpty {
                Button {
                    library.search = ""
                } label: {
                    Image(systemName: "xmark.circle.fill").font(.system(size: 10))
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
            }
        }
        .padding(.horizontal, 8).padding(.vertical, 5)
        .frame(width: 190)
        .background(Theme.bg, in: RoundedRectangle(cornerRadius: 5, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 5).stroke(Theme.line, lineWidth: 1))
    }

    private var viewModeControl: some View {
        HStack(spacing: 1) {
            ForEach(LibraryViewMode.allCases) { mode in
                Button {
                    viewMode = mode
                } label: {
                    Image(systemName: mode.symbol)
                        .font(.system(size: 11, weight: .medium))
                        .frame(width: 26, height: 22)
                        .background(viewMode == mode ? Theme.card : .clear,
                                    in: RoundedRectangle(cornerRadius: 3))
                }
                .buttonStyle(.plain)
                .foregroundStyle(viewMode == mode ? Theme.paper : Theme.dim)
                .help(mode.title)
            }
            if viewMode == .grid {
                Slider(value: $tileSize, in: 110 ... 260)
                    .frame(width: 72).controlSize(.mini)
                    .help("Thumbnail size")
            }
        }
        .padding(2)
        .background(Theme.bg, in: RoundedRectangle(cornerRadius: 5))
    }

    private var analyzeControl: some View {
        Group {
            if library.isAnalyzing {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text("\(library.cullProgress)/\(library.cullTotal)")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim).monospacedDigit()
                }
                .frame(minWidth: 92)
            } else {
                Menu {
                    Button("Analyze New", systemImage: "sparkle.magnifyingglass") {
                        model.analyzeMediaLibrary(force: false)
                    }
                    Button("Analyze All Again", systemImage: "arrow.clockwise") {
                        model.analyzeMediaLibrary(force: true)
                    }
                    Divider()
                    Button("Regroup Duplicates & Scenes", systemImage: "square.on.square") {
                        model.regroupMediaLibrary()
                    }
                    Button("Reject Blurry Frames", systemImage: "xmark.circle") {
                        library.autoSuggestRejects()
                    }
                    Divider()
                    Button("Cull Settings…", systemImage: "slider.horizontal.3") {
                        showingSettings = true
                    }
                } label: {
                    Label("Analyze", systemImage: "sparkle.magnifyingglass")
                        .font(Theme.ui(10.5, weight: .medium))
                        .padding(.horizontal, 8).padding(.vertical, 5)
                        .background(Theme.accent.opacity(0.16), in: RoundedRectangle(cornerRadius: 5))
                        .foregroundStyle(Theme.accent)
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .disabled(library.rootURL == nil || model.cullEngine == nil)
                .help("Run the OpenPhotoCull analysis on this Library")
            }
        }
    }

    private var filterBar: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 5) {
                chip("All", count: visible.count, active: library.filter == .all && library.reviewFilters.isEmpty,
                     symbol: "square.grid.2x2") {
                    library.filter = .all
                    library.reviewFilters = []
                    library.pruneSelection()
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
                if library.hasReviewFilters || library.search != "" || library.filter != .all {
                    Button("Clear") {
                        library.filter = .all
                        library.reviewFilters = []
                        library.search = ""
                        library.pruneSelection()
                    }
                    .buttonStyle(LibraryTextButton())
                    .padding(.horizontal, 4)
                }
            }
            .padding(.horizontal, 12).padding(.vertical, 7)
        }
        .scrollIndicators(.hidden)
        .background(Theme.panel)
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
            .padding(.horizontal, 8).padding(.vertical, 4)
            .background(active ? tint.opacity(0.14) : Theme.card,
                        in: Capsule(style: .continuous))
            .overlay(Capsule().stroke(active ? tint.opacity(0.55) : Theme.line, lineWidth: 0.7))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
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
        } else if viewMode == .mosaic {
            GeometryReader { geometry in
                ScrollView {
                    MosaicGrid(items: visible, width: max(1, geometry.size.width - 16), displayScale: displayScale,
                               selectedURLs: library.selectedURLs, currentURL: library.currentURL,
                               settings: library.cullSettings,
                               onSelect: select, onOpen: { model.openLibraryPhoto($0) },
                               onDelete: { requestDelete([$0]) },
                               onAnalyze: { model.analyzeMediaItem($0) },
                               onSetFlag: { library.setFlag($0, for: [$1]) },
                               onSetRating: { library.setRating($0, for: [$1]) })
                        .padding(8)
                }
                .scrollIndicators(.hidden)
            }
            .focusable()
            .focused($gridFocused)
            .onKeyPress(phases: [.down, .repeat]) { press in keyboard(press) }
        } else {
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: tileSize), spacing: 4)],
                          spacing: 4) {
                    ForEach(visible) { item in
                        LibraryGridCell(
                            item: item,
                            selected: library.selectedURLs.contains(item.url),
                            current: library.currentURL == item.url,
                            displayScale: displayScale,
                            tileSize: tileSize,
                            settings: library.cullSettings,
                            showsName: true,
                            onSelect: { select(item.url) },
                            onOpen: { model.openLibraryPhoto(item.url) },
                            onDelete: { requestDelete([item.url]) },
                            onAnalyze: { model.analyzeMediaItem(item.url) }
                        )
                    }
                }
                .padding(8)
            }
            .scrollIndicators(.hidden)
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
            Text("Negs reads it and every folder inside it. Nothing is imported, moved or copied.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                .multilineTextAlignment(.center).frame(maxWidth: 380)
            Button("Choose Folder…") { library.chooseRoot() }
                .buttonStyle(LibraryActionButton(kind: .primary))
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyGrid: some View {
        VStack(spacing: 10) {
            Image(systemName: library.hasReviewFilters ? "line.3.horizontal.decrease.circle" : "photo.on.rectangle")
                .font(.system(size: 26, weight: .light)).foregroundStyle(Theme.dim)
            Text(library.hasReviewFilters || !library.search.isEmpty ? "Nothing matches" : "No photographs here")
                .font(Theme.text(15, weight: 700)).foregroundStyle(Theme.paper)
            Text(library.hasReviewFilters
                 ? "Clear a cull filter to see the rest of the Library."
                 : "This folder has no supported photographs.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
            if library.hasReviewFilters {
                Button("Clear Filters") {
                    library.filter = .all
                    library.reviewFilters = []
                    library.search = ""
                }
                .buttonStyle(LibraryActionButton(kind: .secondary))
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

    // MARK: Inspector

    private var inspector: some View {
        VStack(spacing: 0) {
            HStack {
                Text("INSPECTOR")
                    .font(Theme.text(9, weight: 700)).tracking(1.3)
                    .foregroundStyle(Theme.dim)
                Spacer()
                Button {
                    library.inspectorShown = false
                } label: {
                    Image(systemName: "sidebar.right").font(.system(size: 10))
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
                .help("Hide Inspector")
            }
            .padding(.horizontal, 14).padding(.vertical, 11)
            .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }

            if let item = selected {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        LibraryInspectorPreview(file: item.file, missing: item.missing)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(item.file.name)
                                .font(Theme.ui(12, weight: .semibold)).foregroundStyle(Theme.paper)
                                .lineLimit(2).textSelection(.enabled)
                            Text(item.folder).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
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
                        ratingRow(item)
                        flagRow(item)
                        Divider().overlay(Theme.line)
                        metadata(item)
                        if let analysis = item.analysis {
                            Divider().overlay(Theme.line)
                            cullResults(item, analysis)
                        }
                        Divider().overlay(Theme.line)
                        actions(item)
                    }
                    .padding(14)
                }
                .scrollIndicators(.hidden)
            } else {
                VStack(spacing: 9) {
                    Image(systemName: "cursorarrow.click.2")
                        .font(.system(size: 24, weight: .light)).foregroundStyle(Theme.dim)
                    Text("Select a photograph")
                        .font(Theme.ui(11, weight: .medium)).foregroundStyle(Theme.label)
                    Text("P picks · X rejects · U unflags · 0–5 rates · Return develops")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                        .multilineTextAlignment(.center)
                }
                .padding(24)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(Theme.panel)
    }

    private func ratingRow(_ item: LibraryAsset) -> some View {
        HStack(spacing: 4) {
            Text("RATING").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            Spacer()
            ForEach(0 ... 5, id: \.self) { stars in
                Button {
                    library.setRating(stars, for: [item.url])
                } label: {
                    Image(systemName: stars == 0 ? "xmark" : stars <= item.rating ? "star.fill" : "star")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(stars == 0 ? Theme.dim : stars <= item.rating ? Theme.accent : Theme.track)
                }
                .buttonStyle(.plain)
                .help(stars == 0 ? "No Rating" : "\(stars) star\(stars == 1 ? "" : "s")")
            }
        }
    }

    private func flagRow(_ item: LibraryAsset) -> some View {
        HStack(spacing: 5) {
            Text("FLAG").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            Spacer()
            ForEach(LibraryFlag.allCases) { flag in
                Button {
                    library.setFlag(flag, for: [item.url])
                } label: {
                    Label(flag.title, systemImage: flag == .picked ? "flag.fill" : flag == .rejected ? "xmark" : "flag.slash")
                        .labelStyle(.titleAndIcon)
                        .font(Theme.ui(9.5, weight: .medium))
                        .padding(.horizontal, 7).padding(.vertical, 4)
                        .foregroundStyle(item.flag == flag ? Theme.paper : Theme.dim)
                        .background(item.flag == flag ? Theme.accent.opacity(0.18) : Theme.bg,
                                    in: RoundedRectangle(cornerRadius: 4))
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func metadata(_ item: LibraryAsset) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("PHOTOGRAPH").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            infoRow("Folder", item.folder)
            if let modified = item.file.modified {
                infoRow("Modified", modified.formatted(date: .abbreviated, time: .shortened))
            }
            if let size = item.file.size {
                infoRow("Size", ByteCountFormatter.string(fromByteCount: Int64(size), countStyle: .file))
            }
            if let analysis = item.analysis {
                if let width = analysis.pixelWidth, let height = analysis.pixelHeight {
                    infoRow("Pixels", "\(width) × \(height)")
                }
                if let camera = analysis.camera, !camera.isEmpty { infoRow("Camera", camera) }
                if let exposure = exposureText(analysis) { infoRow("Exposure", exposure) }
            }
        }
    }

    private func exposureText(_ analysis: CullAnalysis) -> String? {
        var parts: [String] = []
        if let shutter = analysis.shutterSpeed { parts.append("\(shutter)s") }
        if let aperture = analysis.aperture {
            parts.append("f/\(aperture.formatted(.number.precision(.fractionLength(1))))")
        }
        if let iso = analysis.iso { parts.append("ISO \(iso)") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    private func infoRow(_ title: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(title).font(Theme.ui(9.5)).foregroundStyle(Theme.dim).frame(width: 62, alignment: .leading)
            Text(value).font(Theme.ui(9.5)).foregroundStyle(Theme.label)
                .lineLimit(2).textSelection(.enabled)
            Spacer(minLength: 0)
        }
    }

    private func cullResults(_ item: LibraryAsset, _ analysis: CullAnalysis) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("CULL").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
                Spacer()
                Text(cullBlurIntent(analysis.blur, analysis.subjectFocus).title)
                    .font(Theme.ui(9)).foregroundStyle(Theme.label)
            }
            verdict("Focus", analysis.subjectFocus?.verdict ?? "—",
                    bad: analysis.subjectFocus?.verdict == "BackFocus" || cullIsBlurry(analysis.blur, analysis.subjectFocus, library.cullSettings))
            verdict("Exposure", cullExposureVerdict(analysis.exposure, library.cullSettings),
                    bad: cullHasExposureIssue(analysis.exposure, library.cullSettings))
            if let eyes = analysis.closedEyes {
                verdict("Eyes", eyes.hasClosedEyes ? "Closed" : "Open", bad: eyes.hasClosedEyes)
            }
            if let blur = analysis.blur {
                infoRow("Sharpness", blur.laplacianVariance.formatted(.number.precision(.fractionLength(0))))
            }
            if let group = analysis.duplicateGroupID {
                HStack {
                    Label("Duplicate \(CullDuplicatePalette.label(group))", systemImage: "square.on.square")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.label)
                    Spacer()
                    Button("Pick Best") { model.pickBestMediaDuplicate(item.url) }
                        .buttonStyle(LibraryTextButton())
                }
            }
            if let scene = analysis.sceneGroupID {
                infoRow("Scene", scene.replacingOccurrences(of: "scene-", with: ""))
            }
            if let faces = analysis.faces, !faces.isEmpty {
                infoRow("Faces", "\(faces.count)")
            }
        }
    }

    private func verdict(_ title: String, _ value: String, bad: Bool) -> some View {
        HStack(spacing: 7) {
            Circle().fill(bad ? Theme.warn : Theme.accent).frame(width: 5, height: 5)
            Text(title).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            Spacer()
            Text(value).font(Theme.ui(9.5, weight: .medium))
                .foregroundStyle(bad ? Theme.warn : Theme.label)
        }
    }

    private func actions(_ item: LibraryAsset) -> some View {
        VStack(spacing: 6) {
            Button("Open in Develop") { model.openLibraryPhoto(item.url) }
                .buttonStyle(LibraryActionButton(kind: .primary, fill: true))
                .disabled(item.missing)
            HStack(spacing: 6) {
                Button("Analyze") { model.analyzeMediaItem(item.url) }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
                    .disabled(item.missing || library.isAnalyzing)
                Button("Show in Finder") {
                    NSWorkspace.shared.activateFileViewerSelecting([item.url])
                }
                .buttonStyle(LibraryActionButton(kind: .secondary))
                .disabled(item.missing)
            }
            Button("Move to Trash…") { requestDelete([item.url]) }
                .buttonStyle(LibraryActionButton(kind: .danger))
                .disabled(item.missing || !model.canDelete)
        }
    }

    // MARK: Actions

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
            if library.hasReviewFilters || !library.search.isEmpty || library.filter != .all {
                library.filter = .all; library.reviewFilters = []; library.search = ""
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
    let onSelect: (URL) -> Void
    let onOpen: (URL) -> Void
    let onDelete: (URL) -> Void
    let onAnalyze: (URL) -> Void
    let onSetFlag: (LibraryFlag, URL) -> Void
    let onSetRating: (Int, URL) -> Void

    private var rows: [MosaicRow] {
        let gap: CGFloat = 4
        let target: CGFloat = 186
        var result: [MosaicRow] = []
        var pending: [LibraryAsset] = []
        var sum: CGFloat = 0
        func flush(fill: Bool) {
            guard !pending.isEmpty else { return }
            let gaps = CGFloat(max(0, pending.count - 1)) * gap
            let natural = (max(1, width - gaps)) / max(0.2, sum)
            let height = fill ? min(280, max(110, natural)) : min(target, natural)
            result.append(MosaicRow(id: pending[0].url, items: pending, height: height))
            pending = []; sum = 0
        }
        for item in items {
            pending.append(item)
            sum += max(0.4, item.aspect)
            let gaps = CGFloat(max(0, pending.count - 1)) * gap
            if (max(1, width - gaps)) / max(0.2, sum) <= target {
                flush(fill: true)
            }
        }
        flush(fill: false)
        return result
    }

    var body: some View {
        LazyVStack(spacing: 4) {
            ForEach(rows) { row in
                HStack(spacing: 4) {
                    ForEach(row.items) { item in
                        LibraryMosaicCell(
                            item: item,
                            width: row.height * max(0.4, item.aspect),
                            height: row.height,
                            selected: selectedURLs.contains(item.url),
                            current: currentURL == item.url,
                            displayScale: displayScale,
                            settings: settings,
                            onSelect: { onSelect(item.url) },
                            onOpen: { onOpen(item.url) },
                            onDelete: { onDelete(item.url) },
                            onAnalyze: { onAnalyze(item.url) },
                            onSetFlag: { onSetFlag($0, item.url) },
                            onSetRating: { onSetRating($0, item.url) }
                        )
                    }
                    Spacer(minLength: 0)
                }
            }
        }
    }
}

// MARK: - Cells

private struct LibraryMosaicCell: View {
    let item: LibraryAsset
    let width: CGFloat
    let height: CGFloat
    let selected: Bool
    let current: Bool
    let displayScale: CGFloat
    let settings: CullSettings
    let onSelect: () -> Void
    let onOpen: () -> Void
    let onDelete: () -> Void
    let onAnalyze: () -> Void
    let onSetFlag: (LibraryFlag) -> Void
    let onSetRating: (Int) -> Void

    var body: some View {
        LibraryThumbnail(item: item, displayScale: displayScale, settings: settings, large: max(width, height) > 360)
            .frame(width: width, height: height)
            .overlay { selectionBorder(selected: selected, current: current) }
            .contentShape(Rectangle())
            .onTapGesture(count: 2, perform: onOpen)
            .onTapGesture(perform: onSelect)
            .contextMenu { menu }
            .help(item.file.name)
            .accessibilityLabel(item.file.name)
            .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder private var menu: some View {
        Button("Open in Develop", systemImage: "slider.horizontal.3", action: onOpen)
            .disabled(item.missing)
        Divider()
        Button("Pick", systemImage: "flag.fill") { onSetFlag(.picked) }
        Button("Reject", systemImage: "xmark") { onSetFlag(.rejected) }
        Button("Unflag", systemImage: "flag.slash") { onSetFlag(.none) }
        Menu("Rating") {
            ForEach(0 ... 5, id: \.self) { stars in
                Button(stars == 0 ? "None" : String(repeating: "★", count: stars)) { onSetRating(stars) }
            }
        }
        Divider()
        Button("Analyze", systemImage: "sparkle.magnifyingglass", action: onAnalyze)
            .disabled(item.missing)
        Button("Show in Finder", systemImage: "folder") {
            NSWorkspace.shared.activateFileViewerSelecting([item.url])
        }
        .disabled(item.missing)
        Button("Move to Trash…", systemImage: "trash", role: .destructive, action: onDelete)
            .disabled(item.missing)
    }

}

private struct LibraryGridCell: View {
    let item: LibraryAsset
    let selected: Bool
    let current: Bool
    let displayScale: CGFloat
    let tileSize: Double
    let settings: CullSettings
    let showsName: Bool
    let onSelect: () -> Void
    let onOpen: () -> Void
    let onDelete: () -> Void
    let onAnalyze: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            LibraryThumbnail(item: item, displayScale: displayScale, settings: settings, large: tileSize > 220)
                .aspectRatio(1, contentMode: .fit)
                .overlay { selectionBorder(selected: selected, current: current) }
            if showsName {
                Text(item.file.name)
                    .font(Theme.ui(9)).foregroundStyle(selected ? Theme.paper : Theme.dim)
                    .lineLimit(1).truncationMode(.middle)
                    .padding(.horizontal, 2)
            }
        }
        .contentShape(Rectangle())
        .onTapGesture(count: 2, perform: onOpen)
        .onTapGesture(perform: onSelect)
        .contextMenu {
            Button("Open in Develop", systemImage: "slider.horizontal.3", action: onOpen)
                .disabled(item.missing)
            Button("Analyze", systemImage: "sparkle.magnifyingglass", action: onAnalyze)
                .disabled(item.missing)
            Divider()
            Button("Show in Finder", systemImage: "folder") {
                NSWorkspace.shared.activateFileViewerSelecting([item.url])
            }
            .disabled(item.missing)
            Button("Move to Trash…", systemImage: "trash", role: .destructive, action: onDelete)
                .disabled(item.missing)
        }
        .help(item.file.name)
    }
}

private struct LibraryThumbnail: View {
    let item: LibraryAsset
    let displayScale: CGFloat
    let settings: CullSettings
    let large: Bool
    @State private var image: CGImage?
    @State private var hovered = false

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
            LinearGradient(colors: [.clear, .black.opacity(0.55)], startPoint: .center, endPoint: .bottom)
            VStack {
                HStack(alignment: .top) {
                    flagBadge
                    Spacer(minLength: 2)
                    cullBadges
                }
                Spacer(minLength: 2)
                HStack(alignment: .bottom) {
                    stars
                    Spacer(minLength: 2)
                    if item.analysis?.duplicateGroupID != nil {
                        Image(systemName: "square.on.square")
                            .font(.system(size: 8, weight: .bold))
                            .foregroundStyle(Theme.paper.opacity(0.85))
                    }
                }
            }
            .padding(5)
            if item.flag == .rejected {
                Rectangle().fill(Theme.bg.opacity(0.42))
            }
            if hovered {
                Rectangle().stroke(Theme.paper.opacity(0.28), lineWidth: 1)
            }
        }
        .clipped()
        .onHover { hovered = $0 }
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

    private var stars: some View {
        HStack(spacing: 1.5) {
            if item.rating == 0 {
                Text("—").font(Theme.ui(7.5)).foregroundStyle(Theme.paper.opacity(0.6))
            } else {
                ForEach(1 ... item.rating, id: \.self) { _ in
                    Image(systemName: "star.fill")
                        .font(.system(size: 7.5))
                        .foregroundStyle(Theme.accent)
                }
            }
        }
    }
}

private func cullDuplicateColor(_ index: Int) -> Color {
    let color = CullDuplicatePalette.colors[max(0, min(CullDuplicatePalette.colors.count - 1, index))]
    return Color(.sRGB,
                 red: Double((color >> 16) & 0xFF) / 255,
                 green: Double((color >> 8) & 0xFF) / 255,
                 blue: Double(color & 0xFF) / 255)
}

private func selectionBorder(selected: Bool, current: Bool) -> some View {
    Rectangle()
        .strokeBorder(selected || current ? Theme.select : Theme.line.opacity(0.5),
                      lineWidth: selected || current ? 2 : 0.5)
}

private struct LibraryInspectorPreview: View {
    let file: PhotoFile
    let missing: Bool
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 4).fill(Theme.film)
            if missing {
                VStack(spacing: 5) {
                    Image(systemName: "externaldrive.badge.exclamationmark")
                        .font(.system(size: 22, weight: .light))
                    Text("File not found").font(Theme.ui(9))
                }
                .foregroundStyle(Theme.warn)
            } else if let image {
                Image(decorative: image, scale: 2).resizable().scaledToFit().padding(4)
            } else {
                ProgressView().controlSize(.small).tint(Theme.dim)
            }
        }
        .frame(height: 190)
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(Theme.line, lineWidth: 0.7))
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

// MARK: - Settings

private struct CullSettingsSheet: View {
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

private struct LibraryActionButton: ButtonStyle {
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

private struct LibraryTextButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.ui(10, weight: .medium))
            .foregroundStyle(configuration.isPressed ? Theme.accent : Theme.label)
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Rectangle())
    }
}

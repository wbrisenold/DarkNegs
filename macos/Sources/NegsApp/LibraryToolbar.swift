import AppKit
import SwiftUI

/// The Library's top bar: title, add menu, search, filter toggle, review,
/// view mode, inspector and the analyze menu. One place for header chrome;
/// the workspace owns the state these controls write.
struct LibraryToolbar: View {
    @Bindable var library: MediaLibrary
    let model: EditorModel
    let title: String
    let visibleCount: Int
    @Binding var viewMode: LibraryViewMode
    @Binding var tileSize: Double
    @Binding var showingFilters: Bool
    @Binding var showingSettings: Bool
    var searchFocused: FocusState<Bool>.Binding
    let onReview: () -> Void
    let onImport: (_ parent: String?) -> Void
    let onNewFolder: (_ parent: String?) -> Void
    let focusGrid: () -> Void
    let focusGridIfSearchIsIdle: () -> Void

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .center, spacing: 8) {
                headerTitle
                Spacer(minLength: 6)
                addMenu
                sortControl
                searchField()
                filterControl
                reviewControl
                viewModeControl()
                inspectorControl
                analyzeControl
            }
            HStack(alignment: .center, spacing: 6) {
                headerTitle
                Spacer(minLength: 3)
                searchField(width: 112)
                filterControl
                reviewControl
                viewModeControl(showSize: false)
                compactMenu
            }
        }
        .padding(.horizontal, 12)
        .frame(height: 46)
        .background(Theme.panel)
    }

    private var headerTitle: some View {
        HStack(spacing: 7) {
            Text(title)
                .font(Theme.ui(13, weight: .semibold)).tracking(-0.1)
                .foregroundStyle(Theme.paper)
                .lineLimit(1)
                .layoutPriority(1)
            Text("· \(visibleCount)")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim).monospacedDigit()
                .fixedSize()
        }
    }

    private var addMenu: some View {
        Menu {
            LibraryAddActions(
                presentation: .menu,
                hasRoot: library.rootURL != nil,
                isImporting: library.isImporting,
                importPhotos: { onImport(library.folderFilter) },
                newFolder: { onNewFolder(library.folderFilter) })
            Divider()
            Button("Choose Library Folder…", systemImage: "folder") {
                library.chooseRoot()
            }
            Button("Rescan", systemImage: "arrow.clockwise") {
                Task { await library.scan() }
            }
            .disabled(library.rootURL == nil || library.isLoading)
        } label: {
            Image(systemName: "plus")
                .font(.system(size: 11, weight: .semibold))
                .frame(width: 28, height: 28)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .foregroundStyle(Theme.label)
        .help("Add to Library")
    }

    private var compactMenu: some View {
        Menu {
            LibraryAddActions(
                presentation: .menu,
                hasRoot: library.rootURL != nil,
                isImporting: library.isImporting,
                importPhotos: { onImport(library.folderFilter) },
                newFolder: { onNewFolder(library.folderFilter) })
            Divider()
            Button("Choose Library Folder…", systemImage: "folder") {
                library.chooseRoot()
            }
            Button("Rescan", systemImage: "arrow.clockwise") {
                Task { await library.scan() }
            }
            .disabled(library.rootURL == nil || library.isLoading)
            Divider()
            Picker("Sort", selection: $library.sort) {
                ForEach(LibrarySort.allCases) { sort in
                    Text(sort.title).tag(sort)
                }
            }
            .pickerStyle(.inline)
            Divider()
            Button("Analyze New", systemImage: "sparkle.magnifyingglass") {
                model.analyzeMediaLibrary(force: false)
            }
            .disabled(library.rootURL == nil || model.cullEngine == nil)
            Button("Analyze All Again", systemImage: "arrow.clockwise") {
                model.analyzeMediaLibrary(force: true)
            }
            .disabled(library.rootURL == nil || model.cullEngine == nil)
            Button("Reject Blurry Frames", systemImage: "xmark.circle") {
                library.autoSuggestRejects()
            }
            Divider()
            Button(library.inspectorShown ? "Hide Inspector" : "Show Inspector",
                   systemImage: "sidebar.right") {
                library.inspectorShown.toggle()
            }
            Button("Cull Settings…", systemImage: "slider.horizontal.3") {
                showingSettings = true
            }
        } label: {
            Image(systemName: "ellipsis")
                .font(.system(size: 11, weight: .semibold))
                .frame(width: 28, height: 28)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .foregroundStyle(Theme.label)
        .help("More")
    }

    private var sortControl: some View {
        Menu {
            Picker("Sort", selection: $library.sort) {
                ForEach(LibrarySort.allCases) { sort in
                    Text(sort.title).tag(sort)
                }
            }
            .pickerStyle(.inline)
            Divider()
            Button("Cull Settings…", systemImage: "slider.horizontal.3") {
                showingSettings = true
            }
            Button("Regroup Duplicates & Scenes", systemImage: "square.on.square") {
                model.regroupMediaLibrary()
            }
        } label: {
            HStack(spacing: 5) {
                Image(systemName: "arrow.up.arrow.down").font(.system(size: 9, weight: .semibold))
                Text(library.sort.title).font(Theme.ui(10, weight: .medium)).lineLimit(1)
                Image(systemName: "chevron.down").font(.system(size: 8, weight: .semibold))
            }
            .foregroundStyle(Theme.label)
            .padding(.horizontal, 9).frame(height: 28)
            .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
        }
        .menuStyle(.borderlessButton)
        .menuIndicator(.hidden)
        .fixedSize()
        .help("Sort")
    }

    private var filterControl: some View {
        Button {
            showingFilters.toggle()
            focusGridIfSearchIsIdle()
        } label: {
            Image(systemName: "line.3.horizontal.decrease")
                .font(.system(size: 11, weight: .medium))
                .frame(width: 28, height: 28)
                .background(showingFilters || library.hasBrowseFilter ? Theme.card : .clear,
                            in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6)
                    .stroke(library.hasBrowseFilter ? Theme.accent.opacity(0.5) : Theme.line.opacity(0.7), lineWidth: 0.6))
        }
        .buttonStyle(.plain)
        .foregroundStyle(library.hasBrowseFilter ? Theme.accent : Theme.label)
        .help("Filters")
    }

    private var reviewControl: some View {
        Button {
            onReview()
        } label: {
            Image(systemName: "rectangle.stack")
                .font(.system(size: 11, weight: .medium))
                .frame(width: 28, height: 28)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
        }
        .buttonStyle(.plain)
        .foregroundStyle(Theme.label)
        .disabled(visibleCount == 0)
        .help("Review photographs (R)")
    }

    private var inspectorControl: some View {
        Button {
            library.inspectorShown.toggle()
        } label: {
            Image(systemName: "sidebar.right")
                .font(.system(size: 11, weight: .medium))
                .frame(width: 28, height: 28)
                .background(library.inspectorShown ? Theme.card : .clear,
                            in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line.opacity(0.7), lineWidth: 0.6))
        }
        .buttonStyle(.plain)
        .foregroundStyle(library.inspectorShown ? Theme.paper : Theme.dim)
        .help(library.inspectorShown ? "Hide Inspector" : "Show Inspector")
    }

    private func searchField(width: CGFloat = 168) -> some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 9.5, weight: .medium)).foregroundStyle(Theme.dim)
            TextField("Search", text: $library.search)
                .textFieldStyle(.plain)
                .font(Theme.ui(10.5))
                .focused(searchFocused)
                .onSubmit { focusGrid() }
            if !library.search.isEmpty {
                Button {
                    library.search = ""
                } label: {
                    Image(systemName: "xmark.circle.fill").font(.system(size: 10))
                }
                .buttonStyle(.plain).foregroundStyle(Theme.dim)
            }
        }
        .padding(.horizontal, 8)
        .frame(width: width, height: 28)
        .background(Theme.bg, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.7))
    }

    private func viewModeControl(showSize: Bool = true) -> some View {
        HStack(spacing: 1) {
            ForEach(LibraryViewMode.allCases) { mode in
                Button {
                    viewMode = mode
                } label: {
                    Image(systemName: mode.symbol)
                        .font(.system(size: 10.5, weight: .medium))
                        .frame(width: 25, height: 24)
                        .background(viewMode == mode ? Theme.panel : .clear,
                                    in: RoundedRectangle(cornerRadius: 4.5, style: .continuous))
                }
                .buttonStyle(.plain)
                .foregroundStyle(viewMode == mode ? Theme.paper : Theme.dim)
                .help(mode.title)
            }
            if viewMode == .grid, showSize {
                Rectangle().fill(Theme.line).frame(width: 1, height: 13)
                Slider(value: $tileSize, in: 110 ... 260)
                    .frame(width: 54).controlSize(.mini)
                    .help("Thumbnail size")
            }
        }
        .padding(2)
        .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
    }

    private var analyzeControl: some View {
        Group {
            if library.isAnalyzing {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.mini)
                    Text("\(library.cullProgress)/\(library.cullTotal)")
                        .font(Theme.ui(9)).foregroundStyle(Theme.dim).monospacedDigit()
                }
                .frame(minWidth: 88)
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
                        .font(Theme.ui(10, weight: .medium))
                        .padding(.horizontal, 8).frame(height: 28)
                        .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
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
}

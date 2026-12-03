import AppKit
import SwiftUI

/// The Library: one catalog, the folders the photographs live in, hand-made
/// collections, review filters, a grid and a metadata inspector — sidebar,
/// grid and inspector, on Negs's own catalog and `.negs` sidecars.
struct LibraryWorkspaceView: View {
    let model: EditorModel
    @Bindable private var library: PhotoLibrary
    @AppStorage("negs.library.thumbnailSize") private var thumbnailSize = 168.0
    @AppStorage("negs.library.showInspector") private var showInspector = true
    @State private var searchText = ""
    @State private var showingInspector = true
    @State private var collectionEditor: CollectionEditor?
    @State private var pendingTransfer: PendingTransfer?
    @FocusState private var gridFocused: Bool
    @Environment(\.displayScale) private var displayScale

    init(model: EditorModel) {
        self.model = model
        _library = Bindable(wrappedValue: model.photoLibrary)
    }

    private var photos: [LibraryPhoto] {
        library.filteredPhotos()
    }

    /// Hand-made collections only: the catalog's folder-mirror albums are legacy.
    private var collections: [LibraryAlbum] {
        library.albums.filter { $0.sourceFolderID == nil }
    }

    private var selectedURLs: Set<URL> {
        library.selectedURLs
    }

    private var selected: LibraryPhoto? {
        library.selectedPhoto
    }

    private var title: String {
        if let album = library.albums.first(where: { $0.id == library.selectedAlbumID }) { return album.name }
        if let folder = library.folders.first(where: { $0.id == library.selectedFolderID }) { return folder.name }
        if library.filter != .all { return library.filter.title }
        return "All Photos"
    }

    var body: some View {
        HStack(spacing: 0) {
            sidebar
                .frame(width: 216)
            Divider()
            center
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            if showingInspector {
                Divider()
                inspector
                    .frame(width: 286)
            }
        }
        .background(Theme.bg)
        .font(Theme.ui(12))
        .preferredColorScheme(.dark)
        .task {
            model.attachLibraryStore()
            await library.load()
            // Ratings and flags are each photograph's own, as Edit keeps them.
            await library.reloadMetadata()
            // The Library is one flat catalog: folders and collections scope it,
            // projects do not.
            library.selectedProjectID = nil
            if library.selectedFolderID == nil, library.selectedAlbumID == nil { library.selectReviewFilter(.all) }
        }
        .onAppear { showingInspector = showInspector }
        .onChange(of: showingInspector) { _, value in showInspector = value }
        .alert(pendingTransfer?.title ?? "Change collection?", isPresented: Binding(
            get: { pendingTransfer != nil },
            set: { if !$0 { pendingTransfer = nil } }
        ), presenting: pendingTransfer) { transfer in
            Button("Cancel", role: .cancel) { pendingTransfer = nil }
            Button(transfer.moving ? "Move" : "Add") {
                if transfer.moving {
                    library.move(Set(transfer.urls), from: transfer.sourceID, to: transfer.targetID)
                } else {
                    library.addToBin(library.photos.filter { transfer.urls.contains($0.file.url) }, binID: transfer.targetID)
                }
                pendingTransfer = nil
            }
        } message: { transfer in
            Text(transfer.message)
        }
        .sheet(item: $collectionEditor) { editor in
            CollectionEditorSheet(editor: editor) { name in
                if let target = editor.target {
                    library.renameCategory(target.id, to: name)
                } else if let id = library.createAlbum(named: name, parentID: editor.parentID) {
                    if !selectedURLs.isEmpty {
                        library.addToBin(library.photos.filter { selectedURLs.contains($0.file.url) }, binID: id)
                    }
                }
            }
        }
    }

    // MARK: Sidebar

    private var sidebar: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                section("LIBRARY") {
                    row("All Photos", "square.grid.2x2", count: scopedPhotos.count,
                        selected: library.selectedFolderID == nil && library.filter == .all)
                    {
                        library.selectedFolderID = nil
                        library.selectReviewFilter(.all)
                    }
                    ForEach(LibraryFilter.allCases.filter { $0 != .all && $0 != .missing }) { filter in
                        row(filter.title, filter.symbol, count: scopedPhotos.filter { $0.matches(filter) }.count,
                            selected: library.filter == filter)
                        {
                            library.selectedFolderID = nil
                            library.selectReviewFilter(filter)
                        }
                    }
                }

                section("FOLDERS", action: "Add Folder…", actionSymbol: "folder.badge.plus", perform: importFolder) {
                    if library.folders.isEmpty {
                        prompt("Folders you add appear here. Originals stay where they are.")
                    }
                    ForEach(library.folders) { folder in
                        row(folder.name, "folder", count: count(in: folder),
                            selected: library.selectedFolderID == folder.id)
                        {
                            library.selectedAlbumID = nil
                            library.filter = .all
                            library.selectedFolderID = folder.id
                        }
                        .help(folder.path)
                    }
                }

                section("COLLECTIONS", action: "New Collection…", actionSymbol: "plus", perform: newCollection) {
                    if collections.isEmpty {
                        prompt("Portfolio, then folders inside it for Events, Portraits, and so on.")
                    }
                    ForEach(collectionRows, id: \.album.id) { entry in
                        row(entry.album.name, entry.depth == 0 ? "rectangle.stack" : "folder",
                            count: count(in: entry.album),
                            selected: library.selectedAlbumID == entry.album.id)
                        {
                            library.selectedFolderID = nil
                            library.filter = .all
                            // A second click on the selected collection returns to the whole Library.
                            library.selectedAlbumID = library.selectedAlbumID == entry.album.id ? nil : entry.album.id
                        }
                        .padding(.leading, CGFloat(entry.depth) * 14)
                        .contextMenu {
                            if entry.depth == 0 {
                                Button("New Folder…", systemImage: "folder.badge.plus") {
                                    collectionEditor = CollectionEditor(parentID: entry.album.id)
                                }
                            }
                            Button("Rename…", systemImage: "pencil") {
                                collectionEditor = CollectionEditor(target: entry.album, name: entry.album.name)
                            }
                            Divider()
                            Button(entry.depth == 0 ? "Delete Collection" : "Delete Folder",
                                   systemImage: "trash", role: .destructive) {
                                library.deleteAlbum(entry.album.id)
                            }
                        }
                    }
                }
            }
            .padding(12)
        }
        .background(Theme.panel)
    }

    private func section(
        _ title: String,
        action: String? = nil,
        actionSymbol: String = "plus",
        perform: (() -> Void)? = nil,
        @ViewBuilder content: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack {
                Text(title).font(Theme.text(9.5, weight: 700)).tracking(1.2).foregroundStyle(Theme.dim)
                Spacer(minLength: 4)
                if let action, let perform {
                    Button(action: perform) {
                        Label(action, systemImage: actionSymbol).labelStyle(.iconOnly)
                    }
                    .buttonStyle(WordActionStyle())
                    .help(action)
                }
            }
            .padding(.horizontal, 6)
            content()
        }
    }

    private func row(_ title: String, _ symbol: String, count: Int, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 7) {
                Image(systemName: symbol).frame(width: 14).font(.system(size: 10))
                Text(title).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 4)
                Text("\(count)").font(Theme.ui(9.5)).monospacedDigit().foregroundStyle(Theme.dim)
            }
            .padding(.horizontal, 7).padding(.vertical, 5)
            .foregroundStyle(selected ? Theme.paper : Theme.label)
            .background(selected ? Theme.accent.opacity(0.18) : .clear,
                        in: RoundedRectangle(cornerRadius: 5, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(title), \(count) photos")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private func prompt(_ text: String) -> some View {
        Text(text)
            .font(Theme.ui(10)).foregroundStyle(Theme.dim)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, 7).padding(.vertical, 2)
    }

    // MARK: Center

    private var center: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if !library.loaded {
                ProgressView("Loading Library…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if photos.isEmpty {
                emptyState
            } else {
                ScrollView {
                    grid.padding(16)
                }
                .focusable()
                .focused($gridFocused)
                .onKeyPress(characters: CharacterSet(charactersIn: "pxuPXU012345")) { press in
                    guard let photo = selected, !photo.missing else { return .ignored }
                    switch press.characters.lowercased() {
                    case "p": library.setFlag(.picked)
                    case "x": library.setFlag(.rejected)
                    case "u": library.setFlag(.none)
                    case "0" ... "5": if let rating = Int(press.characters) { library.setRating(rating) }
                    default: return .ignored
                    }
                    return .handled
                }
            }
        }
    }

    private var header: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(Theme.text(17, weight: 600)).foregroundStyle(Theme.paper).lineLimit(1)
                Text("\(photos.count) photos · \(selectedURLs.count) selected")
                    .font(Theme.ui(10)).foregroundStyle(Theme.dim).monospacedDigit()
            }
            Spacer(minLength: 8)
            TextField("Search all photos", text: $searchText)
                .textFieldStyle(.roundedBorder).controlSize(.small).frame(width: 150)
                .onChange(of: searchText) { _, value in library.searchText = value }
            Menu {
                ForEach(LibrarySort.allCases) { sort in
                    Button {
                        library.sort = sort
                    } label: {
                        if library.sort == sort { Label(sort.title, systemImage: "checkmark") } else { Text(sort.title) }
                    }
                }
            } label: {
                Label(library.sort.title, systemImage: "arrow.up.arrow.down")
            }
            .menuStyle(.borderlessButton).fixedSize().controlSize(.small)
            Button { importFolder() } label: {
                Label("Add Folder", systemImage: "folder.badge.plus")
            }
            .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            Button { showingInspector.toggle() } label: {
                Image(systemName: "sidebar.trailing")
                    .foregroundStyle(showingInspector ? Theme.paper : Theme.dim)
            }
            .buttonStyle(WordActionStyle())
            .help(showingInspector ? "Hide photo details" : "Show photo details")
        }
        .controlSize(.small)
        .padding(.horizontal, 16).padding(.vertical, 10)
        .background(Theme.panel)
    }

    private var emptyState: some View {
        VStack(spacing: 10) {
            Image(systemName: "photo.on.rectangle.angled").font(.system(size: 30, weight: .light)).foregroundStyle(Theme.dim)
            Text(library.photos.isEmpty ? "No photos yet" : "No photos match").font(Theme.text(17, weight: 500))
            Text(library.photos.isEmpty
                ? "Add a folder. Negs reads the photographs where they are and never moves them."
                : "Clear the search or choose All Photos.")
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
            if library.photos.isEmpty {
                Button("Add Folder…") { importFolder() }.buttonStyle(StudioActionButtonStyle(kind: .primary))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var grid: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: thumbnailSize), spacing: 12)], spacing: 16) {
            ForEach(photos) { photo in
                LibraryCard(
                    photo: photo,
                    selected: selectedURLs.contains(photo.file.url),
                    isActive: photo.file.url == library.selectedPhotoURL,
                    size: thumbnailSize,
                    displayScale: displayScale,
                    onSelect: {
                        if !searchText.isEmpty {
                            reveal(photo)
                            return
                        }
                        let mode: LibrarySelectionMode = NSEvent.modifierFlags.contains(.shift) ? .range
                            : NSEvent.modifierFlags.contains(.command) ? .additive : .single
                        _ = LibraryWorkflow.perform(.select(photo.file.url, mode), in: library)
                        gridFocused = true
                    },
                    onOpen: { model.openLibraryPhoto(photo.file.url) }
                )
            }
        }
    }

    // MARK: Inspector

    private var inspector: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text("Photo Details").font(Theme.text(15, weight: 600)).foregroundStyle(Theme.paper)
                if let photo = selected {
                    LibraryInspectorPreview(file: photo.file)
                    Text(photo.file.name).font(Theme.text(14, weight: 600)).foregroundStyle(Theme.paper)
                        .textSelection(.enabled).lineLimit(3)
                    detail("Folder", library.folders.first { $0.id == photo.folderID }?.name ?? "—")
                    detail("Format", photo.file.url.pathExtension.uppercased())
                    detail("Size", photo.file.size.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) } ?? "—")
                    if photo.missing {
                        Label("Original is offline", systemImage: "externaldrive.badge.exclamationmark")
                            .font(Theme.ui(10)).foregroundStyle(Theme.warn)
                    }
                    Divider()
                    Text("RATING").font(Theme.text(9.5, weight: 700)).tracking(1).foregroundStyle(Theme.dim)
                    HStack(spacing: 3) {
                        ForEach(1 ... 5, id: \.self) { score in
                            Button { library.setRating(score) } label: {
                                Image(systemName: score <= photo.rating ? "star.fill" : "star")
                                    .foregroundStyle(score <= photo.rating ? Theme.accent : Theme.dim)
                            }.buttonStyle(WordActionStyle()).help("Rate \(score) stars")
                        }
                        Button { library.setRating(0) } label: { Image(systemName: "xmark.circle") }
                            .buttonStyle(WordActionStyle()).help("Clear rating")
                    }
                    Divider()
                    Text("FLAG").font(Theme.text(9.5, weight: 700)).tracking(1).foregroundStyle(Theme.dim)
                    HStack(spacing: 6) {
                        flagButton("Pick", "flag.fill", active: photo.flag == .picked, color: .green) {
                            library.setFlag(photo.flag == .picked ? .none : .picked)
                        }
                        flagButton("Reject", "xmark.circle", active: photo.flag == .rejected, color: .red) {
                            library.setFlag(photo.flag == .rejected ? .none : .rejected)
                        }
                    }
                    if let cull = photo.cull, !cull.failed {
                        Divider()
                        Text("AI CULL").font(Theme.text(9.5, weight: 700)).tracking(1).foregroundStyle(Theme.dim)
                        detail("Score", "\(cull.score) / 100")
                        ForEach(cull.reasons.prefix(4), id: \.self) { reason in
                            Text("· \(reason)").font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    Divider()
                    if !selectedURLs.isEmpty {
                        Menu("Move to Folder") {
                            let folders = collectionRows.filter { $0.depth > 0 }
                            if folders.isEmpty {
                                Text("Create a folder inside a collection first.")
                            }
                            ForEach(folders, id: \.album.id) { entry in
                                Button(qualifiedName(entry.album)) {
                                    requestTransfer(urls: Array(selectedURLs), sourceID: library.selectedAlbumID,
                                                    targetID: entry.album.id, moving: true)
                                }
                            }
                        }
                        .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                        .disabled(collectionRows.allSatisfy { $0.depth == 0 })

                        Menu("Add to Collection") {
                            ForEach(collectionRows, id: \.album.id) { entry in
                                Button(qualifiedName(entry.album)) {
                                    requestTransfer(urls: Array(selectedURLs), sourceID: library.selectedAlbumID,
                                                    targetID: entry.album.id, moving: false)
                                }
                            }
                            Divider()
                            Button("New Collection…") { collectionEditor = CollectionEditor() }
                        }
                        .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                    }
                    Button("Open in Darkroom") { model.openLibraryPhoto(photo.file.url) }
                        .buttonStyle(StudioActionButtonStyle(kind: .primary))
                        .disabled(photo.missing)
                } else {
                    Text("Select a photograph to see its details.")
                        .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                }
            }
            .padding(14)
        }
        .background(Theme.panel)
    }

    private func detail(_ label: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(label).foregroundStyle(Theme.dim).frame(width: 60, alignment: .leading)
            Text(value).frame(maxWidth: .infinity, alignment: .trailing)
                .multilineTextAlignment(.trailing).textSelection(.enabled)
        }
        .font(Theme.ui(10.5)).foregroundStyle(Theme.label)
    }

    private func flagButton(_ title: String, _ symbol: String, active: Bool, color: Color, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label(title, systemImage: symbol)
                .foregroundStyle(active ? color : Theme.dim)
        }
        .buttonStyle(StudioActionButtonStyle(kind: active ? .primary : .secondary))
    }

    // MARK: Actions

    /// Filters, counts, and moves all act inside the selected collection.
    private var scopedPhotos: [LibraryPhoto] {
        if let albumID = library.selectedAlbumID {
            let ids = library.collectionIDs(in: albumID)
            return library.photos.filter { !$0.albumIDs.isDisjoint(with: ids) }
        }
        if let folderID = library.selectedFolderID {
            return library.photos.filter { $0.folderID == folderID && $0.removedFromFolder != true }
        }
        return library.photos
    }

    private func count(in folder: LibraryFolder) -> Int {
        library.photos.filter { $0.folderID == folder.id && $0.removedFromFolder != true }.count
    }

    private func count(in album: LibraryAlbum) -> Int {
        let ids = library.collectionIDs(in: album.id)
        return library.photos.filter { !$0.albumIDs.isDisjoint(with: ids) }.count
    }

    /// Collections at depth 0, each followed by the folders inside it.
    private var collectionRows: [(album: LibraryAlbum, depth: Int)] {
        let children = Dictionary(grouping: collections.filter { $0.parentID != nil }) { $0.parentID! }
        let roots = collections.filter { $0.parentID == nil }
        var rows: [(LibraryAlbum, Int)] = []
        func walk(_ parent: UUID?, _ depth: Int) {
            let level = parent.map { children[$0] ?? [] } ?? roots
            for album in level.sorted(by: { $0.name.localizedStandardCompare($1.name) == .orderedAscending }) {
                rows.append((album, depth))
                walk(album.id, depth + 1)
            }
        }
        walk(nil, 0)
        return rows
    }

    /// A search hit opens where the photograph lives, inside its folder and
    /// collection, instead of leaving the user in a flat result list.
    private func reveal(_ photo: LibraryPhoto) {
        let homes = photo.albumIDs.compactMap { id in collections.first { $0.id == id } }
        let target = homes.max { depth(of: $0) < depth(of: $1) }
        searchText = ""
        library.searchText = ""
        library.filter = .all
        library.selectedFolderID = target == nil ? photo.folderID : nil
        library.selectedAlbumID = target?.id
        _ = LibraryWorkflow.perform(.select(photo.file.url, .single), in: library)
        gridFocused = true
    }

    private func depth(of album: LibraryAlbum) -> Int {
        var depth = 0
        var current = album
        while let parentID = current.parentID,
              let parent = library.albums.first(where: { $0.id == parentID }), depth < 16 {
            depth += 1
            current = parent
        }
        return depth
    }

    /// A move inside one collection happens at once; anything that crosses
    /// collections is confirmed in words first.
    private func requestTransfer(urls: [URL], sourceID: UUID?, targetID: UUID, moving: Bool) {
        guard !urls.isEmpty,
              let target = library.albums.first(where: { $0.id == targetID }) else { return }
        let sourceRoot = sourceID.map { library.collectionRootID(of: $0) }
            ?? library.photos.first { urls.contains($0.file.url) }?
                .albumIDs.first.map { library.collectionRootID(of: $0) }
        let targetRoot = library.collectionRootID(of: targetID)
        if sourceRoot == nil || sourceRoot == targetRoot {
            if moving {
                library.move(Set(urls), from: sourceID, to: targetID)
            } else {
                library.addToBin(library.photos.filter { urls.contains($0.file.url) }, binID: targetID)
            }
            return
        }
        let sourceName = library.albums.first { $0.id == sourceRoot }?.name ?? "this collection"
        let targetName = library.albums.first { $0.id == targetRoot }?.name ?? "another collection"
        let count = urls.count
        let photos = "\(count) photo\(count == 1 ? "" : "s")"
        pendingTransfer = PendingTransfer(
            urls: urls, sourceID: sourceID, targetID: targetID, moving: moving,
            title: moving ? "Move to another collection?" : "Add to another collection?",
            message: moving
                ? "\(photos) will leave \(sourceName) and move into \(targetName) → \(target.name)."
                : "\(photos) will also appear in \(targetName) → \(target.name). \(sourceName) keeps them."
        )
    }

    private func qualifiedName(_ album: LibraryAlbum) -> String {
        guard album.parentID != nil else { return album.name }
        let root = library.collectionRootID(of: album.id)
        let rootName = library.albums.first { $0.id == root }?.name ?? ""
        return rootName.isEmpty ? album.name : "\(rootName) · \(album.name)"
    }

    private func importFolder() {
        let panel = NSOpenPanel()
        panel.title = "Add Folder to the Library"
        panel.prompt = "Add"
        panel.message = "Photographs stay in the folder you choose."
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = true
        panel.begin { response in
            guard response == .OK else { return }
            Task { await library.importFolders(panel.urls) }
        }
    }

    private func newCollection() {
        collectionEditor = CollectionEditor()
    }
}

enum LibrarySelectionMode: Equatable {
    case single
    case range
    case additive
}

/// The single place a grid click becomes a selection intent.
@MainActor enum LibraryWorkflow {
    static func perform(_ intent: Intent, in library: PhotoLibrary) {
        switch intent {
        case let .select(url, mode):
            let order = library.filteredPhotos().map(\.file.url)
            guard order.contains(url) else { return }
            library.selectGridPhoto(url, extending: mode == .range, toggling: mode == .additive, in: order)
        }
    }

    enum Intent {
        case select(URL, LibrarySelectionMode)
    }
}

private struct PendingTransfer: Identifiable {
    let id = UUID()
    let urls: [URL]
    let sourceID: UUID?
    let targetID: UUID
    let moving: Bool
    let title: String
    let message: String
}

private struct CollectionEditor: Identifiable {
    let id = UUID()
    var target: LibraryAlbum?
    var parentID: UUID?
    var name = ""
}

private struct CollectionEditorSheet: View {
    let editor: CollectionEditor
    let commit: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var name: String

    init(editor: CollectionEditor, commit: @escaping (String) -> Void) {
        self.editor = editor
        self.commit = commit
        _name = State(initialValue: editor.name)
    }

    private var title: String {
        if editor.target != nil { return "Rename" }
        return editor.parentID == nil ? "New Collection" : "New Folder"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(Theme.text(15, weight: 600))
            TextField(editor.parentID == nil ? "Collection name" : "Folder name", text: $name)
                .textFieldStyle(.roundedBorder).frame(width: 300)
            Text(editor.parentID == nil
                ? "A collection holds related folders. Nothing on disk moves."
                : "This folder sits inside its collection, for example Events or Portraits.")
                .font(Theme.ui(10)).foregroundStyle(Theme.dim)
                .fixedSize(horizontal: false, vertical: true).frame(width: 300, alignment: .leading)
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button(editor.target != nil ? "Rename" : "Create") {
                    let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !trimmed.isEmpty else { return }
                    commit(trimmed)
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
                .disabled(name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(20)
        .background(Theme.panel)
        .preferredColorScheme(.dark)
    }
}

private struct LibraryCard: View {
    let photo: LibraryPhoto
    let selected: Bool
    let isActive: Bool
    let size: CGFloat
    let displayScale: CGFloat
    let onSelect: () -> Void
    let onOpen: () -> Void
    @State private var image: CGImage?
    @State private var hovered = false

    private var request: (PhotoFile, PhotoThumbnails.Size) {
        (photo.file, .grid(points: size, scale: displayScale))
    }

    var body: some View {
        Button(action: onSelect) {
            VStack(alignment: .leading, spacing: 4) {
                ZStack {
                    RoundedRectangle(cornerRadius: 4).fill(Theme.film)
                    if let image {
                        Image(decorative: image, scale: 2).resizable().scaledToFit().padding(4)
                    } else if photo.missing {
                        Text("Offline").font(Theme.text(14, italic: true)).foregroundStyle(Theme.warn)
                    } else {
                        Image(systemName: "photo").font(.system(size: 15)).foregroundStyle(Theme.dim)
                    }
                }
                .frame(maxWidth: .infinity).frame(height: size)
                .overlay(alignment: .topTrailing) {
                    if photo.flag == .picked {
                        Image(systemName: "flag.fill").font(.system(size: 10)).foregroundStyle(.green).padding(6)
                    } else if photo.flag == .rejected {
                        Image(systemName: "xmark.circle.fill").font(.system(size: 10)).foregroundStyle(.red).padding(6)
                    }
                }
                .overlay(alignment: .topLeading) {
                    if selected {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.system(size: 12, weight: .semibold))
                            .symbolRenderingMode(.palette)
                            .foregroundStyle(Theme.onAccent, Theme.accent)
                            .padding(6)
                    }
                }
                .overlay {
                    RoundedRectangle(cornerRadius: 4)
                        .strokeBorder(selected || isActive ? Theme.accent : Theme.line,
                                      lineWidth: selected || isActive ? 1.4 : 0.6)
                }
                Text(photo.file.name).font(Theme.ui(10)).lineLimit(1).truncationMode(.middle)
                    .foregroundStyle(selected ? Theme.paper : Theme.label)
                HStack(spacing: 2) {
                    ForEach(1 ... 5, id: \.self) { score in
                        Image(systemName: score <= photo.rating ? "star.fill" : "star")
                            .font(.system(size: 8)).foregroundStyle(score <= photo.rating ? Theme.accent : Theme.dim)
                    }
                }
            }
            .padding(4)
            .background(selected ? Theme.accent.opacity(0.12) : hovered ? Theme.panel : .clear,
                        in: RoundedRectangle(cornerRadius: 6, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .simultaneousGesture(TapGesture(count: 2).onEnded(onOpen))
        .onHover { hovered = $0 }
        .help("Click to select · Double-click to open in Darkroom")
        .task(id: request.1) {
            guard !photo.missing else { image = nil; return }
            let file = photo.file
            let size = request.1
            let task = Task.detached(priority: .utility) {
                await PhotoThumbnails.shared.image(for: file, size: size)
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
        }
    }
}

private struct LibraryInspectorPreview: View {
    let file: PhotoFile
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 4).fill(Theme.film)
            if let image {
                Image(decorative: image, scale: 2).resizable().scaledToFit().padding(5)
            } else {
                Image(systemName: "photo").foregroundStyle(Theme.dim)
            }
        }
        .frame(height: 180)
        .task(id: file) {
            let task = Task.detached(priority: .utility) {
                await PhotoThumbnails.shared.image(for: file, size: .medium)
            }
            image = await task.value
        }
    }
}

private struct WordActionStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(Theme.ui(12, weight: .medium))
            .foregroundStyle(configuration.isPressed ? Theme.paper : Theme.label)
            .opacity(configuration.isPressed ? 0.62 : 1)
            .contentShape(Rectangle())
    }
}

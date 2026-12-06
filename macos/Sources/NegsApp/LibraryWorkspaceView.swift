import AppKit
import SwiftUI

/// The Library: one catalog, its albums and folders, review filters, a grid
/// and a metadata inspector — sidebar, grid and inspector, on Negs's own
/// catalog and `.negs` sidecars.
struct LibraryWorkspaceView: View {
    let model: EditorModel
    @Bindable private var library: PhotoLibrary
    @AppStorage("negs.library.thumbnailSize") private var thumbnailSize = 168.0
    @AppStorage("negs.library.showInspector") private var showInspector = true
    @State private var searchText = ""
    @State private var showingInspector = true
    @State private var collectionEditor: CollectionEditor?
    @State private var pendingTransfer: PendingTransfer?
    @State private var albumActionMessage: String?
    @State private var showingCullReview = false
    @FocusState private var gridFocused: Bool
    @Environment(\.displayScale) private var displayScale

    init(model: EditorModel) {
        self.model = model
        _library = Bindable(wrappedValue: model.photoLibrary)
    }

    private var photos: [LibraryPhoto] {
        // One album-scoped path for the grid, its counts and its filters.
        library.visiblePhotos
    }

    private var collections: [LibraryAlbum] {
        library.albums
    }

    private var selectedURLs: Set<URL> {
        library.selectedURLs
    }

    private var selected: LibraryPhoto? {
        library.selectedPhoto
    }

    /// Library / Portfolio / Events, so the grid always says where it is.
    private var breadcrumb: String {
        if let album = library.albums.first(where: { $0.id == library.selectedAlbumID }) {
            var names = [album.name]
            var current = album
            while let parentID = current.parentID,
                  let parent = library.albums.first(where: { $0.id == parentID }), names.count < 8 {
                names.insert(parent.name, at: 0)
                current = parent
            }
            return names.joined(separator: "  /  ")
        }
        return "Albums"
    }

    private var title: String {
        if let album = library.albums.first(where: { $0.id == library.selectedAlbumID }) {
            return library.filter == .all ? album.name : "\(album.name) · \(library.filter.title)"
        }
        return "Albums"
    }

    var body: some View {
        HStack(spacing: 0) {
            sidebar
                .frame(width: 216)
                .alert("Album Not Changed", isPresented: Binding(
                    get: { albumActionMessage != nil },
                    set: { if !$0 { albumActionMessage = nil } }
                )) {
                    Button("OK", role: .cancel) { albumActionMessage = nil }
                } message: {
                    Text(albumActionMessage ?? "")
                }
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
            // The Library is one flat catalog: albums scope it, projects do not.
            library.selectedProjectID = nil
            library.selectedSmartCollectionID = nil
            // A selection restored from an older catalog may point at an album
            // that no longer exists; never keep a phantom scope. With albums
            // present there is always one selected.
            if let albumID = library.selectedAlbumID,
               !library.albums.contains(where: { $0.id == albumID }) {
                library.selectedAlbumID = nil
            }
            if library.selectedAlbumID == nil {
                library.selectedAlbumID = library.albums.first(where: { $0.parentID == nil })?.id
                    ?? library.albums.first?.id
            }
        }
        .onAppear { showingInspector = showInspector }
        .onChange(of: library.selectedProjectID) { _, project in
            // The Library is one catalog; a restored project must not narrow it.
            if project != nil { library.selectedProjectID = nil }
        }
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
                    if !editor.memberURLs.isEmpty {
                        library.addToBin(library.photos.filter { editor.memberURLs.contains($0.file.url) }, binID: id)
                    }
                    if editor.importing {
                        importPhotos(into: id)
                    }
                }
            }
        }
        .sheet(isPresented: $showingCullReview) {
            if let engine = model.cullEngine {
                CullReview(library: library, model: model,
                           scope: Set(photos.map(\.file.url)), engine: engine)
            }
        }
    }

    // MARK: Sidebar

    private var sidebar: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                section("ALBUMS", action: "New Album…", actionSymbol: "plus", perform: newCollection) {
                    if collections.isEmpty {
                        prompt("Create an album, then folders inside it: Portfolio → Events, Portraits.")
                    }
                    ForEach(collectionRows, id: \.album.id) { entry in
                        collectionRow(entry)
                    }
                }

            }
            .padding(10)
        }
        .background(Theme.panel)
    }

    /// One collection in the outline: a disclosure row, its review filters,
    /// and the folders inside it, indented under a guide line.
    @ViewBuilder
    private func collectionRow(_ entry: (album: LibraryAlbum, depth: Int)) -> some View {
        let album = entry.album
        let selectedInSubtree = library.selectedAlbumID.map { library.collectionIDs(in: album.id).contains($0) } == true
        VStack(alignment: .leading, spacing: 1) {
            HStack(spacing: 3) {
                if entry.depth == 0 {
                    // Folders are always laid out under their collection, so the
                    // hierarchy is visible without opening anything.
                    Image(systemName: "chevron.down")
                        .font(.system(size: 8, weight: .bold))
                        .foregroundStyle(selectedInSubtree ? Theme.paper : Theme.dim)
                        .frame(width: 11)
                } else {
                    Rectangle().fill(Theme.line).frame(width: 1, height: 16)
                        .padding(.horizontal, 6)
                }
                row(album.name, entry.depth == 0 ? "rectangle.stack" : "folder",
                    count: count(in: album),
                    selected: library.selectedAlbumID == album.id)
                {
                    library.filter = .all
                    library.selectedAlbumID = album.id
                }
                .contextMenu {
                    if entry.depth == 0 {
                        Button("New Folder…", systemImage: "folder.badge.plus") {
                            collectionEditor = CollectionEditor(parentID: album.id, memberURLs: selectedURLs)
                        }
                    }
                    Button("New Folder & Import…", systemImage: "folder.badge.plus") {
                        collectionEditor = CollectionEditor(parentID: album.id, importing: true, memberURLs: selectedURLs)
                    }
                    Button("Add Photos…", systemImage: "photo.badge.plus") {
                        importPhotos(into: album.id)
                    }
                    Button("Rename…", systemImage: "pencil") {
                        collectionEditor = CollectionEditor(target: album, name: album.name)
                    }
                    Divider()
                    Button(entry.depth == 0 ? "Delete Album" : "Delete Folder",
                           systemImage: "trash", role: .destructive) {
                        albumActionMessage = library.deleteAlbum(album.id)
                    }
                }
            }
            .padding(.leading, CGFloat(entry.depth) * 16)
        }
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
                Text(title).font(Theme.text(9, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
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
                Image(systemName: symbol).frame(width: 13).font(.system(size: 9.5))
                Text(title).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 4)
                Text("\(count)").font(Theme.ui(9)).monospacedDigit().foregroundStyle(Theme.dim)
            }
            .padding(.horizontal, 6).padding(.vertical, 4)
            .foregroundStyle(selected ? Theme.paper : Theme.label)
            .background(selected ? Theme.select.opacity(0.16) : .clear,
                        in: RoundedRectangle(cornerRadius: 4, style: .continuous))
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
            controls
            Divider()
            if !library.loaded {
                ProgressView("Loading Library…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if photos.isEmpty {
                emptyState
            } else {
                ScrollView {
                    grid.padding(14)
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

    /// The grid's control row: what is shown, on one line.
    private var controls: some View {
        HStack(spacing: 6) {
            // Review filters belong to the selected album.
            if library.selectedAlbumID != nil {
                Menu {
                    Picker("Show", selection: Binding(get: { library.filter },
                                                      set: { library.filter = $0 })) {
                        ForEach(LibraryFilter.allCases.filter { $0 != .missing }) { filter in
                            Text("\(filter.title)  \(filterCount(filter))").tag(filter)
                        }
                    }
                    .pickerStyle(.inline)
                } label: {
                    control(library.filter.title, symbol: library.filter.symbol,
                            detail: "\(filterCount(library.filter))", active: library.filter != .all)
                }
                .menuStyle(.borderlessButton)
                .menuIndicator(.hidden)
                .fixedSize()
                .help("Show one kind of photo; counts are within this album")
                .accessibilityLabel("Show, \(library.filter.title), \(filterCount(library.filter)) photos")
            }

            Spacer(minLength: 8)
        }
        .padding(.horizontal, 14).padding(.vertical, 6)
        .background(Theme.bg)
    }

    /// A popup's label: the quiet pill, with a chevron so it reads as a menu
    /// rather than a toggle. Amber stays for the action text alone.
    private func control(_ title: String, symbol: String, detail: String? = nil, active: Bool) -> some View {
        HStack(spacing: 4) {
            Image(systemName: symbol).font(.system(size: 9))
            Text(title).font(Theme.ui(10.5))
            if let detail {
                Text(detail).font(Theme.ui(9)).monospacedDigit()
                    .foregroundStyle(active ? Theme.paper.opacity(0.7) : Theme.dim)
            }
            Image(systemName: "chevron.down").font(.system(size: 6.5, weight: .semibold))
                .foregroundStyle(Theme.dim)
        }
        .padding(.horizontal, 7).padding(.vertical, 3.5)
        .foregroundStyle(active ? Theme.paper : Theme.label)
        .background(active ? Theme.select.opacity(0.18) : Theme.panel,
                    in: RoundedRectangle(cornerRadius: 5, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous)
            .stroke(active ? Theme.select : Theme.line, lineWidth: 1))
    }

    private func filterCount(_ filter: LibraryFilter) -> Int {
        library.count(for: filter)
    }

    private var header: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(breadcrumb).font(Theme.text(8.5, weight: 700)).tracking(1.1)
                    .foregroundStyle(Theme.dim).lineLimit(1)
                Text(title).font(Theme.text(15, weight: 600)).foregroundStyle(Theme.paper).lineLimit(1)
                Text("\(photos.count) photos · \(selectedURLs.count) selected")
                    .font(Theme.ui(9.5)).foregroundStyle(Theme.dim).monospacedDigit()
            }
            Spacer(minLength: 8)
            TextField("Search this album", text: $searchText)
                .textFieldStyle(.roundedBorder).controlSize(.small).frame(width: 150)
                .disabled(library.selectedAlbumID == nil)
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
            Button {
                if let albumID = library.selectedAlbumID { importPhotos(into: albumID) }
            } label: {
                Label("Add Photos…", systemImage: "photo.badge.plus")
            }
            .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            .disabled(library.selectedAlbumID == nil)
            .help(library.selectedAlbumID == nil ? "Select an album or folder first" : "Add photos or folders from Finder, a drive or a card")
            Button {
                collectionEditor = CollectionEditor(parentID: selectedCollectionRoot?.id, importing: true, memberURLs: selectedURLs)
            } label: {
                Label("Add Folder", systemImage: "folder.badge.plus")
            }
            .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            .disabled(selectedCollectionRoot == nil)
            .help(selectedCollectionRoot == nil ? "Select an album first" : "Add a folder with photographs")
            Button {
                showingCullReview = true
            } label: {
                Label("Cull", systemImage: "rectangle.stack.badge.minus")
            }
            .buttonStyle(StudioActionButtonStyle(kind: .secondary))
            .disabled(photos.isEmpty || model.cullEngine == nil)
            .help(model.cullEngine == nil ? "The image engine is not running" : "Review these photos for focus, exposure, eyes and duplicates")
            Button { showingInspector.toggle() } label: {
                Image(systemName: "sidebar.trailing")
                    .foregroundStyle(showingInspector ? Theme.paper : Theme.dim)
            }
            .buttonStyle(WordActionStyle())
            .help(showingInspector ? "Hide photo details" : "Show photo details")
        }
        .controlSize(.small)
        .padding(.horizontal, 14).padding(.vertical, 9)
        .background(Theme.panel)
    }

    private var emptyState: some View {
        VStack(spacing: 10) {
            Image(systemName: "photo.on.rectangle.angled").font(.system(size: 30, weight: .light)).foregroundStyle(Theme.dim)
            Text(emptyTitle).font(Theme.text(17, weight: 500))
            Text(emptyMessage)
                .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                .multilineTextAlignment(.center).frame(maxWidth: 440)
            if library.albums.isEmpty || library.selectedAlbumID == nil {
                Button("New Album…") { newCollection() }
                    .buttonStyle(StudioActionButtonStyle(kind: .primary))
            } else if !searchQuery.isEmpty {
                Button("Clear Search") {
                    searchText = ""
                    library.searchText = ""
                }.buttonStyle(StudioActionButtonStyle(kind: .primary))
            } else if library.filter != .all {
                Button("Show All in Album") {
                    library.filter = .all
                }.buttonStyle(StudioActionButtonStyle(kind: .primary))
            } else if let albumID = library.selectedAlbumID {
                HStack(spacing: 8) {
                    Button("Add Photos…") { importPhotos(into: albumID) }
                        .buttonStyle(StudioActionButtonStyle(kind: .primary))
                    Button("Add Folder…") {
                        collectionEditor = CollectionEditor(parentID: selectedCollectionRoot?.id, importing: true, memberURLs: selectedURLs)
                    }.buttonStyle(StudioActionButtonStyle(kind: .secondary))
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var searchQuery: String {
        library.searchText.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var emptyTitle: String {
        if library.albums.isEmpty { return "No albums yet" }
        if library.selectedAlbumID == nil { return "Choose an album" }
        if !searchQuery.isEmpty { return "No photos match “\(searchQuery)”" }
        if library.filter != .all { return "No \(library.filter.title) in \(breadcrumb)" }
        return "\(breadcrumb) is empty"
    }

    private var emptyMessage: String {
        if library.albums.isEmpty {
            return "Create an album. Albums hold folders, and photographs are browsed through albums."
        }
        if library.selectedAlbumID == nil {
            return "Select an album in the sidebar."
        }
        if !searchQuery.isEmpty {
            return "Search covers this album. Clearing it returns to \(breadcrumb)."
        }
        if library.filter != .all {
            return "\(breadcrumb) has no photographs with this filter. Other filters may still have some."
        }
        return "Add a folder with photographs. Originals stay where they are."
    }

    private var grid: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: thumbnailSize), spacing: 10)], spacing: 12) {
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
                        LibraryWorkflow.perform(.select(photo.file.url, mode), in: library)
                        gridFocused = true
                    },
                    onOpen: { model.openLibraryPhoto(photo.file.url) }
                )
                .contextMenu { batchMenu(for: photo) }
            }
        }
    }

    /// Right-click acts on the whole selection when the clicked photo is part
    /// of it, otherwise just on that photo.
    @ViewBuilder
    private func batchMenu(for photo: LibraryPhoto) -> some View {
        let targets = selectedURLs.contains(photo.file.url)
            ? selectedURLs.sorted { $0.path < $1.path }
            : [photo.file.url]
        if targets.count > 1 {
            Text("\(targets.count) photos")
            Divider()
        }
        Menu("Add to Album") {
            let albums = collectionRows.filter { $0.depth == 0 }
            if albums.isEmpty {
                Text("No albums yet.")
            }
            ForEach(albums, id: \.album.id) { entry in
                Button(qualifiedName(entry.album)) {
                    requestTransfer(urls: targets, sourceID: library.selectedAlbumID,
                                    targetID: entry.album.id, moving: false)
                }
            }
            Divider()
            Button("New Album…") { collectionEditor = CollectionEditor(memberURLs: Set(targets)) }
        }
        Menu("Add to Folder") {
            let folders = collectionRows.filter { $0.depth > 0 }
            if folders.isEmpty {
                Text("No folders yet. Right-click an album to add one.")
            }
            ForEach(folders, id: \.album.id) { entry in
                Button(qualifiedName(entry.album)) {
                    requestTransfer(urls: targets, sourceID: library.selectedAlbumID,
                                    targetID: entry.album.id, moving: false)
                }
            }
        }
        Menu("Move to Folder") {
            let folders = collectionRows.filter { $0.depth > 0 }
            if folders.isEmpty {
                Text("No folders yet. Right-click an album to add one.")
            }
            ForEach(folders, id: \.album.id) { entry in
                Button(qualifiedName(entry.album)) {
                    requestTransfer(urls: targets, sourceID: library.selectedAlbumID,
                                    targetID: entry.album.id, moving: true)
                }
            }
        }
        Divider()
        Menu("Rating") {
            ForEach(Array(stride(from: 0, through: 5, by: 1)), id: \.self) { value in
                Button(value == 0 ? "None" : String(repeating: "★", count: value)) {
                    library.setRating(value, for: targets)
                }
            }
        }
        Button("Pick") { library.setFlag(.picked, for: targets) }
        Button("Reject") { library.setFlag(.rejected, for: targets) }
        Button("Unflag") { library.setFlag(.none, for: targets) }
        Divider()
        if let albumID = library.selectedAlbumID, targets.count > 0 {
            let album = library.albums.first { $0.id == albumID }
            Button(album?.isFolder == true ? "Remove from Folder" : "Remove from Album") {
                albumActionMessage = library.removeFromBin(
                    library.photos.filter { targets.contains($0.file.url) }, binID: albumID
                )
            }
        }
        if targets.count == 1 {
            Button("Open in Develop") { model.openLibraryPhoto(photo.file.url) }
        }
    }

    // MARK: Inspector

    private var inspector: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text("Photo Details").font(Theme.text(13.5, weight: 600)).foregroundStyle(Theme.paper)
                if let photo = selected {
                    LibraryInspectorPreview(file: photo.file)
                    Text(photo.file.name).font(Theme.text(12.5, weight: 600)).foregroundStyle(Theme.paper)
                        .textSelection(.enabled).lineLimit(3)
                    detail("Folder", library.folders.first { $0.id == photo.folderID }?.name ?? "—")
                    detail("Format", photo.file.url.pathExtension.uppercased())
                    detail("Size", photo.file.size.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) } ?? "—")
                    if photo.missing {
                        Label("Original is offline", systemImage: "externaldrive.badge.exclamationmark")
                            .font(Theme.ui(10)).foregroundStyle(Theme.warn)
                    }
                    Divider()
                    Text("RATING").font(Theme.text(9, weight: 700)).tracking(1).foregroundStyle(Theme.dim)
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
                    Text("FLAG").font(Theme.text(9, weight: 700)).tracking(1).foregroundStyle(Theme.dim)
                    HStack(spacing: 6) {
                        flagButton("Pick", "flag.fill", active: photo.flag == .picked, color: .green) {
                            library.setFlag(photo.flag == .picked ? .none : .picked)
                        }
                        flagButton("Reject", "xmark.circle", active: photo.flag == .rejected, color: .red) {
                            library.setFlag(photo.flag == .rejected ? .none : .rejected)
                        }
                    }
                    Divider()
                    if !selectedURLs.isEmpty {
                        Menu("Add to Album") {
                            let albums = collectionRows.filter { $0.depth == 0 }
                            if albums.isEmpty {
                                Text("No albums yet.")
                            }
                            ForEach(albums, id: \.album.id) { entry in
                                Button(qualifiedName(entry.album)) {
                                    requestTransfer(urls: Array(selectedURLs), sourceID: library.selectedAlbumID,
                                                    targetID: entry.album.id, moving: false)
                                }
                            }
                            Divider()
                            Button("New Album…") { collectionEditor = CollectionEditor(memberURLs: selectedURLs) }
                        }
                        .buttonStyle(StudioActionButtonStyle(kind: .secondary))

                        Menu("Add to Folder") {
                            let folders = collectionRows.filter { $0.depth > 0 }
                            if folders.isEmpty {
                                Text("Create a folder inside an album first.")
                            }
                            ForEach(folders, id: \.album.id) { entry in
                                Button(qualifiedName(entry.album)) {
                                    requestTransfer(urls: Array(selectedURLs), sourceID: library.selectedAlbumID,
                                                    targetID: entry.album.id, moving: false)
                                }
                            }
                        }
                        .buttonStyle(StudioActionButtonStyle(kind: .secondary))
                        .disabled(collectionRows.allSatisfy { $0.depth == 0 })

                        Menu("Move to Folder") {
                            let folders = collectionRows.filter { $0.depth > 0 }
                            if folders.isEmpty {
                                Text("Create a folder inside an album first.")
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
                    }
                    Button("Open in Develop") { model.openLibraryPhoto(photo.file.url) }
                        .buttonStyle(StudioActionButtonStyle(kind: .primary))
                        .disabled(photo.missing)
                } else {
                    Text("Select a photograph to see its details.")
                        .font(Theme.ui(11)).foregroundStyle(Theme.dim)
                }
            }
            .padding(12)
        }
        .background(Theme.panel)
    }

    private func detail(_ label: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(label).font(Theme.ui(10)).foregroundStyle(Theme.dim)
                .frame(width: 58, alignment: .leading)
            Text(value).font(Theme.ui(11.5)).foregroundStyle(Theme.label)
                .frame(maxWidth: .infinity, alignment: .trailing)
                .multilineTextAlignment(.trailing).textSelection(.enabled)
        }
    }

    private func flagButton(_ title: String, _ symbol: String, active: Bool, color: Color, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Label(title, systemImage: symbol)
                .foregroundStyle(active ? color : Theme.dim)
        }
        .buttonStyle(StudioActionButtonStyle(kind: active ? .primary : .secondary))
    }

    // MARK: Actions

    private func count(in album: LibraryAlbum) -> Int {
        library.photoCounts.albums[album.id, default: 0]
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
        library.selectedAlbumID = target?.id ?? library.selectedAlbumID
        LibraryWorkflow.perform(.select(photo.file.url, .single), in: library)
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
            title: moving ? "Move to another album?" : "Add to another album?",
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

    /// The collection that a new folder belongs to: the selected collection,
    /// or the collection above the selected folder.
    private var selectedCollectionRoot: LibraryAlbum? {
        guard let selectedAlbumID = library.selectedAlbumID,
              let album = library.albums.first(where: { $0.id == selectedAlbumID }) else { return nil }
        let rootID = library.collectionRootID(of: album.id)
        return library.albums.first { $0.id == rootID }
    }

    /// Adds photographs from Finder, a removable drive or a mounted card to
    /// one in-app folder. Originals stay where they are.
    private func importPhotos(into albumID: UUID) {
        let albumName = library.albums.first { $0.id == albumID }?.name ?? "Folder"
        let panel = NSOpenPanel()
        panel.title = "Add Photos to \(albumName)"
        panel.prompt = "Add"
        panel.message = "Choose photos, or folders of photos. They stay where they are."
        panel.canChooseFiles = true
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = true
        panel.begin { response in
            guard response == .OK else { return }
            let urls = panel.urls
            Task {
                // The destination is the album the user chose, not whatever
                // happened to be selected while the panel ran.
                library.selectedAlbumID = albumID
                _ = await library.addPhotos(urls, to: albumID)
                library.selectedAlbumID = albumID
            }
        }
    }

    private func newCollection() {
        collectionEditor = CollectionEditor(memberURLs: selectedURLs)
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
    var importing = false
    /// The photographs this new album or folder receives on creation.
    var memberURLs: Set<URL> = []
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
        return editor.parentID == nil ? "New Album" : "New Folder"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(Theme.text(15, weight: 600))
            TextField(editor.parentID == nil ? "Album name" : "Folder name", text: $name)
                .textFieldStyle(.roundedBorder).frame(width: 300)
            Text(editor.importing
                ? "Name the folder, then choose its photographs from Finder. Originals stay where they are."
                : editor.parentID == nil
                    ? "An album holds folders. Nothing on disk moves."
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
            VStack(alignment: .leading, spacing: 3) {
                ZStack {
                    RoundedRectangle(cornerRadius: 3).fill(Theme.film)
                    if let image {
                        Image(decorative: image, scale: 2).resizable().scaledToFit().padding(3)
                    } else if photo.missing {
                        Text("Offline").font(Theme.text(13, italic: true)).foregroundStyle(Theme.warn)
                    } else {
                        Image(systemName: "photo").font(.system(size: 14)).foregroundStyle(Theme.dim)
                    }
                }
                .frame(maxWidth: .infinity).frame(height: size)
                .overlay(alignment: .topLeading) {
                    if selected {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.system(size: 11, weight: .semibold))
                            .symbolRenderingMode(.palette)
                            .foregroundStyle(Theme.paper, Theme.select)
                            .padding(5)
                    }
                }
                .overlay {
                    RoundedRectangle(cornerRadius: 3)
                        .strokeBorder(selected || isActive ? Theme.select : Theme.line,
                                      lineWidth: selected || isActive ? 1.5 : 0.5)
                }
                // Two lines: name, then rating and flag.
                Text(photo.file.name).font(Theme.ui(11, weight: .medium)).lineLimit(1)
                    .truncationMode(.middle)
                    .foregroundStyle(selected ? Theme.paper : Theme.label)
                HStack(spacing: 5) {
                    ForEach(1 ... 5, id: \.self) { score in
                        Image(systemName: score <= photo.rating ? "star.fill" : "star")
                            .font(.system(size: 7.5))
                            .foregroundStyle(score <= photo.rating ? Theme.label : Theme.line)
                    }
                    Spacer(minLength: 0)
                    if photo.flag == .picked {
                        Circle().fill(.green).frame(width: 5, height: 5)
                    } else if photo.flag == .rejected {
                        Image(systemName: "xmark").font(.system(size: 7, weight: .bold))
                            .foregroundStyle(Theme.warn)
                    }
                }
                .frame(height: 10)
            }
            .padding(3)
            .background(selected ? Theme.select.opacity(0.10) : hovered ? Theme.panel : .clear,
                        in: RoundedRectangle(cornerRadius: 5, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .simultaneousGesture(TapGesture(count: 2).onEnded(onOpen))
        .onHover { hovered = $0 }
        .help("Click to select · Double-click to open in Develop")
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

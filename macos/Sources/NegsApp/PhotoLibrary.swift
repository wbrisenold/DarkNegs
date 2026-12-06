import AppKit
import Observation
import UniformTypeIdentifiers

enum LibraryFlag: String, CaseIterable, Codable, Identifiable, Sendable {
    case none, picked, rejected
    var id: String {
        rawValue
    }

    var title: String {
        switch self {
        case .none: "Unflagged"
        case .picked: "Picked"
        case .rejected: "Rejected"
        }
    }
}

enum LibraryFilter: String, CaseIterable, Codable, Hashable, Identifiable, Sendable {
    case all, picked, clientPicks, rejected, unrated, fiveStar, exportQueued, missing
    var id: String {
        rawValue
    }

    var title: String {
        switch self {
        case .all: "All"
        case .picked: "Picked"
        case .clientPicks: "Client Picks"
        case .rejected: "Rejected"
        case .unrated: "Unrated"
        case .fiveStar: "Five Stars"
        case .exportQueued: "Export Queue"
        case .missing: "Missing Files"
        }
    }

    var symbol: String {
        switch self {
        case .all: "square.grid.2x2"
        case .picked: "flag.fill"
        case .clientPicks: "heart.fill"
        case .rejected: "xmark.circle"
        case .unrated: "star"
        case .fiveStar: "star.fill"
        case .exportQueued: "square.and.arrow.up"
        case .missing: "externaldrive.badge.exclamationmark"
        }
    }
}

enum LibrarySort: String, CaseIterable, Equatable, Identifiable, Sendable {
    case name, newest, oldest
    var id: String {
        rawValue
    }

    var title: String {
        switch self {
        case .name: "Name"
        case .newest: "Modified · Newest"
        case .oldest: "Modified · Oldest"
        }
    }
}

struct LibraryPhoto: Codable, Hashable, Identifiable, Sendable {
    var file: PhotoFile
    var folderID: UUID
    var rating = 0
    var flag: LibraryFlag = .none
    var clientPicked = false
    var selectedForExport = false
    var missing = false
    /// Removed from its folder's listing while staying in the Library, where
    /// Rejected still lists it. Optional so catalogs written before it decode.
    var removedFromFolder: Bool? = nil
    /// OpenPhotoCull's measurements; nil until analyzed (a schema 3 catalog
    /// loads with nil and is analyzed again on request).
    var analysis: CullAnalysis?
    var albumIDs = Set<UUID>()
    var id: URL {
        file.url
    }

    func matches(_ filter: LibraryFilter) -> Bool {
        switch filter {
        case .all: true
        case .picked: flag == .picked
        case .clientPicks: clientPicked
        case .rejected: flag == .rejected
        case .unrated: rating == 0
        case .fiveStar: rating == 5
        case .exportQueued: selectedForExport
        case .missing: missing
        }
    }
}

struct LibraryFolder: Codable, Hashable, Identifiable, Sendable {
    var id: UUID
    var path: String
    var bookmark: Data?
    var name: String {
        URL(fileURLWithPath: path).lastPathComponent
    }

    func resolvedURL() -> URL {
        guard let bookmark else { return URL(fileURLWithPath: path) }
        var stale = false
        guard let url = try? URL(resolvingBookmarkData: bookmark, options: [.withSecurityScope],
                                 relativeTo: nil, bookmarkDataIsStale: &stale)
        else {
            return URL(fileURLWithPath: path)
        }
        return url
    }
}

struct LibraryAlbum: Codable, Hashable, Identifiable, Sendable {
    var id: UUID
    var name: String
    /// A folder inside a collection: e.g. Events and Portraits inside Portfolio.
    var parentID: UUID? = nil
    var projectID: UUID? = nil
    /// Nested albums are the Library's folders.
    var isFolder: Bool { parentID != nil }
}

struct SmartLibraryCollection: Codable, Hashable, Identifiable, Sendable {
    var id: UUID
    var name: String
    var filter: LibraryFilter
}

struct LibraryProject: Codable, Hashable, Identifiable, Sendable {
    var id: UUID
    var name: String
    var folderIDs = Set<UUID>()
    /// Last `.negproject` file saved from this project on this Mac.
    var projectFilePath: String? = nil
    /// Kept only to read older catalogs and `.negproject` files.
    var photoPaths = Set<String>()
    /// Removed from this project while source folders remain attached.
    var excludedPhotoPaths = Set<String>()

    private enum CodingKeys: String, CodingKey { case id, name, folderIDs, projectFilePath, photoPaths, excludedPhotoPaths }

    init(
        id: UUID,
        name: String,
        folderIDs: Set<UUID> = [],
        projectFilePath: String? = nil,
        photoPaths: Set<String> = [],
        excludedPhotoPaths: Set<String> = []
    ) {
        self.id = id; self.name = name; self.folderIDs = folderIDs; self.projectFilePath = projectFilePath
        self.photoPaths = photoPaths; self.excludedPhotoPaths = excludedPhotoPaths
    }

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        id = try values.decode(UUID.self, forKey: .id)
        name = try values.decode(String.self, forKey: .name)
        folderIDs = try values.decodeIfPresent(Set<UUID>.self, forKey: .folderIDs) ?? []
        projectFilePath = try values.decodeIfPresent(String.self, forKey: .projectFilePath)
        photoPaths = try values.decodeIfPresent(Set<String>.self, forKey: .photoPaths) ?? []
        excludedPhotoPaths = try values.decodeIfPresent(Set<String>.self, forKey: .excludedPhotoPaths) ?? []
    }
}

private struct PhotoLibraryDocument: Codable, Sendable {
    /// 4 adds each photograph's OpenPhotoCull analysis.
    var schema = 4
    var folders: [LibraryFolder] = []
    var photos: [LibraryPhoto] = []
    var albums: [LibraryAlbum] = []
    var smartCollections: [SmartLibraryCollection] = []
    var projects: [LibraryProject] = []
    var selectedProjectID: UUID?
    /// Where the Library was last left: album and review filter.
    var selectedAlbumID: UUID?
    var filter: LibraryFilter = .all
    /// The catalog's own ratings and flags have gone into the sidecars, which
    /// Edit and Library share from then on.
    var metadataSynced = false

    private enum CodingKeys: String, CodingKey {
        case schema, folders, photos, albums, smartCollections, projects, selectedProjectID,
             selectedAlbumID, filter, metadataSynced
    }

    init() {}

    init(schema: Int = 4, folders: [LibraryFolder], photos: [LibraryPhoto], albums: [LibraryAlbum],
         smartCollections: [SmartLibraryCollection], projects: [LibraryProject] = [], selectedProjectID: UUID? = nil,
         selectedAlbumID: UUID? = nil, filter: LibraryFilter = .all, metadataSynced: Bool = false)
    {
        self.schema = schema
        self.folders = folders
        self.photos = photos
        self.albums = albums
        self.smartCollections = smartCollections
        self.projects = projects
        self.selectedProjectID = selectedProjectID
        self.selectedAlbumID = selectedAlbumID
        self.filter = filter
        self.metadataSynced = metadataSynced
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        schema = try container.decodeIfPresent(Int.self, forKey: .schema) ?? 1
        folders = try container.decodeIfPresent([LibraryFolder].self, forKey: .folders) ?? []
        photos = try container.decodeIfPresent([LibraryPhoto].self, forKey: .photos) ?? []
        albums = try container.decodeIfPresent([LibraryAlbum].self, forKey: .albums) ?? []
        smartCollections = try container.decodeIfPresent([SmartLibraryCollection].self, forKey: .smartCollections) ?? []
        projects = try container.decodeIfPresent([LibraryProject].self, forKey: .projects) ?? []
        selectedProjectID = try container.decodeIfPresent(UUID.self, forKey: .selectedProjectID)
        selectedAlbumID = try container.decodeIfPresent(UUID.self, forKey: .selectedAlbumID)
        filter = try container.decodeIfPresent(LibraryFilter.self, forKey: .filter) ?? .all
        metadataSynced = try container.decodeIfPresent(Bool.self, forKey: .metadataSynced) ?? false
    }
}

struct LibrarySidebarCounts {
    var filters: [LibraryFilter: Int] = [:]
    var folders: [UUID: Int] = [:]
    var projectFolders: [UUID: [UUID: Int]] = [:]
    var albums: [UUID: Int] = [:]
    var projects: [UUID: Int] = [:]
    var smartCollections: [String: Int] = [:]
}

/// Sidebar counts that include photos removed from their folder: Rejected
/// still lists them, so these differ from `LibrarySidebarCounts`.
struct LibraryPhotoCounts {
    var folders: [UUID: Int] = [:]
    var albums: [UUID: Int] = [:]
}

private struct LibraryFilterCountScope: Equatable {
    let albumID: UUID?
    let searchText: String
}

private struct LibraryPhotoScope: Equatable {
    let albumID: UUID?
    /// Collections change shape when a folder is added or removed.
    let albumCount: Int
    let searchText: String
    let sort: LibrarySort
}

/// Serializes catalog snapshots off the main thread. Revisions prevent a
/// delayed save from replacing a newer library state.
private actor PhotoLibraryDiskWriter {
    static let shared = PhotoLibraryDiskWriter()
    private var revisions: [UUID: Int] = [:]

    func save(_ document: PhotoLibraryDocument, owner: UUID, revision: Int, to url: URL) throws {
        guard revision > revisions[owner, default: 0] else { return }
        revisions[owner] = revision
        let directory = url.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(document).write(to: url, options: .atomic)
    }
}

private enum PhotoLibraryLoadError: Error, Sendable {
    case message(String)
}

private struct LibraryProjectDocument: Codable, Sendable {
    var formatVersion = 1
    var project: LibraryProject
    var folders: [LibraryFolder]
    var photos: [LibraryPhoto]
    var albums: [LibraryAlbum] = []

    private enum CodingKeys: String, CodingKey { case formatVersion, project, folders, photos, albums }

    init(project: LibraryProject, folders: [LibraryFolder], photos: [LibraryPhoto], albums: [LibraryAlbum] = []) {
        self.project = project; self.folders = folders; self.photos = photos; self.albums = albums
    }

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        formatVersion = try values.decodeIfPresent(Int.self, forKey: .formatVersion) ?? 1
        project = try values.decode(LibraryProject.self, forKey: .project)
        folders = try values.decode([LibraryFolder].self, forKey: .folders)
        photos = try values.decode([LibraryPhoto].self, forKey: .photos)
        albums = try values.decodeIfPresent([LibraryAlbum].self, forKey: .albums) ?? []
    }
}

/// Persistent photo references and Lightroom-style ratings and flags. Originals
/// stay in their folders; the catalog stores bookmarks and sidecar metadata.
@MainActor @Observable final class PhotoLibrary {
    private(set) var folders: [LibraryFolder] = [] {
        didSet { scopePhotosCache = nil; scopedFilterCountsCache = nil }
    }

    private(set) var photos: [LibraryPhoto] = [] {
        didSet {
            sidebarCountsCache = nil; scopedFilterCountsCache = nil
            scopePhotosCache = nil; photoByURLCache = nil; photoCountsCache = nil
        }
    }

    private(set) var albums: [LibraryAlbum] = [] {
        didSet {
            photoCountsCache = nil; scopedFilterCountsCache = nil; scopePhotosCache = nil
        }
    }
    private(set) var projects: [LibraryProject] = [] {
        didSet { sidebarCountsCache = nil; scopedFilterCountsCache = nil; scopePhotosCache = nil }
    }

    private(set) var smartCollections: [SmartLibraryCollection] = [] {
        didSet { sidebarCountsCache = nil }
    }

    var filter: LibraryFilter = .all {
        didSet { if loaded { persist() } }
    }
    var sort: LibrarySort = .name
    var searchText = ""
    var selectedProjectID: UUID?
    var selectedAlbumID: UUID? {
        didSet {
            if oldValue != selectedAlbumID {
                selectedPhotoURL = nil
                gridSelection = LibrarySelection()
            }
            if loaded { persist() }
        }
    }
    var selectedSmartCollectionID: UUID?
    var selectedPhotoURL: URL?
    /// Transient grid selection; the catalog's selected photo remains the inspector focus.
    var gridSelection = LibrarySelection()
    private(set) var loaded = false
    /// The catalog's own ratings and flags still have to go into the sidecars,
    /// which Edit and Library share from then on. A catalog written before
    /// they were shared kept them here only, so its rejects live nowhere else.
    private(set) var needsMetadataMigration = false
    private(set) var refreshing = false
    private(set) var refreshProgress = 0
    private(set) var refreshTotal = 0
    private(set) var error: String?
    /// The helper that measures culls through `negs-cull`. Set when the model
    /// starts its engine; nil fails cull analysis rather than using a second model.
    @ObservationIgnored weak var cullEngine: EngineClient?
    private(set) var analyzingCull = false
    private(set) var cullProgress = 0
    private(set) var cullTotal = 0
    private(set) var cullError: String?
    /// Where ratings and flags live beside the photographs, as Edit keeps
    /// them; nil, with sidecars off, the catalog alone holds them.
    @ObservationIgnored var store: SidecarStore?
    /// Told the photographs whose rating or flag changed here, so Edit shows
    /// the same decision now rather than after its next folder scan.
    @ObservationIgnored var metadataChanged: ((Set<URL>) -> Void)?
    @ObservationIgnored private var scopedFolders: [UUID: URL] = [:]
    @ObservationIgnored private var loadStarted = false
    @ObservationIgnored private var sidebarCountsCache: LibrarySidebarCounts?
    @ObservationIgnored private var scopedFilterCountsCache: (scope: LibraryFilterCountScope, counts: [LibraryFilter: Int])?
    @ObservationIgnored private var scopePhotosCache: (scope: LibraryPhotoScope, photos: [LibraryPhoto])?
    @ObservationIgnored private var photoCountsCache: LibraryPhotoCounts?
    @ObservationIgnored private var photoByURLCache: [URL: LibraryPhoto]?
    @ObservationIgnored private let persistenceID = UUID()
    @ObservationIgnored private var persistenceRevision = 0
    @ObservationIgnored private var persistenceTask: Task<Void, Never>?
    @ObservationIgnored private var activeRefresh: Task<[String], Never>?
    @ObservationIgnored private var activeRefreshProjectID: UUID?
    @ObservationIgnored private var activeRefreshID: UUID?
    @ObservationIgnored private let storeURL: URL
    @ObservationIgnored private var metadataSynced = false

    var sidebarCounts: LibrarySidebarCounts {
        // Keep Observation dependencies even when the ignored cache answers.
        _ = photos; _ = smartCollections; _ = projects
        if let sidebarCountsCache {
            return sidebarCountsCache
        }
        let smartFilters = Set(smartCollections.map(\.filter))
        let projectByFolder = Dictionary(projects.flatMap { project in
            project.folderIDs.map { ($0, project.id) }
        }, uniquingKeysWith: { first, _ in first })
        let projectsByID = Dictionary(projects.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let legacyProjectsByPath = Dictionary(grouping: projects.flatMap { project in
            project.photoPaths.map { (URL(fileURLWithPath: $0).standardizedFileURL.path, project.id) }
        }, by: { $0.0 })
        var counts = LibrarySidebarCounts()
        for photo in photos {
            let removed = photo.removedFromFolder == true
            if !removed {
                counts.folders[photo.folderID, default: 0] += 1
                for albumID in photo.albumIDs {
                    counts.albums[albumID, default: 0] += 1
                }
                let path = photo.file.url.standardizedFileURL.path
                let ownerID = projectByFolder[photo.folderID]
                if let ownerID, let owner = projectsByID[ownerID], !owner.excludedPhotoPaths.contains(path) {
                    counts.projects[ownerID, default: 0] += 1
                    counts.projectFolders[ownerID, default: [:]][photo.folderID, default: 0] += 1
                }
                for (_, projectID) in legacyProjectsByPath[path] ?? [] where projectID != ownerID {
                    if let project = projectsByID[projectID], !project.excludedPhotoPaths.contains(path) {
                        counts.projects[projectID, default: 0] += 1
                    }
                }
            }
            for filter in LibraryFilter.allCases where filter != .missing {
                if photo.matches(filter), !photo.missing {
                    counts.filters[filter, default: 0] += 1
                }
            }
            for filter in smartFilters where photo.matches(filter) && !photo.missing {
                counts.smartCollections[filter.rawValue, default: 0] += 1
            }
        }
        sidebarCountsCache = counts
        return counts
    }

    /// One pass per photos/albums change instead of one scan per sidebar row.
    var photoCounts: LibraryPhotoCounts {
        _ = photos; _ = albums
        if let photoCountsCache {
            return photoCountsCache
        }
        var counts = LibraryPhotoCounts()
        for photo in photos {
            counts.folders[photo.folderID, default: 0] += 1
        }
        if !albums.isEmpty {
            let scopes = albums.map { ($0.id, collectionIDs(in: $0.id)) }
            for photo in photos {
                for (id, ids) in scopes where !photo.albumIDs.isDisjoint(with: ids) {
                    counts.albums[id, default: 0] += 1
                }
            }
        }
        photoCountsCache = counts
        return counts
    }

    init(storeURL: URL? = nil) {
        self.storeURL = storeURL ?? AppDataLocations.supportDirectory.appendingPathComponent("photo-library.json")
    }

    /// The selected album's photographs, searched and sorted, before its review filter.
    var scopePhotos: [LibraryPhoto] {
        _ = photos; _ = folders
        let query = searchText.trimmingCharacters(in: .whitespacesAndNewlines)
        let scope = LibraryPhotoScope(albumID: selectedAlbumID, albumCount: albums.count,
                                      searchText: query, sort: sort)
        if let cached = scopePhotosCache, cached.scope == scope {
            return cached.photos
        }
        guard let albumID = selectedAlbumID,
              albums.contains(where: { $0.id == albumID }) else {
            scopePhotosCache = (scope, [])
            return []
        }
        let albumScope = collectionIDs(in: albumID)
        let folderNames = Dictionary(uniqueKeysWithValues: folders.map { ($0.id, $0.name) })
        // Names only matter while searching; skip the per-photo scan otherwise.
        let albumNamesByID = query.isEmpty
            ? [:] : Dictionary(uniqueKeysWithValues: albums.map { ($0.id, $0.name) })
        let result = photos.filter { photo in
            guard !photo.albumIDs.isDisjoint(with: albumScope) else { return false }
            guard !query.isEmpty else { return true }
            return photo.file.name.localizedCaseInsensitiveContains(query)
                || (folderNames[photo.folderID]?.localizedCaseInsensitiveContains(query) ?? false)
                || photo.albumIDs.contains {
                    albumNamesByID[$0]?.localizedCaseInsensitiveContains(query) ?? false
                }
        }
        let sorted: [LibraryPhoto] = switch sort {
        case .name:
            result.sorted { $0.file.name.localizedStandardCompare($1.file.name) == .orderedAscending }
        case .newest:
            result.sorted { ($0.file.modified ?? .distantPast) > ($1.file.modified ?? .distantPast) }
        case .oldest:
            result.sorted { ($0.file.modified ?? .distantFuture) < ($1.file.modified ?? .distantFuture) }
        }
        scopePhotosCache = (scope, sorted)
        return sorted
    }

    /// What the develop filmstrip is narrowed to: the selected album.
    var scopeTitle: String {
        if let albumID = selectedAlbumID,
           let album = albums.first(where: { $0.id == albumID }) {
            return album.name
        }
        return "Albums"
    }

    var visiblePhotos: [LibraryPhoto] {
        let category = smartCollections.first { $0.id == selectedSmartCollectionID }?.filter ?? filter
        let scoped = selectedAlbumID != nil
        guard category != .missing || scoped else { return [] }
        return scopePhotos.filter { photo in
            guard photo.matches(category), scoped || !photo.missing else { return false }
            // Removed from its folder, it stays under Rejected so it can be
            // reviewed and put back.
            guard photo.removedFromFolder == true else { return true }
            return category == .rejected
        }
    }

    /// The Library filters are its rating and flag categories, applied by
    /// `visiblePhotos`; a caller's own scope passes through unchanged.
    func filteredPhotos(from visible: [LibraryPhoto]? = nil) -> [LibraryPhoto] {
        visible ?? visiblePhotos
    }

    private let burstReviewRemoved = true

    var selectedPhoto: LibraryPhoto? {
        _ = photos
        guard let selectedPhotoURL else { return nil }
        if photoByURLCache == nil {
            photoByURLCache = Dictionary(photos.map { ($0.file.url, $0) }, uniquingKeysWith: { _, latest in latest })
        }
        return photoByURLCache?[selectedPhotoURL]
    }

    func selectGridPhoto(_ url: URL, extending: Bool = false, toggling: Bool = false, in order: [URL]) {
        if toggling {
            gridSelection.toggle(url, in: order)
            selectedPhotoURL = gridSelection.current
        } else {
            if extending {
                gridSelection.extend(to: url, in: order)
            } else {
                gridSelection.select(url)
            }
            selectedPhotoURL = url
        }
    }

    func clearPhotoSelection() {
        gridSelection = LibrarySelection()
        selectedPhotoURL = nil
    }

    func pruneGridSelection(to order: [URL]) {
        let visible = Set(order)
        if let current = gridSelection.current, !visible.contains(current) {
            gridSelection = LibrarySelection()
            if let selectedPhotoURL, visible.contains(selectedPhotoURL) {
                gridSelection.select(selectedPhotoURL)
            } else {
                selectedPhotoURL = nil
            }
        } else if gridSelection.current == nil, let selectedPhotoURL, visible.contains(selectedPhotoURL) {
            gridSelection.select(selectedPhotoURL)
        } else {
            gridSelection.prune(to: visible)
            if let selectedURL = selectedPhotoURL, !visible.contains(selectedURL) {
                selectedPhotoURL = gridSelection.current
            }
        }
    }

    func count(for filter: LibraryFilter) -> Int {
        _ = photos; _ = albums
        guard let albumID = selectedAlbumID else { return 0 }
        let scope = LibraryFilterCountScope(albumID: albumID,
                                            searchText: searchText.trimmingCharacters(in: .whitespacesAndNewlines))
        if scopedFilterCountsCache?.scope != scope {
            var counts: [LibraryFilter: Int] = [:]
            for photo in scopePhotos {
                let removed = photo.removedFromFolder == true
                if photo.missing, !removed {
                    counts[.missing, default: 0] += 1
                }
                for category in LibraryFilter.allCases where category != .missing && photo.matches(category) {
                    if removed, category != .rejected { continue }
                    counts[category, default: 0] += 1
                }
            }
            scopedFilterCountsCache = (scope, counts)
        }
        return scopedFilterCountsCache?.counts[filter, default: 0] ?? 0
    }

    func selectedCount(in visible: [LibraryPhoto]) -> Int {
        let visibleURLs = Set(visible.map(\.file.url))
        return selectedURLs.intersection(visibleURLs).count
    }

    var selectedURLs: Set<URL> {
        gridSelection.selected.union(selectedPhotoURL.map { Set([$0]) } ?? [])
    }

    func count(for project: LibraryProject) -> Int {
        sidebarCounts.projects[project.id, default: 0]
    }

    func count(for folder: LibraryFolder, in project: LibraryProject? = nil) -> Int {
        let owner = project ?? projects.first { $0.id == selectedProjectID }
        guard let owner, owner.folderIDs.contains(folder.id) else { return 0 }
        return sidebarCounts.projectFolders[owner.id, default: [:]][folder.id, default: 0]
    }

    func count(for category: LibraryAlbum) -> Int {
        sidebarCounts.albums[category.id, default: 0]
    }

    func load() async {
        guard !loadStarted else { return }
        loadStarted = true
        let url = storeURL
        let result = await Task.detached(priority: .utility) { () -> Result<PhotoLibraryDocument, PhotoLibraryLoadError> in
            guard FileManager.default.fileExists(atPath: url.path) else { return .success(PhotoLibraryDocument()) }
            do {
                let data = try Data(contentsOf: url)
                let document = try JSONDecoder().decode(PhotoLibraryDocument.self, from: data)
                guard (1 ... 4).contains(document.schema)
                else { return .failure(.message("This Library catalog version isn’t supported.")) }
                return .success(document)
            } catch {
                return .failure(.message("Could not read the photo Library: \(error.localizedDescription)"))
            }
        }.value
        guard case let .success(decoded) = result else {
            if case let .failure(.message(message)) = result {
                error = message
            }
            loaded = true
            return
        }
        let document = decoded
        folders = document.folders
        // One row per photograph: a re-scan must never duplicate a URL, which
        // is the grid's identity.
        var seenURLs = Set<URL>()
        photos = document.photos.compactMap { photo in
            guard seenURLs.insert(photo.file.url).inserted else { return nil }
            var photo = photo
            photo.rating = min(5, max(0, photo.rating))
            return photo
        }
        albums = document.albums
        metadataSynced = document.metadataSynced
        needsMetadataMigration = !metadataSynced
        smartCollections = document.smartCollections
        projects = document.projects.map { old in
            var project = old
            let legacyPaths = old.photoPaths
            project.folderIDs.formUnion(photos.filter { legacyPaths.contains($0.file.url.standardizedFileURL.path) }.map(\.folderID))
            project.photoPaths = []
            return project
        }
        if projects.isEmpty, !folders.isEmpty {
            projects = [LibraryProject(id: UUID(), name: "Library", folderIDs: Set(folders.map(\.id)))]
        }
        selectedProjectID = document.selectedProjectID.flatMap { id in projects.contains(where: { $0.id == id }) ? id : nil }
            ?? projects.first?.id
        filter = document.filter
        beginFolderAccess()
        await refresh()
        dropDuplicateRows()
        normalizeAlbumMembership()
        selectedAlbumID = document.selectedAlbumID.flatMap { id in albums.contains(where: { $0.id == id }) ? id : nil }
            ?? albums.first(where: { $0.parentID == nil })?.id
            ?? albums.first?.id
        loaded = true
        persist()
    }

    struct FolderImportResult {
        let importedCount: Int
        let scannedCount: Int
        let failures: [String]
    }

    func importFolders(_ urls: [URL]) async {
        if selectedProjectID == nil {
            if projects.isEmpty {
                projects.append(LibraryProject(id: UUID(), name: "Library"))
            }
            selectedProjectID = projects.first?.id
        }
        guard let projectID = selectedProjectID else { return }
        _ = await importFolders(urls, to: projectID)
    }

    /// Adds selected photo files or whole folders to one album or folder.
    /// Files are cataloged in place; folders keep their existing scan path.
    @discardableResult
    func addPhotos(_ urls: [URL], to albumID: UUID) async -> [String] {
        guard !urls.isEmpty, albums.contains(where: { $0.id == albumID }) else {
            return ["Choose photos and a destination album first."]
        }
        let targetRoot = collectionRootID(of: albumID)
        let directoryURLs = urls.filter {
            (try? $0.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true
        }
        let fileURLs = urls.filter {
            (try? $0.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) != true
        }
        var failures: [String] = []
        if !directoryURLs.isEmpty {
            if selectedProjectID == nil {
                if projects.isEmpty {
                    projects.append(LibraryProject(id: UUID(), name: "Library"))
                }
                selectedProjectID = projects.first?.id
            }
            if let projectID = selectedProjectID {
                let result = await importFolders(directoryURLs, to: projectID)
                failures.append(contentsOf: result.failures)
            }
        }
        var directoryIDs = Set<UUID>()
        for directory in directoryURLs {
            let path = directory.standardizedFileURL.path
            if let folder = folders.first(where: {
                URL(fileURLWithPath: $0.path).standardizedFileURL.path == path
            }) {
                directoryIDs.insert(folder.id)
            }
        }
        var added = Set<URL>()
        for fileURL in fileURLs {
            let standardized = fileURL.standardizedFileURL
            guard PhotoFolder.extensions.contains(standardized.pathExtension.lowercased()) else {
                failures.append("Skipped \(fileURL.lastPathComponent): unsupported photograph format.")
                continue
            }
            guard let folderID = attachFolder(standardized.deletingLastPathComponent()) else {
                failures.append("Could not read the folder holding \(fileURL.lastPathComponent).")
                continue
            }
            if let index = photos.firstIndex(where: {
                $0.file.url.standardizedFileURL == standardized
            }) {
                photos[index].albumIDs.insert(albumID)
                photos[index].albumIDs.insert(targetRoot)
            } else if added.insert(standardized).inserted {
                var photo = LibraryPhoto(file: PhotoFile(url: standardized), folderID: folderID)
                photo.albumIDs = [albumID, targetRoot]
                photos.append(photo)
            }
        }
        for index in photos.indices where directoryIDs.contains(photos[index].folderID) {
            photos[index].albumIDs.insert(albumID)
            photos[index].albumIDs.insert(targetRoot)
        }
        normalizeAlbumMembership()
        persist()
        return failures
    }

    /// Makes a source folder part of the Library without scanning it.
    private func attachFolder(_ url: URL) -> UUID? {
        let standardized = url.standardizedFileURL
        if let existing = folders.first(where: {
            URL(fileURLWithPath: $0.path).standardizedFileURL.path == standardized.path
        }) {
            if let projectID = selectedProjectID,
               let index = projects.firstIndex(where: { $0.id == projectID }) {
                projects[index].folderIDs.insert(existing.id)
            }
            return existing.id
        }
        if projects.isEmpty {
            projects.append(LibraryProject(id: UUID(), name: "Library"))
        }
        if selectedProjectID == nil {
            selectedProjectID = projects.first?.id
        }
        guard let projectID = selectedProjectID,
              let index = projects.firstIndex(where: { $0.id == projectID }) else { return nil }
        let bookmark = try? standardized.bookmarkData(options: [.withSecurityScope],
                                                       includingResourceValuesForKeys: nil, relativeTo: nil)
        let folder = LibraryFolder(id: UUID(), path: standardized.path, bookmark: bookmark)
        folders.append(folder)
        projects[index].folderIDs.insert(folder.id)
        if standardized.startAccessingSecurityScopedResource() {
            scopedFolders[folder.id] = standardized
        }
        return folder.id
    }

    func importFolders(_ urls: [URL], to projectID: UUID,
                       onProgress: @escaping @MainActor (Int, Int) -> Void = { _, _ in }) async -> FolderImportResult
    {
        guard let projectIndex = projects.firstIndex(where: { $0.id == projectID }) else {
            return FolderImportResult(importedCount: 0, scannedCount: 0, failures: ["The destination project no longer exists."])
        }
        var importedFolderIDs = Set<UUID>()
        var failures: [String] = []
        let initialPhotoURLs = Set(projectPhotos(projects[projectIndex]).map(\.file.url.standardizedFileURL))
        var foldersByPath = Dictionary(folders.map { (URL(fileURLWithPath: $0.path).standardizedFileURL.path, $0.id) },
                                       uniquingKeysWith: { first, _ in first })
        for url in urls {
            let standardized = url.standardizedFileURL
            if let existingID = foldersByPath[standardized.path] {
                importedFolderIDs.insert(existingID)
                continue
            }
            let bookmark = try? url.bookmarkData(options: [.withSecurityScope],
                                                 includingResourceValuesForKeys: nil, relativeTo: nil)
            let folder = LibraryFolder(id: UUID(), path: url.path, bookmark: bookmark)
            folders.append(folder)
            foldersByPath[standardized.path] = folder.id
            importedFolderIDs.insert(folder.id)
            if url.startAccessingSecurityScopedResource() {
                scopedFolders[folder.id] = url
            }
        }
        guard !importedFolderIDs.isEmpty else {
            return FolderImportResult(importedCount: 0, scannedCount: 0,
                                      failures: failures.isEmpty ? ["Choose at least one source folder."] : failures)
        }
        projects[projectIndex].folderIDs.formUnion(importedFolderIDs)
        persist()
        await failures.append(contentsOf: refresh(projectID: projectID, afterCurrent: true, onProgress: onProgress))
        guard let updatedProjectIndex = projects.firstIndex(where: { $0.id == projectID }) else {
            return FolderImportResult(importedCount: 0, scannedCount: importedFolderIDs.count,
                                      failures: ["The destination project was removed during import."])
        }
        let importedCount = projectPhotos(projects[updatedProjectIndex])
            .filter { !initialPhotoURLs.contains($0.file.url.standardizedFileURL) }.count
        return FolderImportResult(importedCount: importedCount, scannedCount: importedFolderIDs.count, failures: failures)
    }

    /// Bring the folder already open in Edit into the selected Library
    /// project. Edit stores sidecars beside source files; Library stores
    /// folder membership separately, so this keeps both views on the same set.
    func syncEditedPhoto(_ photoURL: URL) async {
        await load()
        let folderURL = photoURL.deletingLastPathComponent().standardizedFileURL
        let photoPath = photoURL.standardizedFileURL.path
        let owner = folders.first(where: {
            URL(fileURLWithPath: $0.path).standardizedFileURL == folderURL
        }).flatMap { folder in
            projects.first { $0.folderIDs.contains(folder.id) }
        } ?? projects.first { $0.photoPaths.contains(photoPath) }
        if let owner {
            // The review the user was in stands: coming back from Edit keeps
            // the project, folder, group and filter, and only the photograph
            // follows them here.
            if selectedProjectID != owner.id {
                selectedProjectID = owner.id
            }
            if let photo = photos.first(where: { $0.file.url.standardizedFileURL.path == photoPath }) {
                selectedPhotoURL = photo.file.url
                return
            }
            // Folder is already known but this file is new. Refresh it so the
            // new photograph cannot wait for an unrelated Library pass.
            _ = await importFolders([folderURL], to: owner.id)
            if let photo = photos.first(where: { $0.file.url.standardizedFileURL.path == photoPath }) {
                selectedPhotoURL = photo.file.url
            }
            return
        }
        if selectedProjectID == nil {
            if projects.isEmpty {
                createProject(named: "Library")
            } else {
                selectedProjectID = projects.first?.id
            }
        }
        await importFolders([folderURL])
    }

    func removeFolder(_ id: UUID) {
        guard let projectIndex = projects.firstIndex(where: { $0.id == selectedProjectID }) else { return }
        projects[projectIndex].folderIDs.remove(id)
        persist()
    }

    private func projectPhotos(_ project: LibraryProject) -> [LibraryPhoto] {
        photos.filter {
            let path = $0.file.url.standardizedFileURL.path
            return (project.folderIDs.contains($0.folderID) || project.photoPaths.contains(path))
                && !project.excludedPhotoPaths.contains(path)
        }
    }

    private func foldersForProject(_ project: LibraryProject, records: [LibraryPhoto]) -> [LibraryFolder] {
        let folderIDs = project.folderIDs.union(records.map(\.folderID))
        return folders.filter { folderIDs.contains($0.id) }
    }

    private static func projectFileName(_ name: String) -> String {
        let invalid = CharacterSet(charactersIn: "/:")
        let safe = name.components(separatedBy: invalid).joined(separator: "-")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        return "\(safe.isEmpty ? "Project" : safe).negproject"
    }

    @discardableResult
    func refresh(projectID: UUID? = nil, afterCurrent: Bool = false,
                 onProgress: (@MainActor (Int, Int) -> Void)? = nil) async -> [String]
    {
        if let activeRefresh {
            let currentProjectID = activeRefreshProjectID
            let currentRefreshID = activeRefreshID
            let result = await activeRefresh.value
            if afterCurrent || currentProjectID != projectID {
                if activeRefreshID == currentRefreshID {
                    self.activeRefresh = nil
                    activeRefreshProjectID = nil
                    activeRefreshID = nil
                    refreshing = false
                }
                return await refresh(projectID: projectID, onProgress: onProgress)
            }
            return result
        }
        refreshing = true
        let targetProjectID = projectID ?? selectedProjectID
        activeRefreshProjectID = targetProjectID
        let refreshID = UUID()
        activeRefreshID = refreshID
        let task = Task { await self.refreshNow(projectID: targetProjectID, onProgress: onProgress) }
        activeRefresh = task
        let failures = await task.value
        if activeRefreshID == refreshID {
            activeRefresh = nil
            activeRefreshProjectID = nil
            activeRefreshID = nil
            refreshing = false
        }
        return failures
    }

    private func refreshNow(projectID: UUID?, onProgress: (@MainActor (Int, Int) -> Void)? = nil) async -> [String] {
        refreshProgress = 0
        let activeFolderIDs = projects.first(where: { $0.id == projectID })?.folderIDs ?? []
        let sources = folders.filter { activeFolderIDs.contains($0.id) }.map { ($0.id, $0.resolvedURL()) }
        refreshTotal = sources.count
        let scans = await withTaskGroup(of: (UUID, [PhotoFile]?, String?).self, returning: [(UUID, [PhotoFile]?, String?)].self) { group in
            var nextSource = 0
            var results: [(UUID, [PhotoFile]?, String?)] = []
            for _ in 0 ..< min(2, sources.count) {
                let (id, url) = sources[nextSource]
                nextSource += 1
                group.addTask {
                    do { return try (id, PhotoFolder.snapshot(in: url), nil) }
                    catch { return (id, nil, "Couldn’t scan “\(url.lastPathComponent)”: \(error.localizedDescription)") }
                }
            }
            while let result = await group.next() {
                results.append(result)
                refreshProgress += 1
                onProgress?(refreshProgress, refreshTotal)
                if nextSource < sources.count {
                    let (id, url) = sources[nextSource]
                    nextSource += 1
                    group.addTask {
                        do { return try (id, PhotoFolder.snapshot(in: url), nil) }
                        catch { return (id, nil, "Couldn’t scan “\(url.lastPathComponent)”: \(error.localizedDescription)") }
                    }
                }
            }
            return results
        }
        // A cancelled caller must not publish a partial multi-folder scan.
        guard !Task.isCancelled else { return [] }
        var previousByFolder = Dictionary(grouping: photos, by: \.folderID)
        var refreshedPhotos = photos.filter { !activeFolderIDs.contains($0.folderID) }
        for (folderID, files, _) in scans {
            // A folder removed while its scan runs must not reappear.
            guard activeFolderIDs.contains(folderID), let files else { continue }
            let previous = previousByFolder.removeValue(forKey: folderID) ?? []
            // New files follow the albums their neighbours in this source
            // folder already belong to; the first import files them explicitly.
            let inheritedAlbumIDs = Set(previous.flatMap(\.albumIDs))
            var byName = Dictionary(uniqueKeysWithValues: previous.map { ($0.file.name, $0) })
            for name in Array(byName.keys) {
                byName[name]?.missing = true
            }
            for file in files {
                if var old = byName[file.name] {
                    old.file = file
                    old.missing = false
                    byName[file.name] = old
                } else {
                    var added = LibraryPhoto(file: file, folderID: folderID)
                    added.albumIDs = inheritedAlbumIDs
                    byName[file.name] = added
                }
            }
            refreshedPhotos.append(contentsOf: byName.values)
        }
        if scans.contains(where: { $0.1 != nil }) {
            // Keep only folders this pass did not scan; a scanned folder is
            // already represented by its merged rows above.
            let scannedFolders = Set(scans.filter { $0.1 != nil }.map(\.0))
            refreshedPhotos.append(contentsOf: previousByFolder
                .filter { !scannedFolders.contains($0.key) }
                .values.joined())
            photos = refreshedPhotos.sorted { $0.file.url.path < $1.file.url.path }
            dropDuplicateRows()
            normalizeAlbumMembership()
            if projectID == selectedProjectID {
                error = refreshError(for: scans)
            }
            persist()
        } else if !sources.isEmpty, projectID == selectedProjectID {
            error = refreshError(for: scans)
        }
        if let selectedPhotoURL, !photos.contains(where: { $0.file.url == selectedPhotoURL }) {
            self.selectedPhotoURL = nil
        }
        return scans.compactMap(\.2)
    }

    private func refreshError(for scans: [(UUID, [PhotoFile]?, String?)]) -> String? {
        let failed = scans.compactMap { id, files, _ in
            files == nil ? folders.first(where: { $0.id == id })?.name : nil
        }
        guard !failed.isEmpty else { return nil }
        let shown = failed.prefix(3).joined(separator: ", ")
        let remaining = failed.count - min(failed.count, 3)
        let extra = remaining > 0 ? " and \(remaining) more" : ""
        return "Couldn’t read \(shown)\(extra). Check folder access and retry."
    }

    func setRating(_ rating: Int, for url: URL? = nil) {
        guard let target = url ?? selectedPhotoURL else { return }
        setRating(rating, for: [target])
    }

    func setRating(_ rating: Int, for urls: [URL]) {
        let targets = Set(urls)
        guard !targets.isEmpty else { return }
        let boundedRating = min(5, max(0, rating))
        var changed = false
        for index in photos.indices where targets.contains(photos[index].file.url) && photos[index].rating != boundedRating {
            photos[index].rating = boundedRating
            changed = true
        }
        guard changed else { return }
        persist()
        metadataChanged?(targets)
    }

    func setFlag(_ flag: LibraryFlag, for url: URL? = nil) {
        guard let target = url ?? selectedPhotoURL else { return }
        setFlag(flag, for: [target])
    }

    func setFlag(_ flag: LibraryFlag, for urls: [URL]) {
        let targets = Set(urls)
        guard !targets.isEmpty else { return }
        var changed = false
        for index in photos.indices where targets.contains(photos[index].file.url) && photos[index].flag != flag {
            photos[index].flag = flag
            changed = true
        }
        guard changed else { return }
        persist()
        metadataChanged?(targets)
    }

    // MARK: Cull analysis

    func beginCullAnalysis(total: Int) {
        analyzingCull = true
        cullProgress = 0
        cullTotal = total
        cullError = nil
    }

    func noteCullProgress() {
        cullProgress += 1
    }

    func endCullAnalysis() {
        analyzingCull = false
    }

    /// Stores each frame's measurements in one catalog write.
    func applyCull(_ analyses: [URL: CullAnalysis], clearing: [URL] = []) {
        let clearing = Set(clearing)
        guard !analyses.isEmpty || !clearing.isEmpty else { return }
        var updated = photos
        var changed = false
        for index in updated.indices {
            let url = updated[index].file.url
            if let analysis = analyses[url] {
                updated[index].analysis = analysis
                changed = true
            } else if clearing.contains(url), updated[index].analysis != nil {
                // A failed reanalysis must not leave the old measurements in
                // place: the next review has to retry the frame.
                updated[index].analysis = nil
                changed = true
            }
        }
        guard changed else { return }
        photos = updated
        cullError = nil
        persist()
    }

    /// Applies duplicate and scene IDs; nil clears the old group.
    func applyCullGrouping(duplicates: [URL: String?], scenes: [URL: String?]) {
        var updated = photos
        var changed = false
        for index in updated.indices {
            let url = updated[index].file.url
            if let duplicate = duplicates[url] {
                updated[index].analysis?.duplicateGroupID = duplicate
                changed = true
            }
            if let scene = scenes[url] {
                updated[index].analysis?.sceneGroupID = scene
                changed = true
            }
        }
        guard changed else { return }
        photos = updated
        cullError = nil
        persist()
    }

    /// Assigns each face its clustered person, keeping the IDs in the catalog.
    func applyCullPeople(_ people: [URL: [Int: String]]) {
        guard !people.isEmpty else { return }
        var updated = photos
        var changed = false
        for index in updated.indices {
            guard let assignments = people[updated[index].file.url],
                  var faces = updated[index].analysis?.faces
            else { continue }
            for faceIndex in faces.indices {
                // A face whose embedding failed this run has no match; clear
                // the person a previous run gave it instead of leaving it.
                faces[faceIndex].personID = assignments[faces[faceIndex].faceIndex]
            }
            updated[index].analysis?.faces = faces
            changed = true
        }
        guard changed else { return }
        photos = updated
        persist()
    }

    func cullFail(_ message: String) {
        cullError = message
    }

    /// Drops photographs the cull review moved to the Trash. Their catalog
    /// rows are only references; the files and sidecars are already gone.
    func removeCullPhotos(_ urls: Set<URL>) {
        guard !urls.isEmpty else { return }
        let kept = photos.filter { !urls.contains($0.file.url) }
        guard kept.count != photos.count else { return }
        photos = kept
        if let selectedPhotoURL, urls.contains(selectedPhotoURL) { self.selectedPhotoURL = nil }
        gridSelection.prune(to: Set(kept.map(\.file.url)))
        persist()
    }

    /// Puts back the catalog rows a cull delete removed, at their old
    /// positions, when Edit's Undo returns the files from the Trash.
    func restoreCullPhotos(_ rows: [(index: Int, photo: LibraryPhoto)]) {
        guard !rows.isEmpty else { return }
        var updated = photos
        let present = Set(updated.map(\.file.url))
        for row in rows.sorted(by: { $0.index < $1.index }) where !present.contains(row.photo.file.url) {
            updated.insert(row.photo, at: min(row.index, updated.count))
        }
        guard updated.count != photos.count else { return }
        photos = updated
        persist()
    }

    /// Takes rating and flag for the photographs Edit already knows here, so
    /// a decision made there shows at once instead of after a folder scan.
    func adopt(_ summaries: [URL: LibrarySummary]) {
        var changed = false
        for index in photos.indices {
            guard let summary = summaries[photos[index].file.url] else { continue }
            if take(summary, at: index) {
                changed = true
            }
        }
        if changed {
            persist()
        }
    }

    /// The catalog's own ratings and flags are in the sidecars now, so the
    /// sidecar is the one decision Edit and Library share from here on.
    func markMetadataMigrated() {
        guard needsMetadataMigration else { return }
        needsMetadataMigration = false
        metadataSynced = true
        persist()
    }

    /// Takes each photograph's rating and flag from its sidecar, where Edit
    /// keeps them, so a reject or a pick is one decision in both views and
    /// after a relaunch. Reads off the main actor.
    func reloadMetadata(for urls: [URL]? = nil) async {
        guard let store else { return }
        let wanted = urls.map { Set($0.map(\.standardizedFileURL)) }
        let targets = photos.filter { photo in
            !photo.missing && (wanted?.contains(photo.file.url.standardizedFileURL) ?? true)
        }.map(\.file.url)
        guard !targets.isEmpty else { return }
        let summaries = await Task.detached(priority: .utility) {
            var read: [URL: LibrarySummary] = [:]
            for url in targets where !Task.isCancelled {
                guard let sidecar = try? store.read(photo: url) else { continue }
                read[url] = sidecar.summary
            }
            return read
        }.value
        guard !summaries.isEmpty, !Task.isCancelled else { return }
        var changed = false
        for index in photos.indices {
            guard let summary = summaries[photos[index].file.url] else { continue }
            if take(summary, at: index) {
                changed = true
            }
        }
        if changed {
            persist()
        }
    }

    /// The catalog takes `summary`'s rating and flag for photograph `index`;
    /// whether that changed anything. Edits stay where they belong, in the
    /// sidecar, which this only reads for them.
    private func take(_ summary: LibrarySummary, at index: Int) -> Bool {
        let flag = Self.flag(summary.flag)
        guard photos[index].rating != summary.rating || photos[index].flag != flag else { return false }
        photos[index].rating = summary.rating
        photos[index].flag = flag
        return true
    }

    private static func flag(_ flag: PhotoSidecar.Flag?) -> LibraryFlag {
        switch flag {
        case .pick: .picked
        case .reject: .rejected
        case nil: .none
        }
    }

    func setClientPick(_ value: Bool, for url: URL? = nil) {
        update(url) { $0.clientPicked = value }
    }

    func setExportQueued(_ value: Bool, for url: URL? = nil) {
        update(url) { $0.selectedForExport = value }
    }

    func setExportQueued(_ value: Bool, for urls: [URL]) {
        let targets = Set(urls)
        guard !targets.isEmpty else { return }
        var changed = false
        for index in photos.indices where targets.contains(photos[index].file.url) && photos[index].selectedForExport != value {
            photos[index].selectedForExport = value
            changed = true
        }
        if changed {
            persist()
        }
    }

    /// Creates a top-level collection, or a folder inside one when `parentID`
    /// is given. Collections belong to the Library, not to a project.
    @discardableResult
    func createAlbum(named name: String, parentID: UUID? = nil) -> UUID? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty,
              !albums.contains(where: { $0.parentID == parentID
                      && $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame
              })
        else { return nil }
        let album = LibraryAlbum(id: UUID(), name: name, parentID: parentID)
        albums.append(album)
        selectedAlbumID = album.id
        selectedSmartCollectionID = nil
        filter = .all
        persist()
        return album.id
    }

    /// The top-level collection a folder belongs to.
    func collectionRootID(of id: UUID) -> UUID {
        var current = id
        while let album = albums.first(where: { $0.id == current }), let parent = album.parentID {
            current = parent
        }
        return current
    }

    /// Files a selection under `targetID`, replacing its membership in `sourceID`'s
    /// subtree. A move inside one album keeps its root membership; a move across
    /// albums leaves the old album entirely.
    func move(_ urls: Set<URL>, from sourceID: UUID?, to targetID: UUID) {
        guard !urls.isEmpty, albums.contains(where: { $0.id == targetID }) else { return }
        let targetRoot = collectionRootID(of: targetID)
        for index in photos.indices where urls.contains(photos[index].file.url) {
            let sourceRoot = sourceID.map(collectionRootID(of:))
            if let sourceRoot, sourceRoot != targetRoot {
                photos[index].albumIDs.subtract(collectionIDs(in: sourceRoot))
            } else if let sourceID {
                photos[index].albumIDs.subtract(collectionIDs(in: sourceID))
            }
            photos[index].albumIDs.insert(targetID)
            photos[index].albumIDs.insert(targetRoot)
        }
        if let sourceID, selectedAlbumID == sourceID {
            selectedAlbumID = targetID
        }
        pruneGridSelection(to: scopePhotos.map(\.file.url))
        persist()
    }

    /// Every collection below `id`, including `id` itself.
    func collectionIDs(in id: UUID) -> Set<UUID> {
        var ids: Set<UUID> = [id]
        var frontier = [id]
        while let current = frontier.popLast() {
            for album in albums where album.parentID == current && !ids.contains(album.id) {
                ids.insert(album.id)
                frontier.append(album.id)
            }
        }
        return ids
    }

    func renameCategory(_ id: UUID, to name: String) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, let index = albums.firstIndex(where: { $0.id == id }),
              !albums.contains(where: { $0.id != id && $0.parentID == albums[index].parentID
                      && $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame
              }) else { return }
        albums[index].name = name
        persist()
    }

    /// Deletes an album or folder. Returns a message when a top-level album
    /// still owns photographs that no other album would keep.
    @discardableResult
    func deleteAlbum(_ id: UUID) -> String? {
        guard let album = albums.first(where: { $0.id == id }) else { return nil }
        let doomed = collectionIDs(in: id)
        let survivingAlbumIDs = Set(albums.map(\.id)).subtracting(doomed)
        if !album.isFolder {
            let orphaned = photos.filter { photo in
                !photo.albumIDs.isDisjoint(with: doomed)
                    && photo.albumIDs.isDisjoint(with: survivingAlbumIDs)
            }.count
            if orphaned > 0 {
                let noun = orphaned == 1 ? "photo" : "photos"
                let verb = orphaned == 1 ? "is" : "are"
                return "“\(album.name)” still holds \(orphaned) \(noun) that \(verb) in no other album. Add them to another album first, then delete it."
            }
        }
        // Deleting a folder removes its grouping, never its photos' place in
        // the album. Root membership stays even when the folder was their only
        // membership before the migration.
        let preservedRoot = album.isFolder ? collectionRootID(of: id) : nil
        albums.removeAll { doomed.contains($0.id) }
        for index in photos.indices {
            guard !photos[index].albumIDs.isDisjoint(with: doomed) else { continue }
            photos[index].albumIDs.subtract(doomed)
            if let preservedRoot, albums.contains(where: { $0.id == preservedRoot }) {
                photos[index].albumIDs.insert(preservedRoot)
            }
        }
        if let selectedAlbumID, doomed.contains(selectedAlbumID) {
            self.selectedAlbumID = preservedRoot ?? albums.first(where: { $0.parentID == nil })?.id ?? albums.first?.id
        }
        pruneGridSelection(to: scopePhotos.map(\.file.url))
        persist()
        return nil
    }

    func addSelectedPhoto(to albumID: UUID) {
        guard let selectedPhoto else { return }
        addToBin([selectedPhoto], binID: albumID)
    }

    func addToBin(_ targets: [LibraryPhoto], binID: UUID) {
        let urls = Set(targets.map(\.file.url))
        guard !urls.isEmpty, albums.contains(where: { $0.id == binID }) else { return }
        let rootID = collectionRootID(of: binID)
        var changed = false
        for index in photos.indices where urls.contains(photos[index].file.url) {
            guard !photos[index].albumIDs.contains(binID)
                    || !photos[index].albumIDs.contains(rootID) else { continue }
            photos[index].albumIDs.insert(binID)
            photos[index].albumIDs.insert(rootID)
            changed = true
        }
        if changed {
            persist()
        }
    }

    func categories(for projectID: UUID) -> [LibraryAlbum] {
        albums.filter { $0.projectID == projectID }.sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
    }

    func selectProject(_ id: UUID) {
        guard projects.contains(where: { $0.id == id }) else { return }
        selectedProjectID = id
        selectedSmartCollectionID = nil
        filter = .all
        persist()
    }

    func selectGroup(_ id: UUID) {
        guard let group = albums.first(where: { $0.id == id }),
              let projectID = group.projectID,
              projects.contains(where: { $0.id == projectID }) else { return }
        selectedProjectID = projectID
        selectedAlbumID = id
        selectedSmartCollectionID = nil
        filter = .all
        persist()
    }

    func selectReviewFilter(_ filter: LibraryFilter) {
        selectedSmartCollectionID = nil
        self.filter = filter
        persist()
    }

    /// Removes photographs from an album or folder. From a folder, root album
    /// membership stays. Returns a message when a top-level album removal would
    /// leave a photograph in no album at all.
    @discardableResult
    func removeFromBin(_ targets: [LibraryPhoto], binID: UUID) -> String? {
        let urls = Set(targets.map(\.file.url))
        guard !urls.isEmpty, let album = albums.first(where: { $0.id == binID }) else { return nil }
        // Removing from a folder clears that folder and its subfolders from
        // the photograph; the root album membership stays.
        let removed = collectionIDs(in: binID)
        let preservedRoot = album.isFolder ? collectionRootID(of: binID) : nil
        let affected = photos.filter { photo in
            urls.contains(photo.file.url) && !photo.albumIDs.isDisjoint(with: removed)
        }
        if preservedRoot == nil {
            let orphaned = affected.filter { $0.albumIDs.subtracting(removed).isEmpty }.count
            if orphaned > 0 {
                let noun = orphaned == 1 ? "photo" : "photos"
                let verb = orphaned == 1 ? "is" : "are"
                return "“\(album.name)” is the only album holding \(orphaned) \(noun) that \(verb) selected. Add them to another album first."
            }
        }
        var changed = false
        for index in photos.indices where urls.contains(photos[index].file.url) {
            guard !photos[index].albumIDs.isDisjoint(with: removed) else { continue }
            let before = photos[index].albumIDs
            photos[index].albumIDs.subtract(removed)
            if let preservedRoot { photos[index].albumIDs.insert(preservedRoot) }
            if photos[index].albumIDs != before { changed = true }
        }
        if changed {
            pruneGridSelection(to: scopePhotos.map(\.file.url))
            persist()
        }
        return nil
    }

    func createSmartCollection(named name: String, filter: LibraryFilter) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return }
        let collection = SmartLibraryCollection(id: UUID(), name: name, filter: filter)
        smartCollections.append(collection)
        selectedSmartCollectionID = collection.id
        selectedProjectID = nil
        persist()
    }

    func deleteSmartCollection(_ id: UUID) {
        smartCollections.removeAll { $0.id == id }
        if selectedSmartCollectionID == id {
            selectedSmartCollectionID = nil
        }
        persist()
    }

    func createProject(named name: String) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, !projects.contains(where: { $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame }) else { return }
        let project = LibraryProject(id: UUID(), name: name)
        projects.append(project)
        selectedProjectID = project.id
        selectedSmartCollectionID = nil
        filter = .all
        persist()
    }

    func renameProject(_ id: UUID, to newName: String) throws {
        let name = newName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, let index = projects.firstIndex(where: { $0.id == id }) else { return }
        guard !projects.contains(where: { $0.id != id && $0.name.localizedCaseInsensitiveCompare(name) == .orderedSame }) else {
            throw EngineError(message: "A project named “\(name)” already exists.")
        }
        var renamed = projects[index]
        renamed.name = name
        if let oldPath = renamed.projectFilePath {
            let oldURL = URL(fileURLWithPath: oldPath)
            if FileManager.default.fileExists(atPath: oldPath) {
                let safeName = Self.projectFileName(name)
                let newURL = oldURL.deletingLastPathComponent().appendingPathComponent(safeName)
                if oldURL.standardizedFileURL != newURL.standardizedFileURL,
                   FileManager.default.fileExists(atPath: newURL.path)
                {
                    throw EngineError(message: "A project file named “\(safeName)” already exists in that location.")
                }
                let records = projectPhotos(renamed)
                let folders = foldersForProject(renamed, records: records)
                var portable = renamed
                portable.projectFilePath = nil
                let document = LibraryProjectDocument(project: portable, folders: folders, photos: records,
                                                      albums: categories(for: id))
                let encoder = JSONEncoder()
                encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
                let data = try encoder.encode(document)
                let moved = oldURL.standardizedFileURL != newURL.standardizedFileURL
                if moved {
                    try FileManager.default.moveItem(at: oldURL, to: newURL)
                }
                do {
                    try data.write(to: newURL, options: .atomic)
                } catch {
                    if moved {
                        try? FileManager.default.moveItem(at: newURL, to: oldURL)
                    }
                    throw error
                }
                renamed.projectFilePath = newURL.path
            } else {
                renamed.projectFilePath = nil
            }
        }
        projects[index] = renamed
        persist()
    }

    func deleteProject(_ id: UUID) {
        let categoryIDs = Set(albums.filter { $0.projectID == id }.map(\.id))
        projects.removeAll { $0.id == id }
        albums.removeAll { $0.projectID == id }
        for index in photos.indices {
            photos[index].albumIDs.subtract(categoryIDs)
        }
        if selectedProjectID == id {
            selectedProjectID = projects.first?.id
        }
        // Deleting legacy project categories must not leave photographs
        // outside every album; this repairs them like any other load path.
        normalizeAlbumMembership()
        persist()
    }

    func add(_ photos: [LibraryPhoto], to projectID: UUID) {
        guard let index = projects.firstIndex(where: { $0.id == projectID }) else { return }
        projects[index].photoPaths.formUnion(photos.map(\.file.url.standardizedFileURL.path))
        projects[index].excludedPhotoPaths.subtract(photos.map(\.file.url.standardizedFileURL.path))
        persist()
    }

    /// Removes every rejected photograph in the current scope from its
    /// folder's listing, keeping the reject. Rejected still lists them, so
    /// it can be reviewed or put back, and the file, its sidecar and
    /// the catalog entry stay as they are.
    @discardableResult
    func removeRejectedFromFolders() -> Int {
        let targets = scopePhotos.filter { $0.flag == .rejected && $0.removedFromFolder != true }
        guard !targets.isEmpty else { return 0 }
        let urls = Set(targets.map(\.file.url))
        for index in photos.indices where urls.contains(photos[index].file.url) {
            photos[index].removedFromFolder = true
        }
        pruneGridSelection(to: filteredPhotos().map(\.file.url))
        persist()
        return targets.count
    }

    /// Puts every rejected photograph removed from its folder in the current
    /// scope back into that folder's listing. The reject is unchanged.
    @discardableResult
    func restoreRejectedToFolders() -> Int {
        let targets = scopePhotos.filter { $0.removedFromFolder == true }
        guard !targets.isEmpty else { return 0 }
        let urls = Set(targets.map(\.file.url))
        for index in photos.indices where urls.contains(photos[index].file.url) {
            photos[index].removedFromFolder = nil
        }
        persist()
        return targets.count
    }

    func remove(_ photos: [LibraryPhoto], from projectID: UUID) {
        guard let index = projects.firstIndex(where: { $0.id == projectID }) else { return }
        let paths = photos.map(\.file.url.standardizedFileURL.path)
        let folderIDs = projects[index].folderIDs
        projects[index].photoPaths.subtract(paths)
        projects[index].excludedPhotoPaths.formUnion(photos.filter { folderIDs.contains($0.folderID) }
            .map(\.file.url.standardizedFileURL.path))
        persist()
    }

    func exportProject(_ id: UUID, to url: URL) throws {
        guard let project = projects.first(where: { $0.id == id }) else { return }
        let records = projectPhotos(project)
        var portable = project
        portable.projectFilePath = nil
        let document = LibraryProjectDocument(project: portable,
                                              folders: foldersForProject(project, records: records),
                                              photos: records, albums: categories(for: id))
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try encoder.encode(document).write(to: url, options: .atomic)
        if let index = projects.firstIndex(where: { $0.id == id }) {
            projects[index].projectFilePath = url.standardizedFileURL.path
            persist()
        }
    }

    func importProject(from url: URL) async throws {
        let document = try await Task.detached(priority: .userInitiated) {
            let access = url.startAccessingSecurityScopedResource()
            defer {
                if access {
                    url.stopAccessingSecurityScopedResource()
                }
            }
            return try JSONDecoder().decode(LibraryProjectDocument.self, from: Data(contentsOf: url))
        }.value
        guard document.formatVersion == 1, !document.project.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw EngineError(message: "This Negs project file isn’t supported.")
        }

        // A source folder has one project owner. Validate the complete import
        // before touching the live catalog so a conflict cannot leave a partial
        // project or make the same folder appear under two projects.
        let currentOwners = Dictionary(folders.compactMap { folder in
            projects.first(where: { $0.folderIDs.contains(folder.id) })
                .map { (URL(fileURLWithPath: folder.path).standardizedFileURL.path, $0.name) }
        }, uniquingKeysWith: { first, _ in first })
        for folder in document.folders {
            let path = URL(fileURLWithPath: folder.path).standardizedFileURL.path
            if let owner = currentOwners[path] {
                throw EngineError(
                    message: "Cannot open this project because “\(folder.name)” already belongs to “\(owner)”. Remove that folder from its current project first."
                )
            }
        }
        let importedFolderIDs = Set(document.folders.map(\.id))
        guard document.photos.allSatisfy({ importedFolderIDs.contains($0.folderID) }) else {
            throw EngineError(message: "This Negs project is incomplete: one or more photographs reference a missing source folder.")
        }

        var project = document.project
        project.id = UUID()
        project.projectFilePath = nil
        let baseName = project.name
        var suffix = 2
        while projects.contains(where: { $0.name.localizedCaseInsensitiveCompare(project.name) == .orderedSame }) {
            project.name = "\(baseName) \(suffix)"
            suffix += 1
        }

        var folderIDs: [UUID: UUID] = [:]
        var foldersByPath = Dictionary(folders.map { (URL(fileURLWithPath: $0.path).standardizedFileURL.path, $0.id) },
                                       uniquingKeysWith: { first, _ in first })
        for folder in document.folders {
            let path = URL(fileURLWithPath: folder.path).standardizedFileURL.path
            if let existingID = foldersByPath[path] {
                folderIDs[folder.id] = existingID
            } else {
                var imported = folder
                imported.id = UUID()
                folderIDs[folder.id] = imported.id
                folders.append(imported)
                foldersByPath[path] = imported.id
            }
        }
        let oldCategoryIDs = Set(document.albums.map(\.id))
        var categoryIDs: [UUID: UUID] = [:]
        for category in document.albums {
            categoryIDs[category.id] = UUID()
        }
        let categoryByPath = Dictionary(document.photos.map {
            ($0.file.url.standardizedFileURL.path, $0.albumIDs.intersection(oldCategoryIDs))
        }, uniquingKeysWith: { first, _ in first })
        var knownPaths = Set(photos.map(\.file.url.standardizedFileURL.path))
        for record in document.photos {
            let path = record.file.url.standardizedFileURL.path
            if knownPaths.insert(path).inserted {
                var imported = record
                imported.folderID = folderIDs[record.folderID] ?? record.folderID
                imported.albumIDs = Set(categoryByPath[path, default: []].compactMap { categoryIDs[$0] })
                imported.missing = true
                photos.append(imported)
            } else if let index = photos.firstIndex(where: { $0.file.url.standardizedFileURL.path == path }) {
                photos[index].albumIDs.formUnion(categoryByPath[path, default: []].compactMap { categoryIDs[$0] })
            }
        }

        var importedCategories = document.albums
        for index in importedCategories.indices {
            importedCategories[index].id = categoryIDs[importedCategories[index].id] ?? UUID()
            importedCategories[index].projectID = project.id
        }
        albums.append(contentsOf: importedCategories)
        normalizeAlbumMembership()

        projects.append(project)
        selectedProjectID = project.id
        selectedSmartCollectionID = nil
        filter = .all
        beginFolderAccess()
        if let index = projects.firstIndex(where: { $0.id == project.id }) {
            projects[index].folderIDs = Set(folderIDs.values)
            projects[index].photoPaths = []
        }
        persist()
        await refresh()
    }

    private func update(_ url: URL?, _ change: (inout LibraryPhoto) -> Void) {
        guard let url = url ?? selectedPhotoURL,
              let index = photos.firstIndex(where: { $0.file.url == url }) else { return }
        change(&photos[index])
        persist()
    }

    private func beginFolderAccess() {
        for folder in folders where scopedFolders[folder.id] == nil {
            let url = folder.resolvedURL()
            if url.startAccessingSecurityScopedResource() {
                scopedFolders[folder.id] = url
            }
        }
    }

    /// Every photograph belongs to an album. A new import without an album
    /// context gets one real album instead of becoming invisible; every
    /// folder membership also implies its root album.
    private func normalizeAlbumMembership() {
        guard !photos.isEmpty else { return }
        if albums.isEmpty {
            albums.append(LibraryAlbum(id: UUID(), name: projects.first?.name ?? "Library"))
        }
        if selectedAlbumID == nil || !albums.contains(where: { $0.id == selectedAlbumID }) {
            selectedAlbumID = albums.first(where: { $0.parentID == nil })?.id ?? albums.first?.id
        }
        guard let fallbackID = selectedAlbumID else { return }
        let fallbackRoot = collectionRootID(of: fallbackID)
        let validIDs = Set(albums.map(\.id))
        let roots = Dictionary(uniqueKeysWithValues: albums.map {
            ($0.id, collectionRootID(of: $0.id))
        })
        for index in photos.indices {
            // A deleted album id is not membership. Repair it before the
            // empty-set fallback so stale catalogs cannot hide photographs.
            photos[index].albumIDs.formIntersection(validIDs)
            if photos[index].albumIDs.isEmpty {
                photos[index].albumIDs.insert(fallbackID)
                photos[index].albumIDs.insert(fallbackRoot)
            }
            let rootIDs = Set(photos[index].albumIDs.compactMap { roots[$0] })
            guard !rootIDs.isEmpty else { continue }
            photos[index].albumIDs.formUnion(rootIDs)
        }
    }

    /// One row per photograph: a re-scan must never duplicate a URL, which is
    /// the grid's identity.
    private func dropDuplicateRows() {
        var seen = Set<URL>()
        let unique = photos.filter { seen.insert($0.file.url).inserted }
        guard unique.count != photos.count else { return }
        photos = unique
    }

    private func persist() {
        // A Library that was never read must never write over the catalog.
        guard loaded else { return }
        dropDuplicateRows()
        persistenceRevision += 1
        let revision = persistenceRevision
        persistenceTask?.cancel()
        persistenceTask = Task { [weak self] in
            do { try await Task.sleep(nanoseconds: 100_000_000) } catch { return }
            guard let self, persistenceRevision == revision else { return }
            let document = PhotoLibraryDocument(folders: folders, photos: photos, albums: albums,
                                                smartCollections: smartCollections, projects: projects,
                                                selectedProjectID: selectedProjectID,
                                                selectedAlbumID: selectedAlbumID,
                                                filter: filter, metadataSynced: metadataSynced)
            do {
                try await PhotoLibraryDiskWriter.shared.save(document, owner: persistenceID,
                                                             revision: revision, to: storeURL)
            } catch {
                guard persistenceRevision == revision else { return }
                self.error = "Could not save the photo Library: \(error.localizedDescription)"
            }
        }
    }

    /// Quit waits for the latest catalog snapshot, including one still in the
    /// short coalescing window, so off-main persistence does not lose the last edit.
    func flushPersistence() async throws {
        guard loaded else { return }
        persistenceTask?.cancel()
        persistenceTask = nil
        persistenceRevision += 1
        let revision = persistenceRevision
        let document = PhotoLibraryDocument(folders: folders, photos: photos, albums: albums,
                                            smartCollections: smartCollections, projects: projects,
                                            selectedProjectID: selectedProjectID,
                                            selectedAlbumID: selectedAlbumID,
                                            filter: filter, metadataSynced: metadataSynced)
        try await PhotoLibraryDiskWriter.shared.save(document, owner: persistenceID, revision: revision, to: storeURL)
    }
}

import AppKit
import Foundation
import Observation
import UniformTypeIdentifiers

// The Library is one folder tree. Import copies photographs into it; every
// photograph's rating and flag live in the `.negs` file beside it, the same
// file the editor writes. Albums, projects and smart collections are
// deliberately absent. Culling is the OpenPhotoCull port in `MediaCull.swift`.

enum LibraryFlag: String, CaseIterable, Codable, Identifiable, Sendable {
    case none, picked, rejected
    var id: String { rawValue }

    var title: String {
        switch self {
        case .none: "Unflagged"
        case .picked: "Picked"
        case .rejected: "Rejected"
        }
    }

    var sidecar: PhotoSidecar.Flag? {
        switch self {
        case .picked: .pick
        case .rejected: .reject
        case .none: nil
        }
    }

    init(_ flag: PhotoSidecar.Flag?) {
        switch flag {
        case .pick: self = .picked
        case .reject: self = .rejected
        case nil: self = .none
        }
    }
}

/// The sidebar's set. `recent` is not a stored filter: it shows everything,
/// newest first. `missing` files are remembered paths that are no longer on
/// disk, so a disconnected drive does not erase the work done on it.
enum LibraryFilter: String, CaseIterable, Identifiable, Sendable {
    case all, unflagged, picked, rejected, unrated, fiveStar, missing

    var id: String { rawValue }

    var title: String {
        switch self {
        case .all: "All Assets"
        case .unflagged: "Unflagged"
        case .picked: "Picks"
        case .rejected: "Rejected"
        case .unrated: "Unrated"
        case .fiveStar: "Five Stars"
        case .missing: "Missing"
        }
    }

    var symbol: String {
        switch self {
        case .all: "square.grid.2x2"
        case .unflagged: "flag"
        case .picked: "flag.fill"
        case .rejected: "xmark.circle"
        case .unrated: "star"
        case .fiveStar: "star.fill"
        case .missing: "externaldrive.badge.exclamationmark"
        }
    }
}

enum LibrarySort: String, CaseIterable, Identifiable, Sendable {
    case newest, oldest, name, rating

    var id: String { rawValue }

    var title: String {
        switch self {
        case .newest: "Newest First"
        case .oldest: "Oldest First"
        case .name: "File Name"
        case .rating: "Rating"
        }
    }
}

/// One photograph on disk. Duplicates live in the sidecar and are edited in
/// Develop; the Library lists the photograph itself, once.
struct LibraryPerson: Identifiable, Hashable, Sendable {
    let id: String
    let count: Int
}

struct LibraryAsset: Identifiable, Sendable {
    var file: PhotoFile
    var rating = 0
    var flag: LibraryFlag = .none
    var missing = false
    var folder = ""
    var analysis: CullAnalysis?
    /// Width ÷ height as shown, read from the header when analysis has none.
    var aspect: CGFloat = PhotoAspects.fallback
    /// Why the sidecar's marks aren't used, when it is unreadable or newer.
    var problem: String?

    var id: URL { file.url }
    var url: URL { file.url }
    var isAnalyzed: Bool { analysis != nil }
    var folderLabel: String { folder.isEmpty ? "Library root" : folder }

    func matches(_ filter: LibraryFilter) -> Bool {
        switch filter {
        case .all: true
        case .unflagged: flag == .none
        case .picked: flag == .picked
        case .rejected: flag == .rejected
        case .unrated: rating == 0
        case .fiveStar: rating == 5
        case .missing: missing
        }
    }
}

/// OpenPhotoCull's review chips. They are independent from the sidebar's
/// rating/flag filter, exactly as upstream's filter row is.
enum CullFilter: String, CaseIterable, Identifiable, Sendable {
    case blurry, exposure, closedEyes, backFocus, duplicates

    var id: String { rawValue }

    var title: String {
        switch self {
        case .blurry: "Blurry"
        case .exposure: "Exposure"
        case .closedEyes: "Closed Eyes"
        case .backFocus: "Back Focus"
        case .duplicates: "Duplicates"
        }
    }

    var symbol: String {
        switch self {
        case .blurry: "camera.metering.unknown"
        case .exposure: "circle.lefthalf.filled"
        case .closedEyes: "eye.slash"
        case .backFocus: "scope"
        case .duplicates: "square.on.square"
        }
    }
}

private struct CullCache: Codable, Sendable {
    var entries: [String: CullAnalysis] = [:]
}

/// What a photograph was marked before it went offline. Known paths stay per
/// root, so disconnecting a drive never erases a rating it cannot currently read.
private struct KnownMark: Codable, Sendable {
    var rating = 0
    var flag: LibraryFlag = .none
}

private struct ScanFailure: Error, Sendable {
    var message: String
}

/// What a folder creation or import did, in words the Library can show.
struct LibraryFileReport: Sendable {
    var imported = 0
    var skipped = 0
    var failures: [String] = []

    var summary: String {
        var parts: [String] = []
        if imported > 0 { parts.append("Imported \(imported) photograph\(imported == 1 ? "" : "s")") }
        if skipped > 0 { parts.append("skipped \(skipped)") }
        if !failures.isEmpty {
            parts.append(failures.prefix(2).joined(separator: "; "))
            if failures.count > 2 { parts.append("and \(failures.count - 2) more") }
        }
        return parts.isEmpty ? "Nothing to import" : parts.joined(separator: "; ")
    }
}

enum LibraryFileError: LocalizedError {
    case noRoot
    case invalidName
    case alreadyExists(String)
    case destinationInsideSource

    var errorDescription: String? {
        switch self {
        case .noRoot: "Choose a Library folder first."
        case .invalidName: "Use a name without slashes or a leading dot."
        case let .alreadyExists(name): "“\(name)” already exists."
        case .destinationInsideSource: "Choose a destination outside the folder being imported."
        }
    }
}

@MainActor @Observable final class MediaLibrary {
    static let rootBookmarkKey = "negs.mediaLibrary.rootBookmark"
    static let rootPathKey = "negs.mediaLibrary.rootPath"
    static let knownPathsKey = "negs.mediaLibrary.knownPaths"
    static let knownMarksKey = "negs.mediaLibrary.knownMarks"
    nonisolated static let analysisCacheFile = "MediaCull.json"

    private(set) var rootURL: URL?
    private(set) var items: [LibraryAsset] = []
    /// Every folder under the root, empty ones included, as the sidebar's
    /// relative paths. Photographs alone would hide a folder just created.
    private(set) var folderPaths: [String] = []
    private(set) var isLoading = false
    private(set) var hasScanned = false
    private(set) var loadError: String?
    private(set) var isImporting = false

    var filter: LibraryFilter = .all
    var sort: LibrarySort = .newest
    var search = ""
    /// Set by a Statistics row; narrows the grid without touching marks.
    var cameraFilter: String?
    var unknownCameraFilter = false
    var lensFilter: String?
    var statFilter: LibraryStatsFilter?
    var dateFilter: LibraryStatsDateFilter?
    var folderFilter: String?
    /// A face cluster from the local cull analysis. The Library only displays
    /// the cluster IDs; naming people is not stored.
    var personFilter: String?
    /// Set by the shooting-calendar summary: only photographs with a capture
    /// date belong to the set that calendar counted.
    var requiresCaptureDate = false
    /// The range the Statistics page is showing. The page and the date filter
    /// its rows hand to the grid come from this one value, never two copies.
    var statsRange: LibraryStatsRange = .all
    var reviewFilters: Set<CullFilter> = []
    var selectedURLs: Set<URL> = []
    var currentURL: URL?
    var inspectorShown = true

    var cullSettings = CullSettings.load() {
        didSet {
            guard cullSettings != oldValue else { return }
            cullSettings.save()
        }
    }

    private(set) var cullProgress = 0
    private(set) var cullTotal = 0
    private(set) var isAnalyzing = false
    private(set) var cullFailure: String?

    /// Edit's store. The Library only reads and queues through it; the
    /// pending queue is what makes a mark visible before the disk write.
    @ObservationIgnored var store: SidecarStore?
    /// Told after a rating or flag changed in the Library, so Develop's
    /// folder model follows the same decision immediately.
    @ObservationIgnored var metadataChanged: ((Set<URL>) -> Void)?

    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private var scanGeneration = 0
    @ObservationIgnored private var analysisCache: [String: CullAnalysis] = [:]
    @ObservationIgnored private var cacheWrite: Task<Void, Never>?

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        resolveRoot()
        // A large MediaCull.json must not delay the first frame. The scan may
        // finish before it loads, so apply what it holds to the items after.
        Task { [weak self] in
            let stored = await Task.detached(priority: .utility) { Self.loadAnalysisCache() }.value
            guard let self else { return }
            self.analysisCache.merge(stored) { current, _ in current }
            self.applyCachedAnalysis()
        }
    }

    private func applyCachedAnalysis() {
        for index in items.indices where items[index].analysis == nil {
            let path = items[index].url.standardizedFileURL.path
            let cached = analysisCache[Self.cacheKey(for: items[index])]
                ?? analysisCache.first { $0.key.hasPrefix(path + "|") }?.value
            guard let cached else { continue }
            items[index].analysis = cached
            items[index].aspect = Self.aspect(of: items[index].file, analysis: cached)
        }
    }

    // MARK: Root

    private func resolveRoot() {
        if let data = defaults.data(forKey: Self.rootBookmarkKey) {
            var stale = false
            if let url = try? URL(resolvingBookmarkData: data, options: [.withSecurityScope],
                                  relativeTo: nil, bookmarkDataIsStale: &stale) {
                if url.startAccessingSecurityScopedResource() {
                    rootURL = url
                } else {
                    rootURL = url
                }
                if stale { rememberRoot(url) }
                return
            }
        }
        if let path = defaults.string(forKey: Self.rootPathKey) {
            let url = URL(fileURLWithPath: path, isDirectory: true)
            if FileManager.default.fileExists(atPath: url.path) {
                _ = url.startAccessingSecurityScopedResource()
                rootURL = url
            }
        }
    }

    /// Opens a folder chooser. A chosen folder becomes the whole Library.
    func chooseRoot() {
        let panel = NSOpenPanel()
        panel.title = "Choose a Library Folder"
        panel.prompt = "Use Folder"
        panel.message = "Negs reads this folder and its subfolders. Photographs stay where they are."
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = false
        panel.allowedContentTypes = [.folder]
        guard panel.runModal() == .OK, let url = panel.url else { return }
        setRoot(url)
    }

    func setRoot(_ url: URL) {
        let old = rootURL
        if old?.standardizedFileURL != url.standardizedFileURL {
            old?.stopAccessingSecurityScopedResource()
        }
        _ = url.startAccessingSecurityScopedResource()
        rootURL = url.standardizedFileURL
        if let rootURL { rememberRoot(rootURL) }
        items = []
        folderPaths = []
        selectedURLs = []
        currentURL = nil
        hasScanned = false
        isLoading = true
        clearFilters()
        loadError = nil
        Task { await scan() }
    }

    /// The folder a relative Library path names; nil when the path is not
    /// under the chosen root.
    func folderURL(for path: String?) -> URL? {
        guard let rootURL else { return nil }
        guard let path, !path.isEmpty else { return rootURL }
        let url = rootURL.appendingPathComponent(path, isDirectory: true).standardizedFileURL
        guard url.path == rootURL.standardizedFileURL.path
            || url.path.hasPrefix(rootURL.standardizedFileURL.path + "/") else { return nil }
        return url
    }

    /// The relative path the Library uses for a folder URL under its root.
    func folderPath(for url: URL) -> String? {
        guard let rootURL else { return nil }
        let root = rootURL.standardizedFileURL.path
        let path = url.standardizedFileURL.path
        guard path == root || path.hasPrefix(root + "/") else { return nil }
        let tail = String(path.dropFirst(root.count)).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        return tail
    }

    /// Creates one folder under the current Library folder, rescans, and
    /// returns the relative path the sidebar selects.
    @discardableResult
    func createFolder(named rawName: String, in parent: String?) async throws -> String {
        let name = rawName.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, !name.hasPrefix("."),
              name.rangeOfCharacter(from: CharacterSet(charactersIn: "/:")) == nil else {
            throw LibraryFileError.invalidName
        }
        guard let parentURL = folderURL(for: parent) else { throw LibraryFileError.noRoot }
        let url = parentURL.appendingPathComponent(name, isDirectory: true)
        guard !FileManager.default.fileExists(atPath: url.path) else {
            throw LibraryFileError.alreadyExists(name)
        }
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: false)
        await scan()
        return folderPath(for: url) ?? name
    }

    /// Copies photographs (and their `.negs` sidecars) or whole folders into
    /// the current Library folder. Originals stay where they are.
    func importPhotos(from urls: [URL], into parent: String?) async -> LibraryFileReport {
        guard let destination = folderURL(for: parent), !urls.isEmpty else {
            return LibraryFileReport(failures: [LibraryFileError.noRoot.localizedDescription])
        }
        isImporting = true
        defer { isImporting = false }
        let report = await Task.detached(priority: .userInitiated) {
            LibraryImporter.copyPhotos(urls, to: destination)
        }.value
        if report.imported > 0 { await scan() }
        return report
    }

    /// Used when the editor opens a photograph before a Library folder was
    /// chosen: that photograph's folder becomes the first Library source.
    func adoptRootIfNeeded(from photo: URL) {
        guard rootURL == nil else { return }
        setRoot(photo.deletingLastPathComponent())
    }

    private func rememberRoot(_ url: URL) {
        defaults.set(url.path, forKey: Self.rootPathKey)
        if let data = try? url.bookmarkData(options: [.withSecurityScope],
                                            includingResourceValuesForKeys: nil,
                                            relativeTo: nil) {
            defaults.set(data, forKey: Self.rootBookmarkKey)
        }
    }

    // MARK: Loading

    func scanIfNeeded() async {
        guard rootURL != nil, !hasScanned, !isLoading else { return }
        await scan()
    }

    func scan() async {
        guard let root = rootURL else {
            items = []
            folderPaths = []
            hasScanned = true
            return
        }
        scanGeneration += 1
        let generation = scanGeneration
        isLoading = true
        loadError = nil
        let known = knownPaths(for: root)
        let marks = knownMarks(for: root)
        let store = store
        let analysis = analysisCache
        let result = await Task.detached(priority: .userInitiated) { () -> Result<(assets: [LibraryAsset], folders: [String]), ScanFailure> in
            do {
                let walked = try Self.walk(root)
                var assets: [LibraryAsset] = []
                assets.reserveCapacity(walked.photos.count + known.count)
                var found = Set<String>()
                for file in walked.photos {
                    let path = file.url.standardizedFileURL.path
                    found.insert(path)
                    let summary = Self.readSummary(file.url, store: store)
                    var asset = LibraryAsset(file: file, rating: summary.rating,
                                             flag: LibraryFlag(summary.flag), folder: Self.folder(of: file.url, under: root))
                    asset.analysis = analysis[Self.cacheKey(path: path, file: file)]
                    asset.aspect = Self.aspect(of: file, analysis: asset.analysis)
                    asset.problem = summary.problem
                    assets.append(asset)
                }
                // Previously seen files that are no longer here stay visible,
                // with the mark they had, as Missing.
                for path in known.subtracting(found) {
                    let url = URL(fileURLWithPath: path)
                    let file = PhotoFile(url: url)
                    let mark = marks[path] ?? KnownMark()
                    var asset = LibraryAsset(file: file, rating: mark.rating, flag: mark.flag,
                                             missing: true, folder: Self.folder(of: url, under: root))
                    // The cache key has the last known size and date, so a
                    // missing file asks by prefix rather than today's empty one.
                    asset.analysis = analysis.first { $0.key.hasPrefix(path + "|") }?.value
                    asset.aspect = Self.aspect(of: file, analysis: asset.analysis)
                    assets.append(asset)
                }
                assets.sort { $0.url.path.localizedStandardCompare($1.url.path) == .orderedAscending }
                return .success((assets, walked.folders))
            } catch {
                return .failure(ScanFailure(message: error.localizedDescription))
            }
        }.value
        guard generation == scanGeneration else { return }
        switch result {
        case let .success(result):
            items = result.assets
            folderPaths = result.folders
            hasScanned = true
            saveKnown(result.assets, for: root)
            // A restored file is no longer missing; a changed selection is
            // pruned rather than pointing at an item the grid cannot show.
            selectedURLs.formIntersection(Set(result.assets.map { $0.url }))
            if let currentURL, !result.assets.contains(where: { $0.url == currentURL }) {
                self.currentURL = nil
            }
        case let .failure(failure):
            loadError = failure.message
            hasScanned = true
        }
        isLoading = false
    }

    /// Reads sidecars again after Develop rated or flagged something. Pending
    /// writes are included by `SidecarStore`.
    func reloadMetadata() async {
        guard let store, !items.isEmpty else { return }
        let urls = items.map(\.url)
        let read = await Task.detached(priority: .utility) { () -> [URL: LibrarySummary] in
            var values: [URL: LibrarySummary] = [:]
            for url in urls {
                values[url] = Self.readSummary(url, store: store)
            }
            return values
        }.value
        for index in items.indices where !items[index].missing {
            guard let summary = read[items[index].url] else { continue }
            items[index].rating = summary.rating
            items[index].flag = LibraryFlag(summary.flag)
            items[index].problem = summary.problem
        }
    }

    nonisolated private static func aspect(of file: PhotoFile, analysis: CullAnalysis?) -> CGFloat {
        if let width = analysis?.pixelWidth, let height = analysis?.pixelHeight, width > 0, height > 0 {
            return CGFloat(width) / CGFloat(height)
        }
        return PhotoAspects.header(of: file.url) ?? PhotoAspects.fallback
    }

    nonisolated private static func walk(_ root: URL) throws -> (photos: [PhotoFile], folders: [String]) {
        var photos: [PhotoFile] = []
        // Empty string is the root sentinel; a child may share the root's
        // display name without colliding with it.
        var folders = [""]
        var stack = [root]
        let keys: [URLResourceKey] = [.isDirectoryKey, .isPackageKey, .isSymbolicLinkKey]
        while let directory = stack.popLast() {
            if let listing = try? PhotoFolder.listing(in: directory) {
                photos.append(contentsOf: listing.photos)
            } else if directory == root {
                throw CocoaError(.fileReadNoSuchFile)
            }
            guard let children = try? FileManager.default.contentsOfDirectory(
                at: directory, includingPropertiesForKeys: keys, options: [.skipsHiddenFiles]
            ) else { continue }
            for child in children {
                guard let values = try? child.resourceValues(forKeys: Set(keys)),
                      values.isDirectory == true, values.isPackage != true,
                      values.isSymbolicLink != true, !child.lastPathComponent.hasPrefix(".")
                else { continue }
                folders.append(relativePath(of: child, under: root))
                stack.append(child)
            }
        }
        return (photos, Array(Set(folders)))
    }

    nonisolated private static func folder(of url: URL, under root: URL) -> String {
        relativePath(of: url.deletingLastPathComponent(), under: root)
    }

    /// A folder's own relative path, including its last component. `folder(of:)`
    /// names the folder that contains a file; this names the folder itself.
    nonisolated private static func relativePath(of url: URL, under root: URL) -> String {
        let rootPath = root.standardizedFileURL.path
        let path = url.standardizedFileURL.path
        guard path == rootPath || path.hasPrefix(rootPath + "/") else { return path }
        let tail = String(path.dropFirst(rootPath.count)).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        return tail
    }

    nonisolated private static func readSummary(_ url: URL, store: SidecarStore?) -> LibrarySummary {
        guard let store else { return LibrarySummary() }
        do {
            return try store.read(photo: url)?.summary ?? LibrarySummary()
        } catch let problem as PhotoSidecar.Problem {
            return LibrarySummary(problem: problem.message(for: url))
        } catch {
            return LibrarySummary(problem: error.localizedDescription)
        }
    }

    // MARK: Visible items

    var hasScopedFilters: Bool {
        cameraFilter != nil || unknownCameraFilter || lensFilter != nil || statFilter != nil
            || dateFilter != nil || folderFilter != nil || personFilter != nil || requiresCaptureDate
    }

    /// Filters that narrow which photographs match. Folder choice is a
    /// location, not a narrowing filter, so an empty folder still offers
    /// Import and New Folder.
    var hasNarrowingFilters: Bool {
        hasReviewFilters || !search.isEmpty || filter != .all
            || cameraFilter != nil || lensFilter != nil || statFilter != nil
            || unknownCameraFilter || dateFilter != nil || personFilter != nil
            || requiresCaptureDate
    }

    var hasBrowseFilter: Bool { hasNarrowingFilters || folderFilter != nil }

    /// Face clusters found by Analyze, largest first. Empty until analysis
    /// produces person IDs.
    var people: [LibraryPerson] {
        var counts: [String: Set<URL>] = [:]
        for item in items {
            for face in item.analysis?.faces ?? [] {
                guard let id = face.personID else { continue }
                counts[id, default: []].insert(item.url)
            }
        }
        return counts.map { LibraryPerson(id: $0.key, count: $0.value.count) }
            .sorted { $0.count == $1.count ? $0.id < $1.id : $0.count > $1.count }
    }

    nonisolated static func personLabel(_ id: String) -> String {
        guard id.hasPrefix("person-"), let number = Int(id.dropFirst(7)) else { return id }
        return "Person \(number)"
    }

    func clearScopes() {
        cameraFilter = nil
        unknownCameraFilter = false
        lensFilter = nil
        statFilter = nil
        dateFilter = nil
        folderFilter = nil
        personFilter = nil
        requiresCaptureDate = false
        pruneSelection()
    }

    /// Clear every browse filter, including Statistics scopes. Marks stay.
    func clearFilters() {
        filter = .all
        reviewFilters = []
        search = ""
        statsRange = .all
        clearScopes()
    }

    /// Show one face cluster across the whole tree, replacing other scopes.
    func showPerson(_ id: String) {
        clearFilters()
        personFilter = id
        pruneSelection()
    }

    /// Statistics is a whole-library view. Reset every grid filter and range
    /// before showing it, so no row can describe a narrower set than the grid
    /// it opens.
    func beginStatistics() {
        clearFilters()
    }

    /// Apply a Statistics row's scope to the grid. Scopes not named by the row
    /// are cleared, and the row's date filter is the only date filter used.
    func applyStatsSelection(_ selection: LibraryStatsSelection,
                             dateFilter: LibraryStatsDateFilter?)
    {
        cameraFilter = nil
        unknownCameraFilter = false
        lensFilter = nil
        statFilter = nil
        folderFilter = nil
        personFilter = nil
        requiresCaptureDate = false
        self.dateFilter = dateFilter
        switch selection {
        case let .filter(filter):
            self.filter = filter
            reviewFilters = []
            search = ""
        case let .camera(camera):
            filter = .all
            reviewFilters = []
            search = ""
            cameraFilter = camera
        case .unknownCamera:
            filter = .all
            reviewFilters = []
            search = ""
            unknownCameraFilter = true
        case let .lens(lens):
            filter = .all
            reviewFilters = []
            search = ""
            lensFilter = lens
        case let .histogram(filter):
            self.filter = .all
            reviewFilters = []
            search = ""
            statFilter = filter
        case let .cull(filter):
            self.filter = .all
            search = ""
            reviewFilters = [filter]
        case let .folder(folder):
            filter = .all
            reviewFilters = []
            search = ""
            folderFilter = folder
        case .dated:
            filter = .all
            reviewFilters = []
            search = ""
            requiresCaptureDate = true
        }
        pruneSelection()
    }

    var visibleItems: [LibraryAsset] {
        let tokens = search.lowercased().split(whereSeparator: \.isWhitespace).map(String.init)
        var list = items.filter { item in
            let captureDate = dateFilter != nil || requiresCaptureDate
                ? LibraryStats.date(of: item, calendar: .current) : nil
            guard item.matches(filter) else { return false }
            if let cameraFilter, item.analysis?.cameraName != cameraFilter { return false }
            if unknownCameraFilter {
                guard let analysis = item.analysis, analysis.cameraName == nil else { return false }
            }
            if let lensFilter, item.analysis?.lensName != lensFilter { return false }
            if let statFilter, !statFilter.matches(item.analysis) { return false }
            if let dateFilter, !dateFilter.contains(captureDate) { return false }
            if let folderFilter, item.folder != folderFilter { return false }
            if let personFilter,
               item.analysis?.faces?.contains(where: { $0.personID == personFilter }) != true { return false }
            if requiresCaptureDate, captureDate == nil { return false }
            guard !tokens.isEmpty || !reviewFilters.isEmpty else { return true }
            if !tokens.isEmpty {
                let haystack = "\(item.file.name) \(item.folder)".lowercased()
                guard tokens.allSatisfy({ haystack.contains($0) }) else { return false }
            }
            return reviewFilters.allSatisfy { matches($0, item) }
        }
        list.sort(by: order)
        return groupDuplicates(list)
    }

    private func matches(_ filter: CullFilter, _ item: LibraryAsset) -> Bool {
        switch filter {
        case .blurry:
            return cullIsBlurry(item.analysis?.blur, item.analysis?.subjectFocus, cullSettings)
        case .exposure:
            return cullHasExposureIssue(item.analysis?.exposure, cullSettings)
        case .closedEyes:
            return item.analysis?.closedEyes?.hasClosedEyes == true
        case .backFocus:
            return item.analysis?.subjectFocus?.verdict == "BackFocus"
        case .duplicates:
            return item.analysis?.duplicateGroupID != nil
        }
    }

    private func order(_ a: LibraryAsset, _ b: LibraryAsset) -> Bool {
        switch sort {
        case .newest:
            let av = a.file.modified ?? .distantPast, bv = b.file.modified ?? .distantPast
            if av != bv { return av > bv }
        case .oldest:
            let av = a.file.modified ?? .distantPast, bv = b.file.modified ?? .distantPast
            if av != bv { return av < bv }
        case .name:
            let result = a.file.name.localizedStandardCompare(b.file.name)
            if result != .orderedSame { return result == .orderedAscending }
        case .rating:
            if a.rating != b.rating { return a.rating > b.rating }
        }
        return a.url.path.localizedStandardCompare(b.url.path) == .orderedAscending
    }

    /// Duplicate members sit where their group's first sorted member is, as
    /// OpenPhotoCull's `filteredImages` re-anchors them.
    private func groupDuplicates(_ list: [LibraryAsset]) -> [LibraryAsset] {
        var first: [String: Int] = [:]
        for (index, item) in list.enumerated() where first[item.analysis?.duplicateGroupID ?? ""] == nil {
            if let group = item.analysis?.duplicateGroupID { first[group] = index }
        }
        guard !first.isEmpty else { return list }
        let indexed = list.enumerated().map { (asset: $0.element, index: $0.offset) }
        return indexed.sorted { a, b in
            let ga = a.asset.analysis?.duplicateGroupID, gb = b.asset.analysis?.duplicateGroupID
            let anchorA = ga.flatMap { first[$0] } ?? a.index
            let anchorB = gb.flatMap { first[$0] } ?? b.index
            if anchorA != anchorB { return anchorA < anchorB }
            if ga != nil, gb == nil { return true }
            if ga == nil, gb != nil { return false }
            return a.index < b.index
        }.map(\.asset)
    }

    func count(_ filter: LibraryFilter) -> Int {
        items.reduce(0) { $0 + ($1.matches(filter) ? 1 : 0) }
    }

    func count(_ filter: CullFilter) -> Int {
        items.reduce(0) { $0 + (matches(filter, $1) ? 1 : 0) }
    }

    var analyzedCount: Int { items.reduce(0) { $0 + ($1.isAnalyzed ? 1 : 0) } }

    var rejectedItems: [LibraryAsset] { visibleItems.filter { $0.flag == .rejected } }

    var hasReviewFilters: Bool { !reviewFilters.isEmpty }

    // MARK: Selection and marks

    var currentItem: LibraryAsset? {
        guard let currentURL else { return nil }
        return items.first { $0.url == currentURL }
    }

    var selectedItems: [LibraryAsset] {
        let set = selectedURLs
        return visibleItems.filter { set.contains($0.url) }
    }

    /// What a keyboard mark acts on: the whole selection, or the current
    /// photograph when nothing is selected.
    var targetItems: [LibraryAsset] {
        let selected = selectedItems.filter { !$0.missing }
        if !selected.isEmpty { return selected }
        guard let currentURL, let current = visibleItems.first(where: { $0.url == currentURL && !$0.missing }) else {
            return []
        }
        return [current]
    }

    var selectionCount: Int { selectedItems.count }

    func click(_ url: URL, command: Bool = false, shift: Bool = false) {
        let order = visibleItems.map(\.url)
        if command {
            if selectedURLs.contains(url) {
                selectedURLs.remove(url)
                if currentURL == url { currentURL = selectedURLs.first }
            } else {
                selectedURLs.insert(url)
                currentURL = url
            }
        } else if shift, let currentURL, let from = order.firstIndex(of: currentURL),
                  let to = order.firstIndex(of: url) {
            let range = from <= to ? from ... to : to ... from
            selectedURLs.formUnion(order[range])
        } else {
            selectedURLs = [url]
            currentURL = url
        }
    }

    func selectAll() {
        let visible = visibleItems.map(\.url)
        selectedURLs = Set(visible)
        if currentURL == nil { currentURL = visible.first }
    }

    func deselectAll() {
        selectedURLs.removeAll()
    }

    func open(_ url: URL) {
        selectedURLs = [url]
        currentURL = url
    }

    func setFlag(_ flag: LibraryFlag, for urls: Set<URL>? = nil) {
        let targets = urls ?? Set(targetItems.map(\.url))
        mutate(targets) { $0.flag = flag }
    }

    func setRating(_ rating: Int, for urls: Set<URL>? = nil) {
        let targets = urls ?? Set(targetItems.map(\.url))
        mutate(targets) { $0.rating = max(0, min(5, rating)) }
    }

    func changeRating(by offset: Int, for urls: Set<URL>? = nil) {
        let targets = urls ?? Set(targetItems.map(\.url))
        mutate(targets) { $0.rating = max(0, min(5, $0.rating + offset)) }
    }

    /// Develop changed a photograph's sidecar. Mirror the values without
    /// writing them back.
    func mirror(_ summary: LibrarySummary, for url: URL) {
        guard let index = items.firstIndex(where: { $0.url == url }) else { return }
        items[index].rating = summary.rating
        items[index].flag = LibraryFlag(summary.flag)
        items[index].problem = summary.problem
    }

    private func mutate(_ urls: Set<URL>, _ change: (inout LibraryAsset) -> Void) {
        guard !urls.isEmpty else { return }
        var changed = Set<URL>()
        var before: [URL: KnownMark] = [:]
        for index in items.indices where urls.contains(items[index].url) && !items[index].missing {
            let previous = KnownMark(rating: items[index].rating, flag: items[index].flag)
            change(&items[index])
            guard items[index].rating != previous.rating || items[index].flag != previous.flag else { continue }
            changed.insert(items[index].url)
            before[items[index].url] = previous
        }
        guard !changed.isEmpty else { return }
        writeMetadata(changed, revertingTo: before)
        // A mark that the current filter hides must not stay selected: Delete
        // would then act on a photograph the grid no longer shows.
        pruneSelection()
        metadataChanged?(changed)
    }

    private func writeMetadata(_ urls: Set<URL>, revertingTo before: [URL: KnownMark]) {
        guard let store, store.writes else { return }
        var queued: [URL: KnownMark] = [:]
        var refused: [URL: String] = [:]
        for url in urls {
            guard let item = items.first(where: { $0.url == url }), !item.missing,
                  FolderPhotoLibrary.canWrite(beside: url) else {
                refused[url] = "its folder is read-only"
                continue
            }
            let mark = KnownMark(rating: item.rating, flag: item.flag)
            store.enqueue(
                SidecarPatch(variant: SidecarRestore.newVariantID(), primary: true,
                             rating: item.rating, flag: .some(item.flag.sidecar),
                             defaultsVersion: SidecarDefaults.latest, app: EditorModel.appVersion),
                for: url
            )
            queued[url] = mark
        }
        if !refused.isEmpty {
            for url in refused.keys {
                revert(url, from: nil, to: before[url])
            }
            reportUnsaved(refused.count, reason: "its folder is read-only")
            metadataChanged?(Set(refused.keys))
        }
        guard !queued.isEmpty else { return }
        Task { [weak self, store] in
            let failures = await store.flush()
            guard let self else { return }
            let failed = queued.keys.filter { failures[$0] != nil }
            for url in failed {
                revert(url, from: queued[url], to: before[url])
            }
            if !failed.isEmpty {
                metadataChanged?(Set(failed))
                let reason = failed.first.flatMap { failures[$0] } ?? "the sidecar could not be written"
                reportUnsaved(failed.count, reason: reason)
            }
        }
    }

    /// A failed write leaves the mark as it was, not as the grid optimistically
    /// showed it, unless the user has changed it again since.
    private func revert(_ url: URL, from attempted: KnownMark?, to previous: KnownMark?) {
        guard let index = items.firstIndex(where: { $0.url == url }) else { return }
        if let attempted, items[index].rating != attempted.rating || items[index].flag != attempted.flag {
            return
        }
        items[index].rating = previous?.rating ?? 0
        items[index].flag = previous?.flag ?? .none
    }

    private func reportUnsaved(_ count: Int, reason: String) {
        let what = count == 1 ? "1 mark was not saved" : "\(count) marks were not saved"
        cullFailure = "\(what): \(reason)"
    }

    func remove(_ urls: Set<URL>) {
        guard !urls.isEmpty else { return }
        items.removeAll { urls.contains($0.url) }
        selectedURLs.subtract(urls)
        if let currentURL, urls.contains(currentURL) { self.currentURL = nil }
        if let root = rootURL {
            let removed = Set(urls.map(\.standardizedFileURL.path))
            let known = knownPaths(for: root).subtracting(removed)
            saveKnownPaths(known, for: root)
            var marks = knownMarks(for: root)
            for path in removed { marks.removeValue(forKey: path) }
            saveKnownMarks(marks, for: root)
        }
        saveAnalysisCache()
    }

    func pruneSelection() {
        let visible = Set(visibleItems.map(\.url))
        selectedURLs.formIntersection(visible)
        if let currentURL, !visible.contains(currentURL) {
            self.currentURL = nil
        }
    }

    // MARK: Known paths

    private func knownPaths(for root: URL) -> Set<String> {
        let tables = defaults.dictionary(forKey: Self.knownPathsKey) as? [String: [String]] ?? [:]
        return Set(tables[root.standardizedFileURL.path] ?? [])
    }

    private func saveKnownPaths(_ paths: Set<String>, for root: URL) {
        var tables = defaults.dictionary(forKey: Self.knownPathsKey) as? [String: [String]] ?? [:]
        tables[root.standardizedFileURL.path] = paths.sorted()
        defaults.set(tables, forKey: Self.knownPathsKey)
    }

    /// Keep every path seen so far, and update the marks of the files that are
    /// here. Missing entries keep the values they had when they went offline.
    private func saveKnown(_ assets: [LibraryAsset], for root: URL) {
        var paths = knownPaths(for: root)
        var marks = knownMarks(for: root)
        for asset in assets where !asset.missing {
            let path = asset.url.standardizedFileURL.path
            paths.insert(path)
            marks[path] = KnownMark(rating: asset.rating, flag: asset.flag)
        }
        saveKnownPaths(paths, for: root)
        saveKnownMarks(marks, for: root)
    }

    private func knownMarks(for root: URL) -> [String: KnownMark] {
        guard let data = defaults.data(forKey: Self.knownMarksKey),
              let tables = try? JSONDecoder().decode([String: [String: KnownMark]].self, from: data)
        else { return [:] }
        return tables[root.standardizedFileURL.path] ?? [:]
    }

    private func saveKnownMarks(_ marks: [String: KnownMark], for root: URL) {
        var tables: [String: [String: KnownMark]] = [:]
        if let data = defaults.data(forKey: Self.knownMarksKey),
           let saved = try? JSONDecoder().decode([String: [String: KnownMark]].self, from: data) {
            tables = saved
        }
        tables[root.standardizedFileURL.path] = marks
        if let data = try? JSONEncoder().encode(tables) {
            defaults.set(data, forKey: Self.knownMarksKey)
        }
    }

    // MARK: Cull state

    var cullFailureMessage: String? { cullFailure }

    func clearCullFailure() { cullFailure = nil }

    func beginCull(total: Int) {
        isAnalyzing = true
        cullProgress = 0
        cullTotal = total
        cullFailure = nil
    }

    func noteCullProgress() {
        cullProgress = min(cullProgress + 1, cullTotal)
    }

    func endCull(total: Int) {
        isAnalyzing = false
        cullProgress = total
    }

    func cullFail(_ message: String) {
        isAnalyzing = false
        cullFailure = message
    }

    func applyAnalysis(_ analysis: CullAnalysis, to url: URL) {
        guard let index = items.firstIndex(where: { $0.url == url }) else { return }
        items[index].analysis = analysis
        analysisCache[Self.cacheKey(for: items[index])] = analysis
    }

    func clearAnalysis(for url: URL) {
        guard let index = items.firstIndex(where: { $0.url == url }) else { return }
        items[index].analysis = nil
        analysisCache.removeValue(forKey: Self.cacheKey(for: items[index]))
    }

    func applyGrouping(duplicates: [URL: String?], scenes: [URL: String?]) {
        for index in items.indices {
            if let duplicate = duplicates[items[index].url] {
                items[index].analysis?.duplicateGroupID = duplicate
            }
            if let scene = scenes[items[index].url] {
                items[index].analysis?.sceneGroupID = scene
            }
            if let analysis = items[index].analysis {
                analysisCache[Self.cacheKey(for: items[index])] = analysis
            }
        }
    }

    func applyPeople(_ people: [URL: [Int: String]]) {
        for index in items.indices {
            guard var analysis = items[index].analysis,
                  let faces = people[items[index].url], var detected = analysis.faces else { continue }
            for faceIndex in detected.indices {
                detected[faceIndex].personID = faces[faceIndex]
            }
            analysis.faces = detected
            items[index].analysis = analysis
            analysisCache[Self.cacheKey(for: items[index])] = analysis
        }
    }

    func duplicateMembers(of item: LibraryAsset) -> [LibraryAsset] {
        guard let group = item.analysis?.duplicateGroupID else { return [item] }
        return items.filter { $0.analysis?.duplicateGroupID == group }
    }

    /// Marks every blurry frame rejected, as the port's Auto-Suggest does.
    func autoSuggestRejects() {
        let blurry = Set(items.filter {
            !$0.missing && cullIsBlurry($0.analysis?.blur, $0.analysis?.subjectFocus, cullSettings)
        }.map(\.url))
        setFlag(.rejected, for: blurry)
    }

    func saveAnalysisCache() {
        let entries = analysisCache
        let previous = cacheWrite
        // Writes are chained so an older, smaller cache can never finish
        // after a newer one and win.
        cacheWrite = Task {
            await previous?.value
            await Self.writeAnalysisCache(entries)
        }
    }

    /// Waits for the cache write, for quit. The app must not lose the results
    /// of a cull because the last write was still in a detached task.
    func flushAnalysisCache() async {
        await cacheWrite?.value
        await Self.writeAnalysisCache(analysisCache)
    }

    private nonisolated static func writeAnalysisCache(_ entries: [String: CullAnalysis]) async {
        let file = analysisCacheURL
        await Task.detached(priority: .utility) {
            guard let data = try? JSONEncoder().encode(CullCache(entries: entries)) else { return }
            try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(),
                                                     withIntermediateDirectories: true)
            try? data.write(to: file, options: .atomic)
        }.value
    }

    nonisolated private static var analysisCacheURL: URL {
        AppDataLocations.supportDirectory.appendingPathComponent(analysisCacheFile)
    }

    nonisolated private static func loadAnalysisCache() -> [String: CullAnalysis] {
        guard let data = try? Data(contentsOf: analysisCacheURL),
              let cache = try? JSONDecoder().decode(CullCache.self, from: data) else { return [:] }
        return cache.entries
    }

    nonisolated private static func cacheKey(for item: LibraryAsset) -> String {
        cacheKey(path: item.url.standardizedFileURL.path, file: item.file)
    }

    nonisolated private static func cacheKey(path: String, file: PhotoFile) -> String {
        "\(path)|\(file.size ?? 0)|\(file.modified?.timeIntervalSince1970 ?? 0)"
    }

    // MARK: Export

    var exportTargets: [URL] {
        let selected = selectedURLs
        let order = visibleItems
        let picked = order.filter { selected.contains($0.url) && !$0.missing }.map(\.url)
        if !picked.isEmpty { return picked }
        guard let currentItem, !currentItem.missing else { return [] }
        return [currentItem.url]
    }
}

import Foundation
import Testing
@testable import NegsApp

/// Folder creation and import are file operations, not view state. This
/// suite uses real temporary folders so the copy and collision rules are
/// exercised where they run.
@MainActor
struct LibraryFileOperationsTests {
    private func makeLibrary() -> (library: MediaLibrary, root: URL, defaults: UserDefaults, suite: String) {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-library-files-\(UUID().uuidString)", isDirectory: true)
        try? FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let suite = "negs.libraryFileOperations.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.set(root.path, forKey: MediaLibrary.rootPathKey)
        let library = MediaLibrary(defaults: defaults)
        library.store = SidecarStore(writes: true)
        library.metadataChanged = { _ in }
        return (library, root, defaults, suite)
    }

    private func clean(_ root: URL, _ defaults: UserDefaults, _ suite: String) {
        defaults.removePersistentDomain(forName: suite)
        try? FileManager.default.removeItem(at: root)
    }

    @Test func createFolderMakesNestedFoldersAndRescans() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()

        let year = try await library.createFolder(named: "2024", in: nil)
        let trip = try await library.createFolder(named: "Japan", in: "2024")
        #expect(year == "2024")
        #expect(trip == "2024/Japan")
        #expect(FileManager.default.fileExists(atPath: root.appendingPathComponent("2024/Japan").path))
        #expect(library.folderPaths.contains("2024"))
        #expect(library.folderPaths.contains("2024/Japan"))

        do {
            _ = try await library.createFolder(named: "Bad/Name", in: nil)
            Issue.record("A slash cannot make a nested path")
        } catch let error as LibraryFileError {
            guard case .invalidName = error else {
                Issue.record("Unexpected error: \(error)")
                return
            }
        }

        do {
            _ = try await library.createFolder(named: "2024", in: nil)
            Issue.record("An existing folder is not replaced")
        } catch let error as LibraryFileError {
            guard case .alreadyExists = error else {
                Issue.record("Unexpected error: \(error)")
                return
            }
        }
    }

    @Test func importCopiesPhotoAndSidecarThenNumbersACollision() async throws {
        let sourceFolder = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-import-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: sourceFolder) }
        try FileManager.default.createDirectory(at: sourceFolder, withIntermediateDirectories: true)
        let source = sourceFolder.appendingPathComponent("IMG_9001.jpg")
        try Data("original".utf8).write(to: source)
        try Data("{\"negs\":1}".utf8).write(to: PhotoSidecar.url(for: source))

        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        let first = await library.importPhotos(from: [source], into: nil)
        #expect(first.imported == 1)
        let copied = root.appendingPathComponent("IMG_9001.jpg")
        #expect(FileManager.default.fileExists(atPath: copied.path))
        #expect(FileManager.default.fileExists(atPath: PhotoSidecar.url(for: copied).path))

        let second = await library.importPhotos(from: [source], into: nil)
        #expect(second.imported == 1)
        let numbered = root.appendingPathComponent("IMG_9001 (2).jpg")
        #expect(FileManager.default.fileExists(atPath: numbered.path))
        #expect(FileManager.default.fileExists(atPath: PhotoSidecar.url(for: numbered).path))
        let original = try Data(contentsOf: source)
        let imported = try Data(contentsOf: copied)
        #expect(original == imported, "The original is copied, not moved or rewritten")
        let hasNumbered = library.items.contains { $0.file.name == "IMG_9001 (2).jpg" }
        #expect(hasNumbered)
    }

    private func analysis(person: String) throws -> CullAnalysis {
        let json = """
        {"faces":[{"faceIndex":0,"boundingBox":[0,0,0,0],"personID":"\(person)"}]}
        """
        return try JSONDecoder().decode(CullAnalysis.self, from: Data(json.utf8))
    }

    @Test func peopleShowOneFaceClusterAcrossTheTree() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        let first = root.appendingPathComponent("A.jpg")
        let second = root.appendingPathComponent("B.jpg")
        try Data("a".utf8).write(to: first)
        try Data("b".utf8).write(to: second)
        await library.scanIfNeeded()
        library.applyAnalysis(try analysis(person: "person-2"), to: first)
        library.applyAnalysis(try analysis(person: "person-1"), to: second)

        #expect(library.people.count == 2)
        #expect(library.people.first?.id == "person-1")
        #expect(MediaLibrary.personLabel("person-1") == "Person 1")

        library.showPerson("person-1")
        #expect(library.personFilter == "person-1")
        #expect(library.visibleItems.map(\.url) == [second])
    }

    @Test func folderSelectionIsNotANarrowingFilter() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()

        library.folderFilter = ""
        #expect(library.hasBrowseFilter)
        #expect(!library.hasNarrowingFilters, "an empty selected folder still offers add actions")

        library.search = "IMG"
        #expect(library.hasNarrowingFilters)
        library.clearFilters()
        #expect(!library.hasBrowseFilter)
    }

    @Test func rootSentinelDoesNotCollideWithAChildNamedLikeTheRoot() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        let childName = root.lastPathComponent
        _ = try await library.createFolder(named: childName, in: nil)

        #expect(library.folderPaths.contains(""), "root uses the empty sentinel")
        #expect(library.folderPaths.contains(childName), "child keeps its own path")
        #expect(library.folderURL(for: "")?.standardizedFileURL.path == root.standardizedFileURL.path)
        #expect(library.folderURL(for: childName)?.standardizedFileURL.path
            == root.appendingPathComponent(childName).standardizedFileURL.path)
        #expect(library.folderPath(for: root) == "")
        #expect(library.folderPath(for: root.appendingPathComponent(childName)) == childName)
    }

    @Test func importingAFolderIntoItselfIsRejected() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        _ = try await library.createFolder(named: "Inside", in: nil)
        try Data("photo".utf8).write(to: root.appendingPathComponent("Inside/IMG_1.jpg"))

        let rootIntoRoot = await library.importPhotos(from: [root], into: nil)
        #expect(rootIntoRoot.imported == 0)
        #expect(rootIntoRoot.failures.count == 1)
        #expect(!FileManager.default.fileExists(
            atPath: root.appendingPathComponent(root.lastPathComponent).path),
            "root copy must not nest inside itself")

        let folderIntoItself = await library.importPhotos(
            from: [root.appendingPathComponent("Inside")], into: "Inside")
        #expect(folderIntoItself.imported == 0)
        #expect(folderIntoItself.failures.count == 1)
        #expect(!FileManager.default.fileExists(
            atPath: root.appendingPathComponent("Inside/Inside").path))
    }

    @Test func importingThroughASymlinkIntoItsTargetIsRejected() async throws {
        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        let real = root.appendingPathComponent("Real", isDirectory: true)
        try FileManager.default.createDirectory(at: real, withIntermediateDirectories: false)
        try Data("photo".utf8).write(to: real.appendingPathComponent("IMG_2.jpg"))
        try FileManager.default.createSymbolicLink(
            at: root.appendingPathComponent("Alias", isDirectory: true),
            withDestinationURL: real)

        let report = await library.importPhotos(from: [real], into: "Alias")
        #expect(report.imported == 0)
        #expect(report.failures.count == 1)
        #expect(!FileManager.default.fileExists(atPath: real.appendingPathComponent("Real").path))
    }

    @Test func importingAPhotoWithAnOrphanedSidecarStillCopiesBoth() async throws {
        let sourceFolder = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-import-sidecar-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: sourceFolder) }
        try FileManager.default.createDirectory(at: sourceFolder, withIntermediateDirectories: true)
        let source = sourceFolder.appendingPathComponent("IMG_9010.jpg")
        try Data("photo".utf8).write(to: source)
        try Data("{\"negs\":1}".utf8).write(to: PhotoSidecar.url(for: source))

        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        let orphan = PhotoSidecar.url(for: root.appendingPathComponent("IMG_9010.jpg"))
        try Data("orphan".utf8).write(to: orphan)

        let report = await library.importPhotos(from: [source], into: nil)
        #expect(report.imported == 1, "failures=\(report.failures)")
        let numbered = root.appendingPathComponent("IMG_9010 (2).jpg")
        #expect(FileManager.default.fileExists(atPath: numbered.path))
        #expect(FileManager.default.fileExists(atPath: PhotoSidecar.url(for: numbered).path))
        #expect(try Data(contentsOf: orphan) == Data("orphan".utf8), "orphan sidecar is untouched")
    }

    @Test func importFolderKeepsPhotosAndSidecarsButNotOtherFiles() async throws {
        let sourceFolder = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-import-folder-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: sourceFolder) }
        let trip = sourceFolder.appendingPathComponent("Trip", isDirectory: true)
        try FileManager.default.createDirectory(at: trip.appendingPathComponent("Day 1"), withIntermediateDirectories: true)
        let photo = trip.appendingPathComponent("Day 1/IMG_9002.jpg")
        try Data("photo".utf8).write(to: photo)
        try Data("{\"negs\":1}".utf8).write(to: PhotoSidecar.url(for: photo))
        try Data("notes".utf8).write(to: trip.appendingPathComponent("notes.txt"))

        let (library, root, defaults, suite) = makeLibrary()
        defer { clean(root, defaults, suite) }
        await library.scanIfNeeded()
        _ = try await library.createFolder(named: "Imported", in: nil)
        let report = await library.importPhotos(from: [trip], into: "Imported")
        #expect(report.imported == 1, "failures=\(report.failures) skipped=\(report.skipped)")
        let copied = root.appendingPathComponent("Imported/Trip/Day 1/IMG_9002.jpg")
        #expect(FileManager.default.fileExists(atPath: copied.path),
                "tree=\(FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)?.allObjects ?? [])")
        #expect(FileManager.default.fileExists(atPath: PhotoSidecar.url(for: copied).path))
        #expect(!FileManager.default.fileExists(atPath: root.appendingPathComponent("Imported/Trip/notes.txt").path))
        let hasImportedFolder = library.items.contains { $0.folder == "Imported/Trip/Day 1" }
        #expect(hasImportedFolder, "items=\(library.items.map(\.url.path))")
    }
}

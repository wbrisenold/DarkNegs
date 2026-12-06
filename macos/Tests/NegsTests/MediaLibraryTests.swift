import Foundation
@testable import NegsApp
import XCTest

/// The new single-root Library: scan marks, missing-file memory, selection
/// pruning after a mark, and a sidecar failure that must not look saved.
@MainActor final class MediaLibraryTests: XCTestCase {
    private var root: URL!
    private var defaults: UserDefaults!
    private var suite: String!

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("negs-media-library-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        suite = "negs.mediaLibraryTests.\(UUID().uuidString)"
        defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defaults.set(root.path, forKey: MediaLibrary.rootPathKey)
    }

    override func tearDown() async throws {
        if let defaults, let suite { defaults.removePersistentDomain(forName: suite) }
        if let root { try? FileManager.default.removeItem(at: root) }
    }

    private func addPhoto(_ name: String, sidecar: String? = nil) throws -> URL {
        let url = root.appendingPathComponent(name)
        try Data("not really a photograph".utf8).write(to: url)
        if let sidecar {
            try Data(sidecar.utf8).write(to: PhotoSidecar.url(for: url))
        }
        return url
    }

    private func library() -> MediaLibrary {
        let library = MediaLibrary(defaults: defaults)
        library.store = SidecarStore(writes: true)
        library.metadataChanged = { _ in }
        return library
    }

    func testScanReadsSidecarAndKeepsAButMissAPhotographsMark() async throws {
        let photo = try addPhoto("IMG_0001.jpg", sidecar:
            #"{"negs": 1, "defaultsVersion": 1, "variants": [{"id": "v1", "rating": 4, "flag": "pick"}]}"#)
        let library = library()
        await library.scanIfNeeded()
        let item = try XCTUnwrap(library.items.first)
        XCTAssertEqual(item.rating, 4)
        XCTAssertEqual(item.flag, .picked)
        XCTAssertFalse(item.missing)

        try FileManager.default.removeItem(at: photo)
        try? FileManager.default.removeItem(at: PhotoSidecar.url(for: photo))
        await library.scan()
        let missing = try XCTUnwrap(library.items.first)
        XCTAssertTrue(missing.missing)
        XCTAssertEqual(missing.rating, 4, "a missing photograph keeps the mark last saved")
        XCTAssertEqual(missing.flag, .picked)
    }

    func testARatingThatHidesTheCurrentPhotographTakesTheSelectionWithIt() async throws {
        _ = try addPhoto("IMG_0002.jpg")
        let library = library()
        await library.scanIfNeeded()
        let photo = try XCTUnwrap(library.items.first)
        library.open(photo.url)
        library.setFlag(.picked)
        library.filter = .picked
        library.selectAll()
        XCTAssertEqual(library.targetItems.count, 1)
        library.setFlag(.rejected)
        XCTAssertTrue(library.selectedURLs.isEmpty)
        XCTAssertNil(library.currentURL)
        XCTAssertTrue(library.targetItems.isEmpty, "Delete cannot act on the hidden photograph")
    }

    func testAFailedSidecarWriteTakesBackTheOptimisticMark() async throws {
        _ = try addPhoto("IMG_0003.jpg", sidecar: "not json")
        let library = library()
        await library.scanIfNeeded()
        let item = try XCTUnwrap(library.items.first)
        XCTAssertNotNil(item.problem, "an unreadable sidecar is reported, not silently unmarked")
        library.setRating(5)
        for _ in 0 ..< 100 where library.cullFailure == nil {
            try await Task.sleep(nanoseconds: 20_000_000)
        }
        XCTAssertEqual(library.items.first?.rating, 0, "the failed mark is not left looking saved")
        XCTAssertNotNil(library.cullFailure)
    }
}

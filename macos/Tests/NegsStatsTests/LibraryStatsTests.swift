import AppKit
import Testing
@testable import NegsApp

private let utc: Calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(secondsFromGMT: 0)!
    return calendar
}()

private func utcDate(_ year: Int, _ month: Int, _ day: Int, _ hour: Int = 0, _ minute: Int = 0) -> Date {
    utc.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: minute))!
}

private let statsNow = utcDate(2026, 12, 7, 15, 30)

private func statsAnalysis(
    day: String?,
    camera: String? = nil,
    lens: String? = nil,
    focal: Double? = nil,
    aperture: Double? = nil,
    shutter: String? = nil,
    iso: Int? = nil,
    blur: CullBlur? = nil,
    exposure: CullExposure? = nil,
    duplicate: String? = nil,
    closedEyes: Bool = false,
    subjectFocus: CullSubjectFocus? = nil
) -> CullAnalysis {
    var analysis = CullAnalysis()
    analysis.captureDay = day
    analysis.camera = camera
    analysis.lens = lens
    analysis.focalLengthMM = focal
    analysis.aperture = aperture
    analysis.shutterSpeed = shutter
    analysis.iso = iso
    analysis.blur = blur
    analysis.exposure = exposure
    analysis.duplicateGroupID = duplicate
    if closedEyes {
        var eyes = CullClosedEyes()
        eyes.hasClosedEyes = true
        analysis.closedEyes = eyes
    }
    analysis.subjectFocus = subjectFocus
    return analysis
}

private func sharpBlur() -> CullBlur {
    var blur = CullBlur()
    blur.meanTileVariance = 200
    return blur
}

private func backFocus() -> CullSubjectFocus {
    var focus = CullSubjectFocus()
    focus.verdict = "BackFocus"
    return focus
}

private func underexposed() -> CullExposure {
    var exposure = CullExposure()
    exposure.pctUnderexposed = 0.5
    return exposure
}

private func asset(
    _ name: String,
    rating: Int = 0,
    flag: LibraryFlag = .none,
    missing: Bool = false,
    folder: String = "",
    analysis: CullAnalysis? = nil
) -> LibraryAsset {
    LibraryAsset(
        file: PhotoFile(url: URL(fileURLWithPath: "/stats-fixture/\(name).jpg")),
        rating: rating,
        flag: flag,
        missing: missing,
        folder: folder,
        analysis: analysis
    )
}

/// A fixed set whose dates sit on both sides of every boundary the page uses.
/// The pixels are irrelevant: the model reads only capture dates and metadata.
private let statsFixture: [LibraryAsset] = [
    asset("A", flag: .picked, analysis: statsAnalysis(
        day: "2025-12-07", camera: "Sony A7", lens: "FE 24mm", focal: 20,
        aperture: 1.8, shutter: "1/1000", iso: 100, blur: sharpBlur()
    )),
    asset("B", flag: .rejected, analysis: statsAnalysis(
        day: "2025-12-06", camera: "Sony A7", lens: "FE 50mm", focal: 50,
        aperture: 2.8, shutter: "1/125", iso: 800, blur: CullBlur()
    )),
    asset("C", rating: 5, flag: .picked, analysis: statsAnalysis(
        day: "2026-01-01", camera: "Fujifilm X-T5", lens: "XF 56mm", focal: 85,
        aperture: 4, shutter: "1/60", iso: 1600, subjectFocus: backFocus()
    )),
    asset("D", analysis: statsAnalysis(
        day: "2025-12-31", camera: "Sony A7", exposure: underexposed()
    )),
    asset("E", flag: .rejected, analysis: statsAnalysis(
        day: "2026-12-07", camera: "Fujifilm X-T5", lens: "XF 56mm",
        duplicate: "group-1"
    )),
    asset("F", flag: .picked, analysis: statsAnalysis(
        day: "2027-01-01", focal: 100, aperture: 8, shutter: "1/30", iso: 3200,
        closedEyes: true
    )),
    asset("H", missing: true),
]

@Suite("Library Statistics")
struct LibraryStatsTests {
    @Test("Last 12 Months is whole days and includes its first day at any hour")
    func rollingWindowFirstDayBoundary() {
        let filter = LibraryStatsRange.last12.dateFilter(now: statsNow, calendar: utc)
        #expect(filter?.start == utcDate(2025, 12, 7))
        #expect(filter?.end == utcDate(2026, 12, 8))
        #expect(filter?.contains(utcDate(2025, 12, 6, 23, 59)) == false)
        #expect(filter?.contains(utcDate(2025, 12, 7, 0, 0)) == true)
        #expect(filter?.contains(utcDate(2025, 12, 7, 23, 59)) == true)
        #expect(filter?.contains(utcDate(2026, 12, 7, 0, 1)) == true)
        #expect(filter?.contains(utcDate(2026, 12, 8)) == false)
    }

    @Test("A late capture on the rolling window's first day is counted")
    func rollingWindowFirstDayLateCapture() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-stats-late-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }

        let url = directory.appendingPathComponent("late.jpg")
        try Data().write(to: url)
        let late = utcDate(2025, 12, 7, 23, 45)
        try FileManager.default.setAttributes([.modificationDate: late], ofItemAtPath: url.path)

        let lateAsset = LibraryAsset(file: PhotoFile(url: url))
        let stats = LibraryStats(assets: [lateAsset], range: .last12,
                                 settings: CullSettings(), now: statsNow, calendar: utc)
        #expect(stats.total == 1)
        #expect(LibraryStats.date(of: lateAsset, calendar: utc) == late)
        #expect(LibraryStatsRange.last12.dateFilter(now: statsNow, calendar: utc)?.contains(late) == true)
    }

    @Test("This Year starts on January 1 and ends before next January 1")
    func thisYearBoundary() {
        let filter = LibraryStatsRange.year.dateFilter(now: statsNow, calendar: utc)
        #expect(filter?.start == utcDate(2026, 1, 1))
        #expect(filter?.end == utcDate(2027, 1, 1))
        #expect(filter?.contains(utcDate(2025, 12, 31, 23, 59)) == false)
        #expect(filter?.contains(utcDate(2026, 1, 1, 0, 0)) == true)
        #expect(filter?.contains(utcDate(2026, 12, 31, 23, 59)) == true)
        #expect(filter?.contains(utcDate(2027, 1, 1, 0, 0)) == false)
    }

    @Test("Keep rate, ranges, and histogram buckets count the fixed fixture")
    func keepRateAndHistogramCounts() {
        let all = LibraryStats(assets: statsFixture, range: .all,
                               settings: CullSettings(), now: statsNow, calendar: utc)

        #expect(all.total == 7)
        #expect(all.analyzed == 6)
        #expect(all.missing == 1)
        #expect(all.picks == 3)
        #expect(all.rejects == 2)
        #expect(all.unflagged == 2)
        #expect(all.unrated == 6)
        #expect(all.fiveStar == 1)
        #expect(all.keepRate == 0.6)
        #expect(all.focalLengths.map(\.count) == [1, 0, 0, 1, 1, 1, 0])
        #expect(all.apertures.map(\.count) == [1, 1, 1, 0, 1, 0])
        #expect(all.shutters.map(\.count) == [1, 0, 0, 1, 1, 1, 0, 0])
        #expect(all.isos.map(\.count) == [1, 0, 1, 1, 1, 0])
        #expect(all.blurry == 1)
        #expect(all.exposureIssues == 1)
        #expect(all.duplicates == 1)
        #expect(all.closedEyes == 1)
        #expect(all.backFocus == 1)
        #expect(all.cameras.first { $0.name == "Sony A7" }?.count == 3)
        #expect(all.cameras.first { $0.name == "Fujifilm X-T5" }?.count == 2)
        #expect(all.cameras.first { $0.name == "Unknown camera" }?.count == 1)
        #expect(all.cameras.first { $0.name == "Sony A7" }?.keepRate == 0.5)
        #expect(all.lensMissing == 2)
        #expect(all.lenses.first { $0.name == "XF 56mm" }?.count == 2)
        #expect(all.calendarFrames == 6)
        #expect(all.calendarDays == 6)

        let last12 = LibraryStats(assets: statsFixture, range: .last12,
                                  settings: CullSettings(), now: statsNow, calendar: utc)
        #expect(last12.total == 4)
        #expect(last12.picks == 2)
        #expect(last12.rejects == 1)
        #expect(last12.unflagged == 1)
        #expect(last12.keepRate == 2.0 / 3.0)
        #expect(last12.focalLengths.map(\.count) == [1, 0, 0, 0, 1, 0, 0])
        #expect(last12.blurry == 0)
        #expect(last12.exposureIssues == 1)
        #expect(last12.duplicates == 1)
        #expect(last12.backFocus == 1)
        #expect(last12.calendarFrames == 4)
        #expect(last12.calendarDays == 4)

        let year = LibraryStats(assets: statsFixture, range: .year,
                                settings: CullSettings(), now: statsNow, calendar: utc)
        #expect(year.total == 2)
        #expect(year.picks == 1)
        #expect(year.rejects == 1)
        #expect(year.keepRate == 0.5)
        #expect(year.focalLengths.map(\.count) == [0, 0, 0, 0, 1, 0, 0])
        #expect(year.cameras.first { $0.name == "Fujifilm X-T5" }?.count == 2)
        #expect(year.backFocus == 1)
        #expect(year.calendarFrames == 2)
        #expect(year.calendarDays == 2)
    }

    @Test("Statistics rows open exactly the photo set they counted")
    @MainActor
    func scopeHandOffUsesTheSameSet() async throws {
        let root = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-stats-checks-\(UUID().uuidString)", isDirectory: true)
        let trip = root.appendingPathComponent("trip", isDirectory: true)
        try FileManager.default.createDirectory(at: trip, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }

        // A and C are in the folder; the rest are at the root. Every file is a
        // plain file: the scan only needs a path and the metadata is applied
        // exactly as the analyzer applies it.
        for name in ["B", "D", "E", "F"] {
            try Data().write(to: root.appendingPathComponent("\(name).jpg"))
        }
        for name in ["A", "C"] {
            try Data().write(to: trip.appendingPathComponent("\(name).jpg"))
        }

        let suite = "negs.stats.checks.\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defaults.set(root.path, forKey: MediaLibrary.rootPathKey)
        // H is a known path that is offline, so it has no file date. It still
        // belongs to the library totals but not to the shooting calendar.
        defaults.set([root.standardizedFileURL.path: [root.appendingPathComponent("H.jpg").path]],
                     forKey: MediaLibrary.knownPathsKey)
        defer { defaults.removePersistentDomain(forName: suite) }

        let library = MediaLibrary(defaults: defaults)
        await library.scan()

        let urls = Dictionary(uniqueKeysWithValues: library.items.map {
            ($0.file.name.replacingOccurrences(of: ".jpg", with: ""), $0.url)
        })
        for item in statsFixture {
            let name = item.file.name.replacingOccurrences(of: ".jpg", with: "")
            guard let url = urls[name] else {
                Issue.record("fixture \(name) was not scanned")
                continue
            }
            if let analysis = item.analysis {
                library.applyAnalysis(analysis, to: url)
            }
            library.setFlag(item.flag, for: [url])
            library.setRating(item.rating, for: [url])
        }

        let now = Calendar.current.date(from: DateComponents(
            year: 2026, month: 12, day: 7, hour: 15, minute: 30
        ))!
        let last12Filter = LibraryStatsRange.last12.dateFilter(now: now, calendar: .current)!
        let yearFilter = LibraryStatsRange.year.dateFilter(now: now, calendar: .current)!
        let allStats = LibraryStats(assets: library.items, range: .all,
                                    settings: library.cullSettings, now: now, calendar: .current)
        let last12Stats = LibraryStats(assets: library.items, range: .last12,
                                       settings: library.cullSettings, now: now, calendar: .current)

        // Entering Statistics must not leave the page showing a scope the
        // previous grid still has. It starts from the whole library.
        library.cameraFilter = "Sony A7"
        library.unknownCameraFilter = true
        library.lensFilter = "FE 24mm"
        library.statFilter = LibraryStatsFilter(metric: .focal, index: 0, title: "≤ 24 mm")
        library.dateFilter = yearFilter
        library.folderFilter = "trip"
        library.filter = .picked
        library.reviewFilters = [.blurry]
        library.search = "A"
        library.statsRange = .year
        library.beginStatistics()
        #expect(library.cameraFilter == nil)
        #expect(!library.unknownCameraFilter)
        #expect(library.lensFilter == nil)
        #expect(library.statFilter == nil)
        #expect(library.dateFilter == nil)
        #expect(library.folderFilter == nil)
        #expect(library.filter == .all)
        #expect(library.reviewFilters.isEmpty)
        #expect(library.search.isEmpty)
        #expect(library.statsRange == .all)
        #expect(library.visibleItems.count == 7)

        func names() -> Set<String> {
            Set(library.visibleItems.map { $0.file.name.replacingOccurrences(of: ".jpg", with: "") })
        }

        // The All Time calendar summary counts only dated frames. It must not
        // also show the undated missing fixture when the row is clicked.
        library.applyStatsSelection(.dated, dateFilter: nil)
        #expect(library.visibleItems.count == allStats.calendarFrames)
        #expect(names() == ["A", "B", "C", "D", "E", "F"])

        // The KPI rows use the same hand-off; all counts include undated
        // photographs where the model's counts do.
        library.applyStatsSelection(.filter(.all), dateFilter: nil)
        #expect(library.visibleItems.count == allStats.total)
        #expect(names() == ["A", "B", "C", "D", "E", "F", "H"])

        library.applyStatsSelection(.filter(.rejected), dateFilter: nil)
        #expect(library.visibleItems.count == allStats.rejects)
        #expect(names() == ["B", "E"])

        library.applyStatsSelection(.filter(.unrated), dateFilter: nil)
        #expect(library.visibleItems.count == allStats.unrated)
        #expect(names() == ["A", "B", "D", "E", "F", "H"])

        library.applyStatsSelection(.filter(.fiveStar), dateFilter: nil)
        #expect(library.visibleItems.count == allStats.fiveStar)
        #expect(names() == ["C"])

        library.applyStatsSelection(.filter(.missing), dateFilter: nil)
        #expect(library.visibleItems.count == allStats.missing)
        #expect(names() == ["H"])

        // Camera row in Last 12 Months: A and D, not B (outside the window).
        let last12Camera = last12Stats.cameras.first { $0.name == "Sony A7" }!
        library.applyStatsSelection(.camera("Sony A7"), dateFilter: last12Filter)
        #expect(names() == ["A", "D"])
        #expect(library.visibleItems.count == last12Camera.count)
        #expect(library.lensFilter == nil)
        #expect(library.statFilter == nil)
        #expect(library.folderFilter == nil)
        #expect(library.dateFilter == last12Filter)

        // The "Unknown camera" gear row is a real scope too: analyzed frames
        // with no camera name, and no un-analyzed frame.
        let unknownCamera = try #require(allStats.cameras.first { $0.name == "Unknown camera" })
        library.applyStatsSelection(.unknownCamera, dateFilter: nil)
        #expect(library.visibleItems.count == unknownCamera.count)
        #expect(names() == ["F"])
        #expect(library.unknownCameraFilter)

        // Lens row: C and E. The previous camera scope is gone.
        let last12Lens = last12Stats.lenses.first { $0.name == "XF 56mm" }!
        library.applyStatsSelection(.lens("XF 56mm"), dateFilter: last12Filter)
        #expect(names() == ["C", "E"])
        #expect(library.visibleItems.count == last12Lens.count)
        #expect(library.cameraFilter == nil)
        #expect(library.statFilter == nil)

        // Histogram row: 50–69 mm is B only.
        library.applyStatsSelection(
            .histogram(LibraryStatsFilter(metric: .focal, index: 3, title: "50 – 69 mm")),
            dateFilter: nil
        )
        #expect(names() == ["B"])
        #expect(library.visibleItems.count == allStats.focalLengths[3].count)
        #expect(library.lensFilter == nil)

        // Folder row uses the exact folder path, not a filename substring.
        let tripFolder = try #require(library.items.first { $0.file.name == "A.jpg" }?.folder)
        let tripCount = allStats.folders.first { $0.path == tripFolder }!.count
        library.applyStatsSelection(.folder(tripFolder), dateFilter: nil)
        #expect(names() == ["A", "C"])
        #expect(library.visibleItems.count == tripCount)
        #expect(library.cameraFilter == nil)

        // Cull row.
        library.applyStatsSelection(.cull(.backFocus), dateFilter: nil)
        #expect(names() == ["C"])
        #expect(library.visibleItems.count == allStats.backFocus)
        #expect(library.reviewFilters == [.backFocus])

        // Pick row with the page's date range. The count the page showed for
        // PICKS in Last 12 Months is exactly what the grid now contains.
        library.applyStatsSelection(.filter(.picked), dateFilter: last12Filter)
        #expect(library.visibleItems.count == last12Stats.picks)
        #expect(names() == ["A", "C"])

        // A calendar day opens only that calendar day's photographs.
        let janFirst = LibraryStatsDateFilter.day(containing: Calendar.current.date(
            from: DateComponents(year: 2026, month: 1, day: 1)
        )!)
        library.applyStatsSelection(.dated, dateFilter: janFirst)
        #expect(names() == ["C"])
        #expect(library.visibleItems.count == 1)

        // The calendar summary opens exactly the frames it counted.
        library.applyStatsSelection(.dated, dateFilter: last12Filter)
        #expect(library.visibleItems.count == last12Stats.calendarFrames)

        // The page's camera row and the grid it opens agree in the year range.
        let yearStats = LibraryStats(assets: library.items, range: .year,
                                     settings: library.cullSettings, now: now, calendar: .current)
        let fuji = try #require(yearStats.cameras.first { $0.name == "Fujifilm X-T5" })
        library.applyStatsSelection(.camera("Fujifilm X-T5"), dateFilter: yearFilter)
        #expect(library.visibleItems.count == fuji.count)
        #expect(names() == ["C", "E"])

        // Leaving Statistics by clearing filters returns the whole library;
        // entering it again also resets the range and every scope.
        library.clearFilters()
        #expect(library.visibleItems.count == 7)
        #expect(library.statsRange == .all)
        #expect(!library.hasScopedFilters)

        // Choosing another Library root must not leave the new tree narrowed
        // by the calendar scope or the old Statistics range.
        let secondRoot = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-stats-second-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: secondRoot, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: secondRoot) }
        library.requiresCaptureDate = true
        library.statsRange = .year
        library.cameraFilter = "Sony A7"
        library.setRoot(secondRoot)
        #expect(!library.requiresCaptureDate)
        #expect(library.statsRange == .all)
        #expect(library.cameraFilter == nil)
        #expect(library.filter == .all)
    }
}

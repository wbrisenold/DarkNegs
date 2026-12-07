import Foundation

enum LibraryStatsRange: String, CaseIterable, Identifiable {
    case all, year, last12

    var id: String { rawValue }

    var title: String {
        switch self {
        case .all: "All Time"
        case .year: "This Year"
        case .last12: "Last 12 Months"
        }
    }

    func dateFilter(now: Date, calendar: Calendar) -> LibraryStatsDateFilter? {
        switch self {
        case .all:
            return nil
        case .year:
            guard let start = calendar.date(from: DateComponents(
                year: calendar.component(.year, from: now), month: 1, day: 1
            )), let next = calendar.date(byAdding: .year, value: 1, to: start) else { return nil }
            return LibraryStatsDateFilter(title: title, start: start, end: next)
        case .last12:
            guard let raw = calendar.date(byAdding: .month, value: -12, to: now) else { return nil }
            let start = calendar.startOfDay(for: raw)
            let today = calendar.startOfDay(for: now)
            guard let end = calendar.date(byAdding: .day, value: 1, to: today) else { return nil }
            return LibraryStatsDateFilter(title: title, start: start, end: end)
        }
    }

    func months(now: Date, calendar: Calendar, dates: [Date]) -> [Date] {
        switch self {
        case .year:
            let first = calendar.date(from: DateComponents(
                year: calendar.component(.year, from: now), month: 1, day: 1
            )) ?? now
            return (0 ..< 12).compactMap { calendar.date(byAdding: .month, value: $0, to: first) }
        case .last12:
            guard let start = dateFilter(now: now, calendar: calendar)?.start,
                  let first = calendar.date(from: calendar.dateComponents([.year, .month], from: start)),
                  let last = calendar.date(from: calendar.dateComponents([.year, .month], from: now)),
                  first <= last else { return [] }
            var months: [Date] = []
            var cursor = first
            while cursor <= last {
                months.append(cursor)
                guard let next = calendar.date(byAdding: .month, value: 1, to: cursor), next > cursor else { break }
                cursor = next
            }
            return months
        case .all:
            guard let earliest = dates.min(), let latest = dates.max() else {
                return Self.last12.months(now: now, calendar: calendar, dates: [])
            }
            guard let first = calendar.date(from: calendar.dateComponents([.year, .month], from: earliest)),
                  let last = calendar.date(from: calendar.dateComponents([.year, .month], from: latest)),
                  first <= last else { return [] }
            var months: [Date] = []
            var cursor = first
            while cursor <= last {
                months.append(cursor)
                guard let next = calendar.date(byAdding: .month, value: 1, to: cursor), next > cursor else { break }
                cursor = next
            }
            return months
        }
    }

    var calendarTitle: String {
        switch self {
        case .all: "All shooting months"
        case .year: "This year"
        case .last12: "Last 12 months"
        }
    }
}

struct LibraryStatsDateFilter: Equatable, Sendable {
    let title: String
    let start: Date
    let end: Date

    func contains(_ date: Date?) -> Bool {
        guard let date else { return false }
        // Half-open so a range is exactly whole calendar days: midnight that
        // starts the next day belongs to the next day, never to both.
        return date >= start && date < end
    }

    /// The one day containing `date`, from its start to the next day's start.
    static func day(containing date: Date, calendar: Calendar = .current) -> LibraryStatsDateFilter {
        let start = calendar.startOfDay(for: date)
        let end = calendar.date(byAdding: .day, value: 1, to: start) ?? start.addingTimeInterval(86_400)
        return LibraryStatsDateFilter(
            title: date.formatted(.dateTime.year().month(.abbreviated).day()),
            start: start,
            end: end
        )
    }
}

enum LibraryStatsSelection: Equatable {
    case filter(LibraryFilter)
    case camera(String)
    /// Analyzed frames with no camera name; the gear table's "Unknown camera" row.
    case unknownCamera
    case lens(String)
    case histogram(LibraryStatsFilter)
    case cull(CullFilter)
    case folder(String)
    /// The shooting calendar only counts photographs with a capture date, so
    /// its summary must open that set rather than every photograph in the range.
    case dated
}

/// Histogram bar. `index` bucket in metric's fixed ladder.
struct LibraryStatsFilter: Equatable, Sendable {
    enum Metric: String, Sendable {
        case focal, aperture, shutter, iso
    }

    let metric: Metric
    let index: Int
    let title: String

    func matches(_ analysis: CullAnalysis?) -> Bool {
        guard let analysis else { return false }
        switch metric {
        case .focal:
            guard let value = analysis.focalLengthMM else { return false }
            return Self.focalIndex(value) == index
        case .aperture:
            guard let value = analysis.aperture else { return false }
            return Self.apertureIndex(value) == index
        case .shutter:
            guard let text = analysis.shutterSpeed,
                  let value = Self.shutterSeconds(text) else { return false }
            return Self.shutterIndex(value) == index
        case .iso:
            guard let value = analysis.iso else { return false }
            return Self.isoIndex(value) == index
        }
    }

    static func focalIndex(_ value: Double) -> Int? {
        guard value > 0 else { return nil }
        if value <= 24 { return 0 }
        if value <= 34 { return 1 }
        if value <= 49 { return 2 }
        if value <= 69 { return 3 }
        if value <= 99 { return 4 }
        if value <= 199 { return 5 }
        return 6
    }

    static func apertureIndex(_ value: Double) -> Int? {
        guard value > 0 else { return nil }
        if value <= 1.8 { return 0 }
        if value <= 2.8 { return 1 }
        if value <= 4 { return 2 }
        if value <= 5.6 { return 3 }
        if value <= 8 { return 4 }
        return 5
    }

    static func shutterSeconds(_ text: String) -> Double? {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        if let slash = text.firstIndex(of: "/") {
            guard let top = Double(text[..<slash]),
                  let bottom = Double(text[text.index(after: slash)...]), bottom > 0 else { return nil }
            return top / bottom
        }
        guard let seconds = Double(text), seconds > 0 else { return nil }
        return seconds
    }

    static func shutterIndex(_ seconds: Double) -> Int? {
        guard seconds > 0 else { return nil }
        if seconds <= 1.0 / 1000 { return 0 }
        if seconds <= 1.0 / 500 { return 1 }
        if seconds <= 1.0 / 250 { return 2 }
        if seconds <= 1.0 / 125 { return 3 }
        if seconds <= 1.0 / 60 { return 4 }
        if seconds <= 1.0 / 30 { return 5 }
        if seconds <= 1.0 / 15 { return 6 }
        return 7
    }

    static func isoIndex(_ value: Int) -> Int? {
        guard value > 0 else { return nil }
        if value <= 100 { return 0 }
        if value <= 400 { return 1 }
        if value <= 800 { return 2 }
        if value <= 1600 { return 3 }
        if value <= 3200 { return 4 }
        return 5
    }
}

struct LibraryStatsGear: Identifiable {
    let name: String
    /// The analysis value a click filters by; nil for unknown gear.
    let filter: String?
    let count: Int
    let picks: Int
    let rejects: Int

    var id: String { name }

    var keepRate: Double? {
        picks + rejects == 0 ? nil : Double(picks) / Double(picks + rejects)
    }
}

struct LibraryStatsBucket: Identifiable {
    let label: String
    var count = 0
    var id: String { label }
}

struct LibraryStatsFolder: Identifiable {
    let name: String
    let path: String
    let count: Int
    let bytes: Int64
    var id: String { path }
}

struct LibraryStatsDay: Identifiable {
    let date: Date
    let count: Int
    var id: Date { date }
}

struct LibraryStatsMonth: Identifiable {
    let label: String
    let days: [LibraryStatsDay?]
    var id: String { label }
}

struct LibraryStats {
    let total: Int
    let analyzed: Int
    let missing: Int
    let picks: Int
    let rejects: Int
    let unflagged: Int
    let unrated: Int
    let fiveStar: Int
    let totalBytes: Int64
    let folderCount: Int
    let span: String
    let cameras: [LibraryStatsGear]
    let lenses: [LibraryStatsGear]
    let lensMissing: Int
    let focalLengths: [LibraryStatsBucket]
    let apertures: [LibraryStatsBucket]
    let shutters: [LibraryStatsBucket]
    let isos: [LibraryStatsBucket]
    let folders: [LibraryStatsFolder]
    let blurry: Int
    let exposureIssues: Int
    let duplicates: Int
    let closedEyes: Int
    let backFocus: Int
    let calendarMonths: [LibraryStatsMonth]
    let calendarFrames: Int
    let calendarDays: Int
    let calendarMax: Int
    let calendarTitle: String

    var keepRate: Double? {
        picks + rejects == 0 ? nil : Double(picks) / Double(picks + rejects)
    }

    init(assets: [LibraryAsset], range: LibraryStatsRange, settings: CullSettings,
         now: Date = Date(), calendar: Calendar = .current)
    {
        calendarTitle = range.calendarTitle
        let dateFilter = range.dateFilter(now: now, calendar: calendar)
        let inRange = assets.filter { dateFilter?.contains(Self.date(of: $0, calendar: calendar)) ?? true }

        var totalCount = 0, analyzedCount = 0, missingCount = 0
        var picksCount = 0, rejectsCount = 0, unflaggedCount = 0
        var unratedCount = 0, fiveStarCount = 0, lensMissingCount = 0
        var bytes: Int64 = 0
        var folderTotals: [String: (count: Int, bytes: Int64)] = [:]
        var cameraTotals: [String: (count: Int, picks: Int, rejects: Int)] = [:]
        var cameraUnknown = (count: 0, picks: 0, rejects: 0)
        var lensTotals: [String: (count: Int, picks: Int, rejects: Int)] = [:]
        var focal = Self.focalBuckets
        var aperture = Self.apertureBuckets
        var shutter = Self.shutterBuckets
        var iso = Self.isoBuckets
        var blurryCount = 0, exposureCount = 0, duplicateCount = 0
        var closedEyesCount = 0, backFocusCount = 0
        var dates: [Date] = []
        var byDay: [Date: Int] = [:]

        for item in inRange {
            totalCount += 1
            analyzedCount += item.isAnalyzed ? 1 : 0
            missingCount += item.missing ? 1 : 0
            unratedCount += item.rating == 0 ? 1 : 0
            fiveStarCount += item.rating == 5 ? 1 : 0
            switch item.flag {
            case .picked: picksCount += 1
            case .rejected: rejectsCount += 1
            case .none: unflaggedCount += 1
            }
            let size = Int64(item.file.size ?? 0)
            bytes += size
            folderTotals[item.folder, default: (0, 0)].count += 1
            folderTotals[item.folder, default: (0, 0)].bytes += size

            let picks = item.flag == .picked ? 1 : 0
            let rejects = item.flag == .rejected ? 1 : 0
            if let analysis = item.analysis {
                if analysis.lensName == nil { lensMissingCount += 1 }
                if let camera = analysis.cameraName {
                    cameraTotals[camera, default: (0, 0, 0)].count += 1
                    cameraTotals[camera, default: (0, 0, 0)].picks += picks
                    cameraTotals[camera, default: (0, 0, 0)].rejects += rejects
                } else {
                    cameraUnknown.count += 1
                    cameraUnknown.picks += picks
                    cameraUnknown.rejects += rejects
                }
                if let lens = analysis.lensName {
                    lensTotals[lens, default: (0, 0, 0)].count += 1
                    lensTotals[lens, default: (0, 0, 0)].picks += picks
                    lensTotals[lens, default: (0, 0, 0)].rejects += rejects
                }
                if let value = analysis.focalLengthMM, let index = LibraryStatsFilter.focalIndex(value) {
                    focal[index].count += 1
                }
                if let value = analysis.aperture, let index = LibraryStatsFilter.apertureIndex(value) {
                    aperture[index].count += 1
                }
                if let value = analysis.shutterSpeed.flatMap(LibraryStatsFilter.shutterSeconds),
                   let index = LibraryStatsFilter.shutterIndex(value)
                {
                    shutter[index].count += 1
                }
                if let value = analysis.iso, let index = LibraryStatsFilter.isoIndex(value) {
                    iso[index].count += 1
                }
                if cullIsBlurry(analysis.blur, analysis.subjectFocus, settings) { blurryCount += 1 }
                if cullHasExposureIssue(analysis.exposure, settings) { exposureCount += 1 }
                if analysis.duplicateGroupID != nil { duplicateCount += 1 }
                if analysis.closedEyes?.hasClosedEyes == true { closedEyesCount += 1 }
                if analysis.subjectFocus?.verdict == "BackFocus" { backFocusCount += 1 }
            }

            if let date = Self.date(of: item, calendar: calendar) {
                dates.append(date)
                byDay[calendar.startOfDay(for: date), default: 0] += 1
            }
        }

        total = totalCount
        analyzed = analyzedCount
        missing = missingCount
        picks = picksCount
        rejects = rejectsCount
        unflagged = unflaggedCount
        unrated = unratedCount
        fiveStar = fiveStarCount
        totalBytes = bytes
        lensMissing = lensMissingCount
        folderCount = folderTotals.count
        folders = folderTotals.map {
            LibraryStatsFolder(name: $0.key.isEmpty ? "Library root" : $0.key, path: $0.key,
                               count: $0.value.count, bytes: $0.value.bytes)
        }
        .sorted { $0.count == $1.count ? $0.name < $1.name : $0.count > $1.count }
        cameras = Self.gear(from: cameraTotals, unknown: cameraUnknown, unknownName: "Unknown camera")
        lenses = Self.gear(from: lensTotals, unknown: nil, unknownName: nil)
        focalLengths = focal
        apertures = aperture
        shutters = shutter
        isos = iso
        self.blurry = blurryCount
        exposureIssues = exposureCount
        duplicates = duplicateCount
        self.closedEyes = closedEyesCount
        self.backFocus = backFocusCount

        let first = dates.min(), last = dates.max()
        if let first, let last {
            span = "\(first.formatted(.dateTime.month(.abbreviated).year())) – \(last.formatted(.dateTime.month(.abbreviated).year()))"
        } else {
            span = "No capture dates"
        }

        var months: [LibraryStatsMonth] = []
        var frames = 0, days = 0, maxDay = 0
        for month in range.months(now: now, calendar: calendar, dates: dates) {
            guard let first = calendar.date(from: calendar.dateComponents([.year, .month], from: month)),
                  let dayRange = calendar.range(of: .day, in: .month, for: first)
            else { continue }
            let weekday = calendar.component(.weekday, from: first)
            let offset = (weekday - calendar.firstWeekday + 7) % 7
            var cells: [LibraryStatsDay?] = Array(repeating: nil, count: offset)
            for day in dayRange {
                guard let date = calendar.date(byAdding: .day, value: day - 1, to: first) else { continue }
                let count = byDay[calendar.startOfDay(for: date)] ?? 0
                frames += count
                if count > 0 { days += 1 }
                maxDay = Swift.max(maxDay, count)
                cells.append(LibraryStatsDay(date: date, count: count))
            }
            while cells.count % 7 != 0 { cells.append(nil) }
            months.append(LibraryStatsMonth(
                label: first.formatted(.dateTime.month(.abbreviated).year()),
                days: cells
            ))
        }
        calendarMonths = months
        calendarFrames = frames
        calendarDays = days
        calendarMax = maxDay
    }

    static func date(of asset: LibraryAsset, calendar: Calendar) -> Date? {
        if let day = asset.analysis?.captureDay {
            let parts = day.split(separator: "-").compactMap { Int($0) }
            if parts.count == 3, let date = calendar.date(from: DateComponents(
                year: parts[0], month: parts[1], day: parts[2]
            )) {
                return date
            }
        }
        if let timestamp = asset.analysis?.captureTimestamp {
            // Old cache: EXIF naive time was stored as UTC. Read its UTC day,
            // then rebuild that wall date in this Mac's zone.
            var utc = Calendar(identifier: .gregorian)
            utc.timeZone = TimeZone(secondsFromGMT: 0) ?? utc.timeZone
            let date = Date(timeIntervalSince1970: TimeInterval(timestamp))
            let parts = utc.dateComponents([.year, .month, .day], from: date)
            return calendar.date(from: parts) ?? date
        }
        return asset.file.modified
    }

    private static func gear(from totals: [String: (count: Int, picks: Int, rejects: Int)],
                             unknown: (count: Int, picks: Int, rejects: Int)?,
                             unknownName: String?) -> [LibraryStatsGear]
    {
        var result = totals.map {
            LibraryStatsGear(name: $0.key, filter: $0.key, count: $0.value.count,
                             picks: $0.value.picks, rejects: $0.value.rejects)
        }
        if let unknown, let unknownName, unknown.count > 0 {
            result.append(LibraryStatsGear(name: unknownName, filter: nil, count: unknown.count,
                                           picks: unknown.picks, rejects: unknown.rejects))
        }
        return result.sorted { $0.count == $1.count ? $0.name < $1.name : $0.count > $1.count }
    }

    private static let focalBuckets = [
        LibraryStatsBucket(label: "≤ 24 mm"),
        LibraryStatsBucket(label: "25 – 34 mm"),
        LibraryStatsBucket(label: "35 – 49 mm"),
        LibraryStatsBucket(label: "50 – 69 mm"),
        LibraryStatsBucket(label: "70 – 99 mm"),
        LibraryStatsBucket(label: "100 – 199 mm"),
        LibraryStatsBucket(label: "200 mm +"),
    ]

    private static let apertureBuckets = [
        LibraryStatsBucket(label: "≤ f/1.8"),
        LibraryStatsBucket(label: "f/2 – f/2.8"),
        LibraryStatsBucket(label: "f/3.2 – f/4"),
        LibraryStatsBucket(label: "f/4.5 – f/5.6"),
        LibraryStatsBucket(label: "f/6.3 – f/8"),
        LibraryStatsBucket(label: "f/9 +"),
    ]

    private static let shutterBuckets = [
        LibraryStatsBucket(label: "1/1000 or faster"),
        LibraryStatsBucket(label: "1/500 – 1/999"),
        LibraryStatsBucket(label: "1/250 – 1/499"),
        LibraryStatsBucket(label: "1/125 – 1/249"),
        LibraryStatsBucket(label: "1/60 – 1/124"),
        LibraryStatsBucket(label: "1/30 – 1/59"),
        LibraryStatsBucket(label: "1/15 – 1/29"),
        LibraryStatsBucket(label: "Slower than 1/15"),
    ]

    private static let isoBuckets = [
        LibraryStatsBucket(label: "ISO 100 or less"),
        LibraryStatsBucket(label: "ISO 200 – 400"),
        LibraryStatsBucket(label: "ISO 500 – 800"),
        LibraryStatsBucket(label: "ISO 1000 – 1600"),
        LibraryStatsBucket(label: "ISO 2000 – 3200"),
        LibraryStatsBucket(label: "ISO 6400 +"),
    ]

}

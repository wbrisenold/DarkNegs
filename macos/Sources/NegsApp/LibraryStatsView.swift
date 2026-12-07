import Foundation
import SwiftUI

// The Library statistics page. Model and filtering live in LibraryStats.swift.

struct LibraryStatsView: View {
    @Bindable var library: MediaLibrary
    let onOpen: (LibraryStatsSelection, LibraryStatsDateFilter?) -> Void

    @State private var now = Date()
    @State private var showAllCameras = false
    @State private var showAllLenses = false
    @State private var showAllFolders = false
    @State private var showAllMonths = false

    private var range: LibraryStatsRange { library.statsRange }

    private var dateFilter: LibraryStatsDateFilter? {
        range.dateFilter(now: now, calendar: .current)
    }

    var body: some View {
        let stats = LibraryStats(assets: library.items, range: range,
                                 settings: library.cullSettings, now: now)
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                pageHeader(stats)
                kpis(stats)
                calendar(stats)
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 300), spacing: 12)],
                          alignment: .leading, spacing: 12) {
                    cameras(stats)
                    lenses(stats)
                    culling(stats)
                    disk(stats)
                    histogram("FOCAL LENGTH", metric: .focal, buckets: stats.focalLengths,
                              note: "\(stats.analyzed) analyzed frames")
                    histogram("APERTURE", metric: .aperture, buckets: stats.apertures,
                              note: "\(stats.analyzed) analyzed frames")
                    histogram("SHUTTER", metric: .shutter, buckets: stats.shutters,
                              note: "\(stats.analyzed) analyzed frames")
                    histogram("ISO", metric: .iso, buckets: stats.isos,
                              note: "\(stats.analyzed) analyzed frames")
                    folders(stats)
                }
            }
            .padding(18)
            .frame(maxWidth: 1180, alignment: .leading)
        }
        .scrollIndicators(.hidden)
        .background(Theme.bg)
        .onAppear { now = Date() }
    }

    private func pageHeader(_ stats: LibraryStats) -> some View {
        HStack(alignment: .bottom, spacing: 16) {
            VStack(alignment: .leading, spacing: 4) {
                Text("LIBRARY STATISTICS")
                    .font(Theme.text(9, weight: 700)).tracking(1.5)
                    .foregroundStyle(Theme.accent)
                Text("What you shoot")
                    .font(Theme.text(24, weight: 700)).tracking(0.2)
                    .foregroundStyle(Theme.paper)
                Text("\(stats.total.formatted()) photographs · \(stats.span)")
                    .font(Theme.ui(10)).foregroundStyle(Theme.dim)
            }
            Spacer(minLength: 8)
            if library.isAnalyzing {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text("\(library.cullProgress)/\(library.cullTotal)")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim).monospacedDigit()
                }
            }
            rangePicker
        }
    }

    private var rangePicker: some View {
        HStack(spacing: 2) {
            ForEach(LibraryStatsRange.allCases) { option in
                Button {
                    library.statsRange = option
                    now = Date()
                } label: {
                    Text(option.title)
                        .font(Theme.ui(9.5, weight: .medium))
                        .foregroundStyle(library.statsRange == option ? Theme.paper : Theme.dim)
                        .padding(.horizontal, 9).padding(.vertical, 5)
                        .background(library.statsRange == option ? Theme.accent.opacity(0.18) : .clear,
                                    in: RoundedRectangle(cornerRadius: 4))
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(library.statsRange == option ? .isSelected : [])
            }
        }
        .padding(2)
        .background(Theme.panel, in: RoundedRectangle(cornerRadius: 6))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.7))
    }

    private func kpis(_ stats: LibraryStats) -> some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 8)],
                  alignment: .leading, spacing: 8) {
            kpi("PHOTOGRAPHS", value: stats.total, detail: "\(stats.analyzed) analyzed") {
                onOpen(.filter(.all), dateFilter)
            }
            kpi("PICKS", value: stats.picks,
                detail: stats.keepRate.map { "\(percent($0)) keep rate" } ?? "No decisions",
                tint: Theme.accent) {
                onOpen(.filter(.picked), dateFilter)
            }
            kpi("REJECTED", value: stats.rejects,
                detail: stats.total == 0 ? "—" : "\(percent(Double(stats.rejects) / Double(stats.total))) of library",
                tint: Theme.warn) {
                onOpen(.filter(.rejected), dateFilter)
            }
            kpi("UNRATED", value: stats.unrated,
                detail: "\(stats.fiveStar) at five stars") {
                onOpen(.filter(.unrated), dateFilter)
            }
        }
    }

    private func kpi(_ title: String, value: Int, detail: String,
                     tint: Color = Theme.paper, action: @escaping () -> Void) -> some View
    {
        Button(action: action) {
            VStack(alignment: .leading, spacing: 5) {
                Text(title).font(Theme.text(8, weight: 700)).tracking(1.1)
                    .foregroundStyle(Theme.dim)
                Text(value.formatted())
                    .font(Theme.text(25, weight: 700)).monospacedDigit()
                    .foregroundStyle(tint)
                Text(detail).font(Theme.ui(9)).foregroundStyle(Theme.dim).lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
            .background(Theme.panel, in: RoundedRectangle(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.7))
            .contentShape(RoundedRectangle(cornerRadius: 6))
        }
        .buttonStyle(.plain)
        .help("Show \(title.lowercased()) in the Library")
    }

    private func cameras(_ stats: LibraryStats) -> some View {
        StatsCard("CAMERAS", note: stats.cameras.isEmpty ? nil : "\(stats.cameras.count) bodies") {
            if stats.cameras.isEmpty {
                empty("Analyze frames to read camera names.")
            } else {
                let maxCount = stats.cameras.map(\.count).max() ?? 1
                let shown = showAllCameras ? stats.cameras : Array(stats.cameras.prefix(7))
                ForEach(shown) { gear in
                    gearRow(gear, max: maxCount, action: gear.filter.map { value in
                        { onOpen(.camera(value), dateFilter) }
                    } ?? {
                        onOpen(.unknownCamera, dateFilter)
                    })
                }
                if stats.cameras.count > 7 {
                    moreButton(showAllCameras, total: stats.cameras.count) { showAllCameras.toggle() }
                }
            }
        }
    }

    private func lenses(_ stats: LibraryStats) -> some View {
        StatsCard("LENSES", note: stats.lenses.isEmpty ? nil : "\(stats.lenses.count) lenses") {
            if stats.lenses.isEmpty {
                empty("Analyze frames to read lens names.")
            } else {
                let maxCount = stats.lenses.map(\.count).max() ?? 1
                let shown = showAllLenses ? stats.lenses : Array(stats.lenses.prefix(7))
                ForEach(shown) { gear in
                    gearRow(gear, max: maxCount, action: gear.filter.map { value in
                        { onOpen(.lens(value), dateFilter) }
                    })
                }
                if stats.lenses.count > 7 {
                    moreButton(showAllLenses, total: stats.lenses.count) { showAllLenses.toggle() }
                }
            }
            if stats.lensMissing > 0 {
                Text("Cached frames predate lens reading. Analyze All Again to fill \(stats.lensMissing).")
                    .font(Theme.ui(8.5)).foregroundStyle(Theme.dim)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func gearRow(_ gear: LibraryStatsGear, max: Int, action: (() -> Void)?) -> some View {
        Button {
            action?()
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Text(gear.name).lineLimit(1).truncationMode(.middle)
                        .font(Theme.ui(9.5, weight: .medium)).foregroundStyle(Theme.label)
                    Spacer(minLength: 4)
                    Text("\(gear.count)").font(Theme.ui(9)).monospacedDigit().foregroundStyle(Theme.paper)
                    if let keep = gear.keepRate {
                        Text("\(percent(keep)) keep")
                            .font(Theme.ui(8.5)).foregroundStyle(Theme.dim).monospacedDigit()
                    }
                }
                bar(Double(gear.count), max: Double(max), tint: Theme.accent)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(action == nil)
        .help(action == nil ? gear.name : "Show \(gear.name) in the Library")
    }

    private func culling(_ stats: LibraryStats) -> some View {
        StatsCard("CULLING", note: "\(stats.analyzed) of \(stats.total) analyzed") {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(stats.keepRate.map(percent) ?? "—")
                    .font(Theme.text(26, weight: 700)).monospacedDigit()
                    .foregroundStyle(Theme.accent)
                Text("keep rate").font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                Spacer()
                Text("\(stats.picks) picks · \(stats.rejects) rejects")
                    .font(Theme.ui(9)).foregroundStyle(Theme.dim)
            }
            stackedFlags(stats)
            analyzedBar(stats)
            LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 7) {
                metric("Blurry", stats.blurry, warn: true, open: .cull(.blurry))
                metric("Exposure", stats.exposureIssues, warn: true, open: .cull(.exposure))
                metric("Back focus", stats.backFocus, warn: true, open: .cull(.backFocus))
                metric("Closed eyes", stats.closedEyes, warn: true, open: .cull(.closedEyes))
                metric("In duplicate groups", stats.duplicates, open: .cull(.duplicates))
                metric("Five stars", stats.fiveStar, open: .filter(.fiveStar))
            }
            if stats.analyzed == 0 {
                empty("Analyze frames to fill culling progress.")
            }
        }
    }

    private func stackedFlags(_ stats: LibraryStats) -> some View {
        GeometryReader { proxy in
            HStack(spacing: 0) {
                if stats.picks > 0 {
                    Capsule().fill(Theme.accent)
                        .frame(width: proxy.size.width * CGFloat(stats.picks) / CGFloat(max(1, stats.total)))
                }
                if stats.rejects > 0 {
                    Capsule().fill(Theme.warn)
                        .frame(width: proxy.size.width * CGFloat(stats.rejects) / CGFloat(max(1, stats.total)))
                }
                if stats.unflagged > 0 {
                    Capsule().fill(Theme.track.opacity(0.45))
                }
            }
        }
        .frame(height: 6)
        .clipShape(Capsule())
        .accessibilityLabel("\(stats.picks) picks, \(stats.rejects) rejected, \(stats.unflagged) unflagged")
    }

    private func analyzedBar(_ stats: LibraryStats) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                Text("Analyzed").font(Theme.ui(9)).foregroundStyle(Theme.dim)
                Spacer()
                Text("\(stats.analyzed)/\(stats.total)").font(Theme.ui(9)).foregroundStyle(Theme.label).monospacedDigit()
            }
            bar(Double(stats.analyzed), max: Double(max(1, stats.total)), tint: Theme.select)
        }
    }

    private func metric(_ title: String, _ value: Int, warn: Bool = false,
                        open: LibraryStatsSelection? = nil) -> some View
    {
        Button {
            if let open { onOpen(open, dateFilter) }
        } label: {
            HStack(spacing: 5) {
                Circle().fill(warn && value > 0 ? Theme.warn : Theme.track)
                    .frame(width: 4, height: 4)
                Text(title).font(Theme.ui(8.5)).foregroundStyle(Theme.dim).lineLimit(1)
                Spacer(minLength: 2)
                Text("\(value)").font(Theme.ui(9, weight: .medium)).monospacedDigit()
                    .foregroundStyle(warn && value > 0 ? Theme.warn : Theme.label)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .allowsHitTesting(open != nil && value > 0)
        .help(open == nil || value == 0 ? "\(title): \(value)" : "Show \(title.lowercased()) in the Library")
    }

    private func disk(_ stats: LibraryStats) -> some View {
        StatsCard("LIBRARY", note: "\(stats.folderCount) folders") {
            fact("Photographs", stats.total.formatted(), action: .filter(.all))
            fact("On disk", bytes(stats.totalBytes), action: .filter(.all))
            fact("Missing", "\(stats.missing)", action: .filter(.missing))
            fact("Capture span", stats.span, action: .filter(.all))
            fact("Culling", stats.analyzed == 0 ? "Not analyzed" : "\(stats.analyzed) analyzed")
            Text("Disk size is the files’ current size.")
                .font(Theme.ui(8.5)).foregroundStyle(Theme.dim)
        }
    }

    private func folders(_ stats: LibraryStats) -> some View {
        StatsCard("FOLDERS", note: "\(stats.folderCount) folders") {
            if stats.folders.isEmpty {
                empty("No photographs in this range.")
            } else {
                let shown = showAllFolders ? stats.folders : Array(stats.folders.prefix(8))
                ForEach(shown) { folder in
                    Button {
                        onOpen(.folder(folder.path), dateFilter)
                    } label: {
                        HStack(spacing: 6) {
                            Image(systemName: "folder").font(.system(size: 8.5))
                                .foregroundStyle(Theme.dim)
                            Text(folder.name).lineLimit(1).truncationMode(.middle)
                                .font(Theme.ui(9.5)).foregroundStyle(Theme.label)
                            Spacer(minLength: 4)
                            Text(bytes(folder.bytes)).font(Theme.ui(8.5)).foregroundStyle(Theme.dim)
                                .monospacedDigit()
                            Text("\(folder.count)").font(Theme.ui(9, weight: .medium))
                                .foregroundStyle(Theme.paper).monospacedDigit()
                        }
                        .padding(.vertical, 2)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help("Show \(folder.name) in the Library")
                }
                if stats.folders.count > 8 {
                    moreButton(showAllFolders, total: stats.folders.count) { showAllFolders.toggle() }
                }
            }
        }
    }

    private func moreButton(_ expanded: Bool, total: Int, action: @escaping () -> Void) -> some View {
        Button(expanded ? "Show less" : "Show all \(total)") { action() }
            .buttonStyle(.plain)
            .font(Theme.ui(9))
            .foregroundStyle(Theme.accent)
            .padding(.top, 1)
    }

    private func histogram(_ title: String, metric kind: LibraryStatsFilter.Metric,
                           buckets: [LibraryStatsBucket], note: String) -> some View
    {
        StatsCard(title, note: note) {
            let max = buckets.map(\.count).max() ?? 0
            if max == 0 {
                empty("No metadata in this range.")
            } else {
                ForEach(Array(buckets.enumerated()), id: \.element.id) { index, bucket in
                    Button {
                        onOpen(.histogram(LibraryStatsFilter(metric: kind, index: index,
                                                             title: bucket.label)), dateFilter)
                    } label: {
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(bucket.label).font(Theme.ui(8.5)).foregroundStyle(Theme.label)
                                    .lineLimit(1)
                                Spacer(minLength: 4)
                                Text("\(bucket.count)").font(Theme.ui(8.5)).monospacedDigit()
                                    .foregroundStyle(Theme.dim)
                            }
                            bar(Double(bucket.count), max: Double(max), tint: Theme.accent.opacity(0.8))
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .allowsHitTesting(bucket.count > 0)
                    .help(bucket.count == 0 ? "No photographs" : "Show \(bucket.label) in the Library")
                }
            }
        }
    }

    private func calendar(_ stats: LibraryStats) -> some View {
        let calendar = Calendar.current
        let symbols = calendar.veryShortWeekdaySymbols
        let weekdays = (0 ..< 7).map { symbols[(calendar.firstWeekday - 1 + $0) % 7] }
        let months = showAllMonths || stats.calendarMonths.count <= 24
            ? stats.calendarMonths : Array(stats.calendarMonths.suffix(24))
        let note = stats.calendarMonths.count > 24 && !showAllMonths
            ? "Latest 24 of \(stats.calendarMonths.count) months" : stats.calendarTitle
        return StatsCard("SHOOTING CALENDAR", note: note) {
            HStack(alignment: .top, spacing: 18) {
                VStack(spacing: 2) {
                    HStack(spacing: 2) {
                        Color.clear.frame(width: 46, height: 9)
                        ForEach(Array(weekdays.enumerated()), id: \.offset) { _, weekday in
                            Text(weekday)
                                .font(Theme.ui(7.5)).foregroundStyle(Theme.dim)
                                .frame(width: 9, height: 9)
                        }
                    }
                    ForEach(months) { month in
                        HStack(spacing: 2) {
                            Text(month.label)
                                .font(Theme.ui(8.5)).foregroundStyle(Theme.dim)
                                .frame(width: 46, alignment: .leading)
                            ForEach(Array(month.days.enumerated()), id: \.offset) { _, day in
                                if let day {
                                    Button {
                                        onOpen(.dated, .day(containing: day.date))
                                    } label: {
                                        RoundedRectangle(cornerRadius: 1.5)
                                            .fill(dayFill(day, max: stats.calendarMax))
                                            .frame(width: 9, height: 9)
                                    }
                                    .buttonStyle(.plain)
                                    .allowsHitTesting(day.count > 0)
                                    .help("\(day.date.formatted(date: .abbreviated, time: .omitted)): \(day.count) photograph\(day.count == 1 ? "" : "s")")
                                    .accessibilityLabel(
                                        "\(day.date.formatted(date: .abbreviated, time: .omitted)), \(day.count) photographs"
                                    )
                                } else {
                                    Color.clear.frame(width: 9, height: 9)
                                        .accessibilityHidden(true)
                                }
                            }
                        }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel("Shooting calendar")
                VStack(alignment: .leading, spacing: 8) {
                    Button {
                        onOpen(.dated, dateFilter)
                    } label: {
                        Text(stats.calendarFrames.formatted())
                            .font(Theme.text(22, weight: 700)).monospacedDigit()
                            .foregroundStyle(Theme.paper)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help("Show these photographs in the Library")
                    Text("photographs on \(stats.calendarDays) shooting days")
                        .font(Theme.ui(9)).foregroundStyle(Theme.dim)
                    HStack(spacing: 4) {
                        Text("Less").font(Theme.ui(8)).foregroundStyle(Theme.dim)
                        ForEach([0.15, 0.35, 0.55, 0.8, 1.0], id: \.self) { opacity in
                            RoundedRectangle(cornerRadius: 1.5)
                                .fill(Theme.accent.opacity(opacity))
                                .frame(width: 9, height: 9)
                        }
                        Text("More").font(Theme.ui(8)).foregroundStyle(Theme.dim)
                    }
                    Spacer(minLength: 0)
                    Text("Each row is a month; each square a day.")
                        .font(Theme.ui(8.5)).foregroundStyle(Theme.dim)
                }
                Spacer(minLength: 0)
            }
            .padding(.top, 2)
            if stats.calendarMonths.count > 24 {
                moreButton(showAllMonths, total: stats.calendarMonths.count) { showAllMonths.toggle() }
            }
        }
    }

    private func dayFill(_ day: LibraryStatsDay?, max: Int) -> Color {
        guard let day else { return .clear }
        guard day.count > 0 else { return Theme.track.opacity(0.25) }
        let ratio = log(1 + Double(day.count)) / log(1 + Double(Swift.max(1, max)))
        return Theme.accent.opacity(0.25 + 0.75 * ratio)
    }

    private func fact(_ title: String, _ value: String,
                      action: LibraryStatsSelection? = nil) -> some View
    {
        Button {
            if let action { onOpen(action, dateFilter) }
        } label: {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(title).font(Theme.ui(9)).foregroundStyle(Theme.dim).frame(width: 88, alignment: .leading)
                Text(value).font(Theme.ui(9.5)).foregroundStyle(Theme.label).lineLimit(2)
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .allowsHitTesting(action != nil)
        .help(action == nil ? "" : "Show \(title.lowercased()) in the Library")
    }

    private func bar(_ value: Double, max: Double, tint: Color = Theme.accent) -> some View {
        GeometryReader { proxy in
            ZStack(alignment: .leading) {
                Capsule().fill(Theme.track.opacity(0.25))
                if value > 0, max > 0 {
                    Capsule().fill(tint)
                        .frame(width: Swift.max(2, proxy.size.width * CGFloat(value / max)))
                }
            }
        }
        .frame(height: 5)
    }

    private func empty(_ text: String) -> some View {
        Text(text).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            .fixedSize(horizontal: false, vertical: true)
    }

    private func percent(_ value: Double) -> String {
        "\(Int((value * 100).rounded()))%"
    }

    private func bytes(_ value: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: value, countStyle: .file)
    }
}

private struct StatsCard<Content: View>: View {
    let title: String
    let note: String?
    let content: Content

    init(_ title: String, note: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.note = note
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(title).font(Theme.text(8.5, weight: 700)).tracking(1.2)
                    .foregroundStyle(Theme.dim)
                Spacer(minLength: 0)
                if let note {
                    Text(note).font(Theme.ui(8.5)).foregroundStyle(Theme.dim).lineLimit(1)
                }
            }
            content
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.panel, in: RoundedRectangle(cornerRadius: 6))
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.7))
    }
}

import AppKit
import SwiftUI

/// The commands the Library inspector and Review rail give a photograph.
/// Both surfaces draw `LibraryDetails`, so a command cannot drift between
/// them.
struct LibraryDetailsActions {
    let setRating: (Int) -> Void
    let setFlag: (LibraryFlag) -> Void
    let open: () -> Void
    let analyze: () -> Void
    let reveal: () -> Void
    let delete: () -> Void
    let pickBestDuplicate: () -> Void
}

/// Rating, flag, properties, cull verdicts and the actions for one
/// photograph. The header (name, folder, missing-file note) stays with the
/// surface because Review and the inspector arrange it differently.
struct LibraryDetails: View {
    let item: LibraryAsset
    let settings: CullSettings
    let isAnalyzing: Bool
    let canDelete: Bool
    let showsReviewHint: Bool
    let actions: LibraryDetailsActions

    init(item: LibraryAsset, settings: CullSettings, isAnalyzing: Bool, canDelete: Bool,
         showsReviewHint: Bool = false, actions: LibraryDetailsActions) {
        self.item = item
        self.settings = settings
        self.isAnalyzing = isAnalyzing
        self.canDelete = canDelete
        self.showsReviewHint = showsReviewHint
        self.actions = actions
    }

    var body: some View {
        ratingRow
        flagRow
        Divider().overlay(Theme.line)
        metadata
        if let analysis = item.analysis {
            Divider().overlay(Theme.line)
            cullResults(analysis)
        }
        Divider().overlay(Theme.line)
        actionButtons
        if showsReviewHint {
            Text("P pick · X reject · U unflag · 0–5 rate · ← → move · Return develop")
                .font(Theme.ui(8.5)).foregroundStyle(Theme.dim.opacity(0.8))
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 2)
        }
    }

    private var ratingRow: some View {
        HStack(spacing: 4) {
            Text("RATING").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            Spacer()
            ForEach(0 ... 5, id: \.self) { stars in
                Button {
                    actions.setRating(stars)
                } label: {
                    Image(systemName: stars == 0 ? "xmark" : stars <= item.rating ? "star.fill" : "star")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(stars == 0 ? Theme.dim : stars <= item.rating ? Theme.accent : Theme.track)
                }
                .buttonStyle(.plain)
                .help(stars == 0 ? "No Rating" : "\(stars) star\(stars == 1 ? "" : "s")")
            }
        }
    }

    private var flagRow: some View {
        HStack(spacing: 5) {
            Text("FLAG").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            Spacer()
            ForEach(LibraryFlag.allCases) { flag in
                Button {
                    actions.setFlag(flag)
                } label: {
                    Label(flag.title, systemImage: flag == .picked ? "flag.fill" : flag == .rejected ? "xmark" : "flag.slash")
                        .labelStyle(.titleAndIcon)
                        .font(Theme.ui(9.5, weight: .medium))
                        .padding(.horizontal, 7).padding(.vertical, 4)
                        .foregroundStyle(item.flag == flag ? Theme.paper : Theme.dim)
                        .background(item.flag == flag ? Theme.accent.opacity(0.18) : Theme.bg,
                                    in: RoundedRectangle(cornerRadius: 4))
                }
                .buttonStyle(.plain)
            }
        }
    }

    private var metadata: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("PROPERTIES").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
            infoRow("Folder", item.folderLabel)
            if let modified = item.file.modified {
                infoRow("Modified", modified.formatted(date: .abbreviated, time: .shortened))
            }
            if let size = item.file.size {
                infoRow("Size", ByteCountFormatter.string(fromByteCount: Int64(size), countStyle: .file))
            }
            if let analysis = item.analysis {
                if let width = analysis.pixelWidth, let height = analysis.pixelHeight {
                    infoRow("Pixels", "\(width) × \(height)")
                }
                if let camera = analysis.camera, !camera.isEmpty { infoRow("Camera", camera) }
                if let exposure = exposureText(analysis) { infoRow("Exposure", exposure) }
            }
        }
    }

    private func exposureText(_ analysis: CullAnalysis) -> String? {
        var parts: [String] = []
        if let shutter = analysis.shutterSpeed { parts.append("\(shutter)s") }
        if let aperture = analysis.aperture {
            parts.append("f/\(aperture.formatted(.number.precision(.fractionLength(1))))")
        }
        if let iso = analysis.iso { parts.append("ISO \(iso)") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    private func infoRow(_ title: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(title).font(Theme.ui(9.5)).foregroundStyle(Theme.dim).frame(width: 62, alignment: .leading)
            Text(value).font(Theme.ui(9.5)).foregroundStyle(Theme.label)
                .lineLimit(2).textSelection(.enabled)
            Spacer(minLength: 0)
        }
    }

    private func cullResults(_ analysis: CullAnalysis) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("CULL").font(Theme.text(8.5, weight: 700)).tracking(1.1).foregroundStyle(Theme.dim)
                Spacer()
                Text(cullBlurIntent(analysis.blur, analysis.subjectFocus).title)
                    .font(Theme.ui(9)).foregroundStyle(Theme.label)
            }
            verdict("Focus", analysis.subjectFocus?.verdict ?? "—",
                    bad: analysis.subjectFocus?.verdict == "BackFocus"
                        || cullIsBlurry(analysis.blur, analysis.subjectFocus, settings))
            verdict("Exposure", cullExposureVerdict(analysis.exposure, settings),
                    bad: cullHasExposureIssue(analysis.exposure, settings))
            if let eyes = analysis.closedEyes {
                verdict("Eyes", eyes.hasClosedEyes ? "Closed" : "Open", bad: eyes.hasClosedEyes)
            }
            if let blur = analysis.blur {
                infoRow("Sharpness", blur.laplacianVariance.formatted(.number.precision(.fractionLength(0))))
            }
            if let group = analysis.duplicateGroupID {
                HStack {
                    Label("Duplicate \(CullDuplicatePalette.label(group))", systemImage: "square.on.square")
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.label)
                    Spacer()
                    Button("Pick Best") { actions.pickBestDuplicate() }
                        .buttonStyle(LibraryTextButton())
                }
            }
            if let scene = analysis.sceneGroupID {
                infoRow("Scene", scene.replacingOccurrences(of: "scene-", with: ""))
            }
            if let faces = analysis.faces, !faces.isEmpty {
                infoRow("Faces", "\(faces.count)")
            }
        }
    }

    private func verdict(_ title: String, _ value: String, bad: Bool) -> some View {
        HStack(spacing: 7) {
            Circle().fill(bad ? Theme.warn : Theme.accent).frame(width: 5, height: 5)
            Text(title).font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
            Spacer()
            Text(value).font(Theme.ui(9.5, weight: .medium))
                .foregroundStyle(bad ? Theme.warn : Theme.label)
        }
    }

    private var actionButtons: some View {
        VStack(spacing: 6) {
            Button { actions.open() } label: {
                Text("Open in Develop")
                    .lineLimit(1)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(LibraryActionButton(kind: .primary, fill: true))
            .disabled(item.missing)
            HStack(spacing: 6) {
                Button("Analyze") { actions.analyze() }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
                    .disabled(item.missing || isAnalyzing)
                Button("Show in Finder") { actions.reveal() }
                    .buttonStyle(LibraryActionButton(kind: .secondary))
                    .disabled(item.missing)
            }
            Button("Move to Trash…") { actions.delete() }
                .buttonStyle(LibraryActionButton(kind: .danger))
                .disabled(item.missing || !canDelete)
        }
    }
}

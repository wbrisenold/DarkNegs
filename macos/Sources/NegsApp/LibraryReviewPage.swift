import AppKit
import SwiftUI

/// AfterFrame's review lightbox as a page: one photograph at full stage
/// size, its cull verdicts and marks beside it, the filtered set in the
/// filmstrip. The page owns presentation only; Library selection remains
/// the single source of which photograph shows.
struct LibraryReviewPage: View {
    let item: LibraryAsset
    let items: [LibraryAsset]
    let index: Int
    let displayScale: CGFloat
    let settings: CullSettings
    let isAnalyzing: Bool
    let canDelete: Bool
    @Binding var details: Bool
    @Binding var detailsPinned: Bool
    @Binding var detailsAutoCollapsed: Bool
    let focus: FocusState<Bool>.Binding
    let onBack: () -> Void
    let onStep: (Int) -> Void
    let onSelect: (URL) -> Void
    let onOpen: (URL) -> Void
    let detailsActions: LibraryDetailsActions

    var body: some View {
        VStack(spacing: 0) {
            header
            GeometryReader { geometry in
                let compact = geometry.size.width < 820
                ZStack(alignment: .trailing) {
                    HStack(spacing: 0) {
                        stage
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                        if details, !compact {
                            Rectangle().fill(Theme.line).frame(width: 1)
                            rail
                                .frame(width: 300)
                        }
                    }
                    if details, compact {
                        rail
                            .frame(width: min(320, max(240, geometry.size.width * 0.72)))
                            .background(Theme.panel)
                            .overlay(alignment: .leading) {
                                Rectangle().fill(Theme.line).frame(width: 1)
                            }
                            .shadow(color: .black.opacity(0.55), radius: 24, x: -10)
                            .transition(.move(edge: .trailing))
                    }
                }
                .animation(.easeOut(duration: 0.18), value: details)
                .onChange(of: geometry.size.width, initial: true) { _, width in
                    // First layout proposes 0; only a real narrow width
                    // collapses the rail.
                    guard width > 0 else { return }
                    if width < 820 {
                        if details, !detailsPinned {
                            details = false
                            detailsAutoCollapsed = true
                        }
                    } else if detailsAutoCollapsed {
                        details = true
                        detailsAutoCollapsed = false
                    }
                }
            }
            filmstrip
        }
        .background(Theme.bg)
    }

    private var header: some View {
        HStack(spacing: 9) {
            Button(action: onBack) {
                HStack(spacing: 5) {
                    Image(systemName: "chevron.left").font(.system(size: 9, weight: .semibold))
                    Text("Library").font(Theme.ui(10, weight: .medium))
                }
                .foregroundStyle(Theme.label)
                .padding(.horizontal, 8).frame(height: 28)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.line, lineWidth: 0.6))
            }
            .buttonStyle(.plain)
            .help("Back to the grid (Esc)")
            Rectangle().fill(Theme.line).frame(width: 1, height: 18)
            Text("REVIEW")
                .font(Theme.text(9, weight: 700)).tracking(1.4)
                .foregroundStyle(Theme.accent)
            Text(item.file.name)
                .font(Theme.ui(11, weight: .medium)).foregroundStyle(Theme.paper)
                .lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 6)
            Text("\(index + 1) / \(items.count)")
                .font(Theme.ui(10)).foregroundStyle(Theme.dim).monospacedDigit()
            Button {
                details.toggle()
                detailsPinned = true
                detailsAutoCollapsed = false
                focus.wrappedValue = true
            } label: {
                Image(systemName: details ? "info.circle.fill" : "info.circle")
                    .font(.system(size: 12, weight: .medium))
                    .frame(width: 28, height: 28)
                    .background(details ? Theme.card : .clear,
                                in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    .overlay(RoundedRectangle(cornerRadius: 6)
                        .stroke(details ? Theme.accent.opacity(0.4) : Theme.line.opacity(0.7), lineWidth: 0.6))
            }
            .buttonStyle(.plain)
            .foregroundStyle(details ? Theme.accent : Theme.label)
            .help(details ? "Hide details" : "Show details")
            Button {
                onOpen(item.url)
            } label: {
                Label("Develop", systemImage: "slider.horizontal.3")
                    .font(Theme.ui(10, weight: .medium))
                    .padding(.horizontal, 9).frame(height: 28)
                    .background(Theme.accent, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    .foregroundStyle(Theme.onAccent)
            }
            .buttonStyle(.plain)
            .disabled(item.missing)
            .help("Open in Develop (Return)")
        }
        .padding(.horizontal, 12)
        .frame(height: 46)
        .background(Theme.panel)
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.line).frame(height: 1) }
    }

    private var stage: some View {
        ZStack {
            Color.black
            ReviewPhoto(file: item.file, missing: item.missing, displayScale: displayScale)
                .id(item.url)
                .padding(.horizontal, 54)
                .padding(.vertical, 24)
            HStack {
                stepButton(-1, symbol: "chevron.left")
                Spacer(minLength: 8)
                stepButton(1, symbol: "chevron.right")
            }
            .padding(.horizontal, 14)
            VStack {
                Spacer(minLength: 0)
                HStack(alignment: .bottom, spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.file.name)
                            .font(Theme.ui(10.5, weight: .medium)).foregroundStyle(.white)
                            .lineLimit(1).truncationMode(.middle)
                        Text(libraryAssetTechnicalLine(item))
                            .font(Theme.ui(9)).foregroundStyle(.white.opacity(0.62))
                            .lineLimit(1)
                    }
                    Spacer(minLength: 6)
                    if item.flag != .none {
                        Label(item.flag.title, systemImage: item.flag == .picked ? "flag.fill" : "xmark")
                            .font(Theme.ui(9, weight: .medium))
                            .foregroundStyle(item.flag == .picked ? Theme.accent : Theme.warn)
                            .padding(.horizontal, 7).padding(.vertical, 3)
                            .background(.black.opacity(0.45), in: Capsule())
                    }
                }
                .padding(.horizontal, 18).padding(.bottom, 14).padding(.top, 34)
                .background(LinearGradient(colors: [.clear, .black.opacity(0.72)], startPoint: .top, endPoint: .bottom))
            }
        }
        .clipped()
        .contentShape(Rectangle())
        .onTapGesture { focus.wrappedValue = true }
    }

    private func stepButton(_ offset: Int, symbol: String) -> some View {
        Button {
            onStep(offset)
        } label: {
            Image(systemName: symbol)
                .font(.system(size: 12, weight: .semibold))
                .frame(width: 34, height: 34)
                .foregroundStyle(.white.opacity(0.86))
                .background(.black.opacity(0.42), in: Circle())
                .overlay(Circle().stroke(.white.opacity(0.18), lineWidth: 0.7))
        }
        .buttonStyle(.plain)
        .simultaneousGesture(TapGesture().onEnded { focus.wrappedValue = true })
        .help(offset < 0 ? "Previous (←)" : "Next (→)")
    }

    private var rail: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 15) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(item.file.name)
                        .font(Theme.ui(12.5, weight: .semibold)).foregroundStyle(Theme.paper)
                        .lineLimit(2).textSelection(.enabled)
                    Text(item.folderLabel)
                        .font(Theme.ui(9.5)).foregroundStyle(Theme.dim)
                        .lineLimit(1).truncationMode(.middle).textSelection(.enabled)
                    if item.missing {
                        Label("File not found", systemImage: "externaldrive.badge.exclamationmark")
                            .font(Theme.ui(9.5)).foregroundStyle(Theme.warn)
                    }
                    if let problem = item.problem {
                        Label(problem, systemImage: "exclamationmark.triangle")
                            .font(Theme.ui(9)).foregroundStyle(Theme.warn)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                LibraryDetails(item: item, settings: settings, isAnalyzing: isAnalyzing,
                               canDelete: canDelete, showsReviewHint: true, actions: detailsActions)
            }
            .padding(14)
        }
        .scrollIndicators(.hidden)
        .background(Theme.panel)
    }

    private var filmstrip: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal) {
                LazyHStack(spacing: 4) {
                    ForEach(items) { candidate in
                        Button {
                            onSelect(candidate.url)
                            focus.wrappedValue = true
                        } label: {
                            LibraryThumbnail(item: candidate, displayScale: displayScale,
                                             settings: settings, large: false)
                                .frame(width: 66, height: 46)
                                .clipShape(RoundedRectangle(cornerRadius: 3.5, style: .continuous))
                                .overlay {
                                    RoundedRectangle(cornerRadius: 3.5, style: .continuous)
                                        .strokeBorder(candidate.url == item.url ? Theme.paper : Theme.line.opacity(0.55),
                                                      lineWidth: candidate.url == item.url ? 1.6 : 0.7)
                                }
                                .opacity(candidate.flag == .rejected ? 0.48 : 1)
                        }
                        .buttonStyle(.plain)
                        .id(candidate.url)
                        .help(candidate.file.name)
                    }
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
            }
            .scrollIndicators(.hidden)
            .onChange(of: item.url) { _, url in
                withAnimation(.easeOut(duration: 0.16)) { proxy.scrollTo(url, anchor: .center) }
            }
            .onAppear {
                proxy.scrollTo(item.url, anchor: .center)
            }
        }
        .frame(height: 64)
        .background(Theme.panel)
        .overlay(alignment: .top) { Rectangle().fill(Theme.line).frame(height: 1) }
    }
}

struct ReviewPhoto: View {
    let file: PhotoFile
    let missing: Bool
    let displayScale: CGFloat
    @State private var image: CGImage?

    var body: some View {
        ZStack {
            Color.clear
            if missing {
                VStack(spacing: 7) {
                    Image(systemName: "externaldrive.badge.exclamationmark")
                        .font(.system(size: 28, weight: .light))
                    Text("File not found").font(Theme.ui(10))
                }
                .foregroundStyle(Theme.warn)
            } else if let image {
                Image(decorative: image, scale: displayScale)
                    .resizable()
                    .interpolation(.high)
                    .scaledToFit()
                    .shadow(color: .black.opacity(0.45), radius: 22, y: 8)
            } else {
                ProgressView().controlSize(.small).tint(Theme.dim)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: file) {
            image = nil
            guard !missing else { return }
            let task = Task.detached(priority: .userInitiated) {
                await PhotoThumbnails.shared.image(for: file, size: .review)
            }
            let result = await withTaskCancellationHandler { await task.value } onCancel: { task.cancel() }
            guard !Task.isCancelled else { return }
            image = result
        }
    }
}



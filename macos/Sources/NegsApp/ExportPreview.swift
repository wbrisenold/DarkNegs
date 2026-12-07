import AppKit
import QuartzCore
import SwiftUI

/// What the export card previews: the open photograph's developed pixels
/// with the crop, turn and film the exporter will use. Rendering goes through
/// `ThumbnailComposer`, the compositor behind the grid's edited thumbnails,
/// so the card and the exported file cannot disagree about geometry.
struct ExportPreviewSource {
    let image: CGImage
    /// The photograph's pixels, before crop and rotation.
    let size: CGSize
    let crop: CropSettings
    let rotation: Int
    let film: String
    let texture: CGImage?
    let strip: FilmStrip?
    /// The engine's data folder, for a 35mm strip when the card changes to it.
    let data: URL?

    /// The finished photograph at preview resolution, or nil if it can't be
    /// composed. `strip` is the 35mm strip the card loaded for the chosen
    /// style; other styles never use one.
    @MainActor func render(border: BorderSettings?, strip loadedStrip: FilmStrip? = nil) -> CGImage? {
        var strip: FilmStrip?
        if border?.style == .film35, let format = FilmFormat(crop.size(of: size)) {
            strip = loadedStrip ?? self.strip
            if strip?.format != format || strip?.film != film {
                strip = data.flatMap { FilmStrip.load(data: $0, film: film, format: format) }
            }
        }
        return ThumbnailComposer.compose(
            image,
            size: size,
            crop: crop,
            cut: false,
            rotation: rotation,
            border: border,
            texture: texture,
            strip: strip,
            longSide: 640,
            space: image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!
        )
    }
}

/// The export card's preview column: the same finished picture with its frame
/// and without, each cropped and sized as the file will be.
struct ExportPreviewPane: View {
    let source: ExportPreviewSource?
    let border: BorderSettings
    let canvas: SocialCanvasPreset
    let frameOn: Bool
    let sizedPixels: CGSize
    let strip: FilmStrip?
    let framedPixels: CGSize
    let plainPixels: CGSize

    @State private var framed: CGImage?
    @State private var plain: CGImage?

    private struct RenderKey: Equatable {
        var border: BorderSettings
        var frameOn: Bool
        var strip: FilmStrip?
    }

    private var key: RenderKey {
        RenderKey(border: border, frameOn: frameOn, strip: strip)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("PREVIEW")
                .font(Theme.text(9, weight: 700)).tracking(1.2)
                .foregroundStyle(Theme.dim)
            Group {
                if frameOn {
                    HStack(alignment: .top, spacing: 10) {
                        card("With frame", image: framed, pixels: framedPixels, tint: Theme.panel)
                        card("Without frame", image: plain, pixels: plainPixels, tint: Theme.film)
                    }
                } else {
                    card("As exported", image: plain, pixels: plainPixels, tint: Theme.film)
                }
            }
            Text(caption)
                .font(Theme.ui(10.5))
                .foregroundStyle(Theme.dim)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .task {
            plain = source?.render(border: nil)
        }
        .task(id: key) {
            guard frameOn else { framed = nil; return }
            // Coalesce slider drags: only the last setting renders.
            try? await Task.sleep(for: .milliseconds(50))
            guard !Task.isCancelled, let source else { return }
            framed = source.render(border: border, strip: strip)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Export preview")
    }

    private var caption: String {
        let crop = "Crop \(pixelText(sizedPixels))"
        if frameOn {
            return "\(crop). With frame \(pixelText(framedPixels)), without \(pixelText(plainPixels)). Frame settings apply to this export; the saved border is unchanged."
        }
        return "\(crop). \(pixelText(plainPixels)) as exported, with the photograph's saved border left out."
    }

    private func pixelText(_ size: CGSize) -> String {
        "\(Int(size.width.rounded())) × \(Int(size.height.rounded())) px"
    }

    private func card(_ title: String, image: CGImage?, pixels: CGSize, tint: Color) -> some View {
        VStack(spacing: 6) {
            ZStack {
                RoundedRectangle(cornerRadius: 6, style: .continuous).fill(tint)
                if let image {
                    PreviewStage(image: image, canvas: canvas)
                        .padding(8)
                } else {
                    VStack(spacing: 5) {
                        Image(systemName: source == nil ? "photo.badge.exclamationmark" : "hourglass")
                            .font(.system(size: 16, weight: .light))
                        Text(source == nil ? "No preview" : "Rendering…")
                            .font(Theme.ui(9.5))
                    }
                    .foregroundStyle(Theme.dim)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 6, style: .continuous).strokeBorder(Theme.cardLine, lineWidth: 0.8))
            .frame(height: 190)
            Text(title)
                .font(Theme.ui(10, weight: .medium))
                .foregroundStyle(Theme.label)
                .lineLimit(1)
            Text(pixelText(pixels))
                .font(Theme.ui(9)).foregroundStyle(Theme.dim).monospacedDigit()
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .combine)
    }
}

/// Lays a composed photograph on its posting canvas by the same fractions
/// the exporter's `SocialCanvasComposer` uses.
private struct PreviewStage: View {
    let image: CGImage
    let canvas: SocialCanvasPreset

    var body: some View {
        GeometryReader { proxy in
            let photo = CGSize(width: image.width, height: image.height)
            let canvasSize = canvas.canvasSize(for: photo)
            let rect = canvas.imageRect(for: photo)
            ZStack(alignment: .topLeading) {
                Rectangle().fill(canvas == .none ? Color.clear : Color.white)
                Image(decorative: image, scale: 1)
                    .resizable()
                    .frame(width: proxy.size.width * rect.width / canvasSize.width,
                           height: proxy.size.height * rect.height / canvasSize.height)
                    .offset(x: proxy.size.width * rect.minX / canvasSize.width,
                            y: proxy.size.height * rect.minY / canvasSize.height)
            }
        }
        .aspectRatio(aspect, contentMode: .fit)
    }

    private var aspect: CGFloat {
        let photo = CGSize(width: image.width, height: image.height)
        let size = canvas.canvasSize(for: photo)
        return size.width / max(size.height, 1)
    }
}

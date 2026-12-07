import AppKit
import ImageIO
import Testing
import UniformTypeIdentifiers
@testable import NegsApp

/// The frame geometry follows `PrintFramePlacement.layout` in Fotufilm's
/// engine: a 5%-of-short-side margin, the whole photograph fitted on the
/// canvas, and outward-rounded edges.
@Suite("Export canvases")
struct ExportCanvasTests {
    @Test func squarePostFitsAWholeLandscape() {
        let photo = CGSize(width: 4000, height: 3000)
        let canvas = SocialCanvasPreset.square.canvasSize(for: photo)
        #expect(canvas == CGSize(width: 4445, height: 4445))
        #expect(SocialCanvasPreset.square.imageRect(for: photo) ==
                CGRect(x: 223, y: 723, width: 4000, height: 3000))
    }

    @Test func portraitPostGrowsTheShortWay() {
        let photo = CGSize(width: 4000, height: 3000)
        let canvas = SocialCanvasPreset.portrait.canvasSize(for: photo)
        #expect(canvas == CGSize(width: 4445, height: 5556))
        #expect(SocialCanvasPreset.portrait.imageRect(for: photo) ==
                CGRect(x: 223, y: 1278, width: 4000, height: 3000))
    }

    @Test func storyPostUsesTheSameFivePercentMargin() {
        let photo = CGSize(width: 4000, height: 3000)
        let canvas = SocialCanvasPreset.story.canvasSize(for: photo)
        #expect(canvas == CGSize(width: 4445, height: 7902))
        #expect(SocialCanvasPreset.story.imageRect(for: photo) ==
                CGRect(x: 223, y: 2451, width: 4000, height: 3000))
    }

    @Test func coverIsTheWideScreenShape() {
        let photo = CGSize(width: 4000, height: 3000)
        let canvas = SocialCanvasPreset.cover.canvasSize(for: photo)
        #expect(canvas == CGSize(width: 5926, height: 3334))
        #expect(SocialCanvasPreset.cover.imageRect(for: photo) ==
                CGRect(x: 963, y: 167, width: 4000, height: 3000))
    }

    @Test func noneLeavesThePhotographAlone() {
        let photo = CGSize(width: 6000, height: 4000)
        #expect(SocialCanvasPreset.none.canvasSize(for: photo) == photo)
        #expect(SocialCanvasPreset.none.imageRect(for: photo) == CGRect(origin: .zero, size: photo))
    }

    @Test func cropAspectsIncludeThePostingShapes() {
        #expect(CropAspect.fourFive.ratio(photo: .zero) == 1.25)
        #expect(CropAspect.nineSixteen.ratio(photo: .zero) == 16.0 / 9)
        #expect(CropAspect.fourFive.turns)
        #expect(CropAspect.nineSixteen.turns)
    }

    @Test @MainActor func postingCropsStartPortrait() {
        let session = CropSession(start: EditState(), photo: CGSize(width: 6000, height: 4000), rotation: 0)
        session.choose(.fourFive)
        #expect(session.aspect == .fourFive)
        #expect(session.orientationPortrait)
        session.choose(.nineSixteen)
        #expect(session.orientationPortrait)
    }
}

@Suite("Export size choices")
struct ExportSizeChoiceTests {
    private let photo = CGSize(width: 6000, height: 4000)

    @Test func singleExportOffersFractionsAndFixedEdges() {
        let options = ExportSizeChoice.options(for: photo, batch: false)
        #expect(options.map(\.id) == ["full", "0.75", "0.5", "0.25", "3840", "2048", "1600"])
        #expect(options[2].pixels(for: photo) == CGSize(width: 3000, height: 2000))
        #expect(options[0].detail == "6000 × 4000")
        #expect(options[4].detail == "3840 × 2560")
    }

    @Test func batchExportShowsPercentages() {
        let options = ExportSizeChoice.options(for: photo, batch: true)
        #expect(options.map(\.id) == ["full", "0.75", "0.5", "0.25", "3840", "2048", "1600"])
        #expect(options[2].detail == "50%")
    }

    @Test func smallPicturesDoNotOfferUpscaling() {
        let options = ExportSizeChoice.options(for: CGSize(width: 1000, height: 800), batch: false)
        #expect(options.map(\.id) == ["full", "0.75"])
        #expect(ExportSizeChoice.choice(id: "0.25", in: options).id == "full")
    }

    @Test func batchSizesDoNotNeedOneKnownDimensions() {
        let options = ExportSizeChoice.options(for: .zero, batch: true)
        #expect(options.map(\.id) == ["full", "0.75", "0.5", "0.25", "3840", "2048", "1600"])
        #expect(ExportSizeChoice.choice(id: "3840", in: options).size(for: .zero) ==
                ExportSize(edge: .long, pixels: 3840))
    }

    @Test func chosenSizeReachesTheExporter() {
        let options = ExportSizeChoice.options(for: photo, batch: false)
        let choice = ExportSizeChoice.choice(id: "0.5", in: options)
        #expect(choice.size(for: photo) == ExportSize(edge: .long, pixels: 3000))
        #expect(choice.size(for: photo).arguments == ["--long-edge", "3000"])
    }

    @Test func preferencesRoundTrip() throws {
        var value = ExportPreferences()
        value.format = OutputFormat.tiff.rawValue
        value.sizeID = "0.5"
        value.quality = 80
        value.metadata = SaveSettings.MetadataChoice.preserve.rawValue
        value.canvas = SocialCanvasPreset.story.rawValue
        let decoded = try JSONDecoder().decode(
            ExportPreferences.self,
            from: JSONEncoder().encode(value)
        )
        #expect(decoded == value)
        #expect(decoded.outputFormat == .tiff)
        #expect(decoded.metadataChoice == .preserve)
        #expect(decoded.socialCanvas == .story)
        #expect(decoded.saveSettings.bitDepth == 16)
    }

    @Test func socialCanvasIsMeasuredAfterTheSize() {
        let options = ExportSizeChoice.options(for: photo, batch: false)
        let half = ExportSizeChoice.choice(id: "0.5", in: options)
        let sized = half.pixels(for: photo)
        #expect(sized == CGSize(width: 3000, height: 2000))
        #expect(SocialCanvasPreset.square.canvasSize(for: sized) == CGSize(width: 3334, height: 3334))
    }
}

@Suite("Social canvas compositor")
struct SocialCanvasCompositorTests {
    @Test func writesWhiteMarginsAndKeepsTheCenter() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-export-canvas-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = directory.appendingPathComponent("source.png")
        let destination = directory.appendingPathComponent("canvas.png")

        let image = try #require(redImage())
        let write = try #require(CGImageDestinationCreateWithURL(
            source as CFURL, UTType.png.identifier as CFString, 1, nil
        ))
        CGImageDestinationAddImage(write, image, nil)
        #expect(CGImageDestinationFinalize(write))

        try SocialCanvasComposer.compose(source: source, destination: destination,
                                         preset: .square, jpegQuality: 95)
        let read = try #require(CGImageSourceCreateWithURL(destination as CFURL, nil))
        let canvas = try #require(CGImageSourceCreateImageAtIndex(read, 0, nil))
        #expect(canvas.width == 3)
        #expect(canvas.height == 3)
        let pixels = try #require(rgbaPixels(of: canvas))
        for (x, y) in [(0, 0), (2, 0), (0, 2), (2, 2)] {
            let offset = (y * canvas.width + x) * 4
            #expect(pixels[offset] > 240)
            #expect(pixels[offset + 1] > 240)
            #expect(pixels[offset + 2] > 240)
        }
        let center = (1 * canvas.width + 1) * 4
        #expect(pixels[center] > 200)
        #expect(pixels[center + 1] < 40)
        #expect(pixels[center + 2] < 40)
    }

    private func redImage() -> CGImage? {
        let bytes: [UInt8] = [
            255, 0, 0, 255,
            255, 0, 0, 255,
        ]
        guard let provider = CGDataProvider(data: Data(bytes) as CFData) else { return nil }
        return CGImage(width: 2, height: 1, bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: 8, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                       provider: provider, decode: nil, shouldInterpolate: false,
                       intent: .defaultIntent)
    }

    private func rgbaPixels(of image: CGImage) -> [UInt8]? {
        var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
        guard let context = CGContext(data: &bytes, width: image.width, height: image.height,
                                      bitsPerComponent: 8, bytesPerRow: image.width * 4,
                                      space: CGColorSpaceCreateDeviceRGB(),
                                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
            return nil
        }
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return bytes
    }
}

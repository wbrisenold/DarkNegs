import AppKit
import CoreGraphics
import Foundation
import ImageIO
import Vision

// OpenPhotoCull's per-frame pipeline with DarkNeg's decode and the native
// helper doing the pixel maths. Vision stays here so the helper needs no
// Objective-C bridge; the requests, crops and eye formula match upstream
// `pipeline/closed_eyes.rs`, `pipeline/saliency.rs` and `pipeline/face_grouping.rs`.

/// One face's embedding, aligned with the analysis `faces` array.
struct CullEmbedding: Sendable {
    var url: URL
    var faceIndex: Int
    var values: [Float]
}

struct CullFrameResult: Sendable {
    var url: URL
    /// nil when decoding or the helper failed. Nothing is stored for it, so
    /// the next run retries the frame instead of treating it as done.
    var analysis: CullAnalysis?
    var embeddings: [CullEmbedding]
}

private struct CullEXIF {
    var aperture: Double?
    var focalLength: Double?
    var shutter: String?
    var iso: Int?
    var camera: String?
    var lens: String?
    var timestamp: Int64?
    var captureDay: String?
    var width: Int?
    var height: Int?
}

enum CullFrameAnalyzer {
    static let analysisPixelSize = 1024
    private static let faceThumbnailSize = 120
    /// 1024 px is what upstream detects on; saliency runs smaller.
    private static let facePad = 0.05
    private static let thumbPad = 0.20

    /// Decode and Vision in a detached task, then the helper request.
    static func analyzeAsync(file: PhotoFile, engine: EngineClient, faceDirectory: URL) async -> CullFrameResult {
        let url = file.url
        let decoded = await Task.detached(priority: .utility) { () -> DecodedFrame? in
            autoreleasepool {
                guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
                      let image = decode(source, maxPixel: analysisPixelSize)
                else { return nil }
                let exif = readEXIF(source, file: file)
                // Upstream only has a JPEG payload for Vision; RAW, HEIC and
                // other formats get the pixel metrics but no faces/saliency.
                let visionEnabled = ["jpg", "jpeg"].contains(url.pathExtension.lowercased())
                let faces = visionEnabled ? detectFaces(image) : []
                let boxes = (faces ?? []).compactMap(\.boundingBox)
                // Upstream runs saliency on a 512 px thumbnail, not the
                // 1024 px analysis frame.
                let saliency = visionEnabled && boxes.isEmpty
                    ? detectSaliency(saliencyImage(image)) : []
                let cacheID = stableKey("\(url.path)|\(file.modified?.timeIntervalSince1970 ?? 0)")
                let faceInfos = visionEnabled
                    ? extractFaces(image, boxes: boxes, cacheID: cacheID, directory: faceDirectory) : []
                let embeddings = visionEnabled ? boxes.indices.compactMap { index -> CullEmbedding? in
                    guard let values = featurePrint(image, box: boxes[index]), !values.isEmpty else { return nil }
                    return CullEmbedding(url: url, faceIndex: index, values: values)
                } : []
                guard let packed = packRGB(image),
                      let temp = write(packed.data, to: FileManager.default.temporaryDirectory)
                else { return nil }
                return DecodedFrame(exif: exif, visionEnabled: visionEnabled, faces: faces, faceInfos: faceInfos,
                                    embeddings: embeddings, packed: packed, temp: temp,
                                    saliency: saliency)
            }
        }.value

        guard let decoded else {
            return CullFrameResult(url: url, analysis: nil, embeddings: [])
        }
        defer { try? FileManager.default.removeItem(at: decoded.temp) }

        let command = analyzeCommand(packed: decoded.packed, exif: decoded.exif,
                                     faceBoxes: (decoded.faces ?? []).compactMap(\.boundingBox),
                                     saliencyBoxes: decoded.saliency, path: decoded.temp)
        var analysis = CullAnalysis()
        do {
            let (_, reply) = try await engine.request(command)
            if let data = try? JSONEncoder().encode(reply),
               let measured = try? JSONDecoder().decode(CullAnalysis.self, from: data)
            {
                analysis = measured
            }
        } catch {
            return CullFrameResult(url: url, analysis: nil, embeddings: decoded.embeddings)
        }
        guard !analysis.isEmpty else {
            return CullFrameResult(url: url, analysis: nil, embeddings: decoded.embeddings)
        }
        analysis.captureTimestamp = decoded.exif.timestamp
        analysis.captureDay = decoded.exif.captureDay
        analysis.pixelWidth = decoded.exif.width
        analysis.pixelHeight = decoded.exif.height
        analysis.camera = decoded.exif.camera
        analysis.lens = decoded.exif.lens
        analysis.iso = decoded.exif.iso
        analysis.aperture = decoded.exif.aperture
        analysis.shutterSpeed = decoded.exif.shutter
        analysis.focalLengthMM = decoded.exif.focalLength
        analysis.faces = decoded.faceInfos.isEmpty ? nil : decoded.faceInfos
        analysis.closedEyes = decoded.visionEnabled ? decoded.faces.map { faces in
            CullClosedEyes(faceCount: faces.count, faces: faces,
                           hasClosedEyes: faces.contains(where: \.eyesClosed))
        } : nil
        return CullFrameResult(url: url, analysis: analysis, embeddings: decoded.embeddings)
    }

    /// Warms the three Vision models once, as upstream does before a scan.
    static func warmUp() async {
        await Task.detached(priority: .utility) {
            guard let image = tinyImage() else { return }
            let handler = VNImageRequestHandler(cgImage: image, options: [:])
            let faces = VNDetectFaceLandmarksRequest()
            try? handler.perform([faces])
            let saliency = VNGenerateObjectnessBasedSaliencyImageRequest()
            try? handler.perform([saliency])
            let print = VNGenerateImageFeaturePrintRequest()
            try? VNImageRequestHandler(cgImage: image, options: [:]).perform([print])
        }.value
    }

    // MARK: Decode and EXIF

    private struct Packed {
        var data: Data
        var width: UInt32
        var height: UInt32
    }


    private struct DecodedFrame {
        var exif: CullEXIF
        var visionEnabled: Bool
        var faces: [CullFaceEye]?
        var faceInfos: [CullFace]
        var embeddings: [CullEmbedding]
        var packed: Packed
        var temp: URL
        var saliency: [[Double]]
    }

    private static func decode(_ source: CGImageSource, maxPixel: Int) -> CGImage? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixel,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
        ]
        if let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) {
            return image
        }
        // Some RAW files have no embedded thumbnail ImageIO can make: decode
        // the full frame once and let the analysis run at its own size.
        // The plan's fixed analysis frame applies even when Image I/O cannot
        // build its thumbnail: never measure a full sensor image.
        guard let full = CGImageSourceCreateImageAtIndex(
            source, 0, [kCGImageSourceShouldCacheImmediately: true] as CFDictionary
        ) else { return nil }
        guard max(full.width, full.height) > maxPixel else { return full }
        return resize(full, to: maxPixel)
    }

    private static func readEXIF(_ source: CGImageSource, file: PhotoFile) -> CullEXIF {
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        let exif = properties?[kCGImagePropertyExifDictionary] as? [CFString: Any]
        func number(_ key: CFString) -> Double? {
            (exif?[key] as? NSNumber)?.doubleValue
        }
        let iso = (exif?[kCGImagePropertyExifISOSpeedRatings] as? [NSNumber])?.first?.intValue
        let make = properties?[kCGImagePropertyTIFFDictionary]
            .flatMap { ($0 as? [CFString: Any])?[kCGImagePropertyTIFFMake] as? String }
        let model = properties?[kCGImagePropertyTIFFDictionary]
            .flatMap { ($0 as? [CFString: Any])?[kCGImagePropertyTIFFModel] as? String }
        let lens = exif?[kCGImagePropertyExifLensModel] as? String
            ?? (properties?[kCGImagePropertyExifAuxDictionary]
                .flatMap { ($0 as? [CFString: Any])?[kCGImagePropertyExifAuxLensModel] as? String })
        var timestamp: Int64?
        var captureDay: String?
        if let text = exif?[kCGImagePropertyExifDateTimeOriginal] as? String {
            let formatter = DateFormatter()
            formatter.locale = Locale(identifier: "en_US_POSIX")
            // Upstream parses EXIF's naive timestamp as UTC; grouping windows
            // must not shift with this Mac's time zone.
            formatter.timeZone = TimeZone(secondsFromGMT: 0)
            let cleaned = text.trimmingCharacters(in: CharacterSet(charactersIn: "\""))
            for format in ["yyyy:MM:dd HH:mm:ss", "yyyy-MM-dd HH:mm:ss"] {
                formatter.dateFormat = format
                if let date = formatter.date(from: cleaned) {
                    timestamp = Int64(date.timeIntervalSince1970)
                    captureDay = cleaned.split(separator: " ").first.map {
                        $0.replacingOccurrences(of: ":", with: "-")
                    }
                    break
                }
            }
        }
        if timestamp == nil, let modified = file.modified {
            timestamp = Int64(modified.timeIntervalSince1970)
            let parts = Calendar.current.dateComponents([.year, .month, .day], from: modified)
            if let year = parts.year, let month = parts.month, let day = parts.day {
                captureDay = String(format: "%04d-%02d-%02d", year, month, day)
            }
        }
        // The analysis compares shape as shown. EXIF stores the sensor frame,
        // so orientations 5–8 turn it a quarter to show it upright.
        let orientation = (properties?[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
        let turned = (5 ... 8).contains(orientation)
        let pixelWidth = (properties?[kCGImagePropertyPixelWidth] as? NSNumber)?.intValue
        let pixelHeight = (properties?[kCGImagePropertyPixelHeight] as? NSNumber)?.intValue
        return CullEXIF(
            aperture: number(kCGImagePropertyExifFNumber),
            focalLength: number(kCGImagePropertyExifFocalLength),
            shutter: number(kCGImagePropertyExifExposureTime).map(shutterText),
            iso: iso,
            camera: cameraName(make: make, model: model),
            lens: lens,
            timestamp: timestamp,
            captureDay: captureDay,
            width: turned ? pixelHeight : pixelWidth,
            height: turned ? pixelWidth : pixelHeight
        )
    }

    /// Drop repeated brand word so `Canon Canon EOS R5` reads once.
    private static func cameraName(make: String?, model: String?) -> String {
        let make = make?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let model = model?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        guard !make.isEmpty else { return model }
        guard !model.isEmpty else { return make }
        let brand = make.split(separator: " ").first.map(String.init) ?? make
        if model.lowercased().hasPrefix(brand.lowercased()) { return model }
        return "\(make) \(model)"
    }

    /// `0.008` reads as `1/125`; a whole second or more as `2`.
    private static func shutterText(_ seconds: Double) -> String {
        guard seconds > 0 else { return "0" }
        if seconds >= 1 {
            return seconds.rounded() == seconds ? "\(Int(seconds))" : String(format: "%.1f", seconds)
        }
        return "1/\(Int((1 / seconds).rounded()))"
    }

    // MARK: Vision

    private static func detectFaces(_ image: CGImage) -> [CullFaceEye]? {
        let request = VNDetectFaceLandmarksRequest()
        do {
            try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
        } catch { return nil }
        return (request.results ?? []).map { face in
            let left = eyeOpenness(face.landmarks?.leftEye)
            let right = eyeOpenness(face.landmarks?.rightEye)
            let box = face.boundingBox
            return CullFaceEye(leftEyeOpen: left, rightEyeOpen: right,
                               eyesClosed: left < 0.3 || right < 0.3,
                               boundingBox: [box.origin.x, box.origin.y, box.width, box.height])
        }
    }

    /// Upstream's eye aspect ratio: height over width, then the same ramp.
    private static func eyeOpenness(_ region: VNFaceLandmarkRegion2D?) -> Double {
        guard let region, region.pointCount >= 4 else { return 1 }
        let points = region.normalizedPoints
        var minX = Double.greatestFiniteMagnitude
        var maxX = -Double.greatestFiniteMagnitude
        var minY = Double.greatestFiniteMagnitude
        var maxY = -Double.greatestFiniteMagnitude
        for point in points {
            minX = min(minX, point.x); maxX = max(maxX, point.x)
            minY = min(minY, point.y); maxY = max(maxY, point.y)
        }
        let width = maxX - minX
        guard width >= 0.001 else { return 1 }
        let aspect = (maxY - minY) / width
        return min(max((aspect - 0.05) / 0.30, 0), 1)
    }

    private static func saliencyImage(_ image: CGImage) -> CGImage {
        let maxPixel = 512
        let longest = max(image.width, image.height)
        guard longest > maxPixel else { return image }
        let scale = Double(maxPixel) / Double(longest)
        let width = max(1, Int(Double(image.width) * scale))
        let height = max(1, Int(Double(image.height) * scale))
        guard let context = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8,
            bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else { return image }
        context.interpolationQuality = .medium
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage() ?? image
    }

    private static func detectSaliency(_ image: CGImage) -> [[Double]] {
        let request = VNGenerateObjectnessBasedSaliencyImageRequest()
        do {
            try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
        } catch { return [] }
        let objects = request.results?.first?.salientObjects ?? []
        return objects.compactMap { object in
            let box = object.boundingBox
            guard box.width > 0, box.height > 0 else { return nil }
            return [box.origin.x, box.origin.y, box.width, box.height]
        }
    }

    private static func extractFaces(_ image: CGImage, boxes: [[Double]], cacheID: String, directory: URL) -> [CullFace] {
        guard !boxes.isEmpty else { return [] }
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return boxes.enumerated().map { index, box in
            let wide = pixelRect(box, padding: thumbPad, image: image)
            let path = directory.appendingPathComponent("\(cacheID)_face_\(index).jpg")
            if !FileManager.default.fileExists(atPath: path.path),
               let crop = image.cropping(to: wide),
               let thumbnail = resize(crop, to: faceThumbnailSize),
               let data = jpeg(thumbnail)
            {
                try? data.write(to: path)
            }
            return CullFace(faceIndex: index, boundingBox: box, personID: nil,
                            faceThumbnailPath: FileManager.default.fileExists(atPath: path.path) ? path.path : nil)
        }
    }

    private static func featurePrint(_ image: CGImage, box: [Double]) -> [Float]? {
        let rect = pixelRect(box, padding: facePad, image: image)
        guard let crop = image.cropping(to: rect) else { return nil }
        let request = VNGenerateImageFeaturePrintRequest()
        do {
            try VNImageRequestHandler(cgImage: crop, options: [:]).perform([request])
        } catch { return nil }
        guard let observation = request.results?.first else { return nil }
        let data = observation.data
        let count = data.count / MemoryLayout<Float>.size
        guard count > 0 else { return nil }
        return data.withUnsafeBytes { bytes in
            Array(bytes.bindMemory(to: Float.self).prefix(count))
        }
    }

    /// Vision's bottom-left normalized box to CGImage's top-left pixels.
    private static func pixelRect(_ box: [Double], padding: Double, image: CGImage) -> CGRect {
        let width = Double(image.width)
        let height = Double(image.height)
        let pad = padding * box[2]
        let padY = padding * box[3]
        let nx = max(0, box[0] - pad)
        let ny = max(0, 1 - box[1] - box[3] - padY)
        let nw = min(box[2] * (1 + 2 * padding), 1 - nx)
        let nh = min(box[3] * (1 + 2 * padding), 1 - ny)
        // Match upstream's truncating pixel crop, not CGRect.integral.
        let x = Int(nx * width)
        let y = Int(ny * height)
        let w = max(1, min(Int(nw * width), image.width - x))
        let h = max(1, min(Int(nh * height), image.height - y))
        return CGRect(x: CGFloat(x), y: CGFloat(y), width: CGFloat(w), height: CGFloat(h))
    }

    private static func resize(_ image: CGImage, to side: Int) -> CGImage? {
        let scale = min(Double(side) / Double(image.width), Double(side) / Double(image.height))
        let width = max(1, Int((Double(image.width) * scale).rounded()))
        let height = max(1, Int((Double(image.height) * scale).rounded()))
        guard let context = CGContext(
            data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else { return nil }
        context.interpolationQuality = .medium
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        return context.makeImage()
    }

    private static func jpeg(_ image: CGImage) -> Data? {
        NSBitmapImageRep(cgImage: image).representation(using: .jpeg, properties: [.compressionFactor: 0.75])
    }

    // MARK: Packing and the native command

    private static func packRGB(_ image: CGImage) -> Packed? {
        let width = image.width
        let height = image.height
        guard width > 0, height > 0 else { return nil }
        let bytesPerRow = width * 4
        var rgba = Data(count: bytesPerRow * height)
        let created = rgba.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: bytesPerRow, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue
            ) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard created else { return nil }
        var rgb = Data(count: width * height * 3)
        rgba.withUnsafeBytes { source in
            rgb.withUnsafeMutableBytes { target in
                guard let s = source.bindMemory(to: UInt8.self).baseAddress,
                      let t = target.bindMemory(to: UInt8.self).baseAddress
                else { return }
                for i in 0..<(width * height) {
                    t[i * 3] = s[i * 4]
                    t[i * 3 + 1] = s[i * 4 + 1]
                    t[i * 3 + 2] = s[i * 4 + 2]
                }
            }
        }
        return Packed(data: rgb, width: UInt32(width), height: UInt32(height))
    }

    private static func write(_ data: Data, to directory: URL) -> URL? {
        let url = directory.appendingPathComponent("cull-\(UUID().uuidString).rgb")
        do {
            try data.write(to: url, options: .atomic)
            return url
        } catch { return nil }
    }

    private static func analyzeCommand(
        packed: Packed, exif: CullEXIF, faceBoxes: [[Double]],
        saliencyBoxes: [[Double]], path: URL
    ) -> [String: JSONValue] {
        var exifValue: [String: JSONValue] = [:]
        if let aperture = exif.aperture { exifValue["aperture"] = .number(aperture) }
        if let focal = exif.focalLength { exifValue["focal_length_mm"] = .number(focal) }
        if let shutter = exif.shutter { exifValue["shutter_speed"] = .string(shutter) }
        func boxes(_ values: [[Double]]) -> JSONValue {
            .array(values.map { box in .array(box.map { .number($0) }) })
        }
        return [
            "command": .string("cull_analyze"),
            "image": .string(path.path),
            "width": .number(Double(packed.width)),
            "height": .number(Double(packed.height)),
            "exif": .object(exifValue),
            "face_boxes": boxes(faceBoxes),
            "saliency_boxes": boxes(saliencyBoxes),
        ]
    }

    private static func tinyImage() -> CGImage? {
        guard let context = CGContext(
            data: nil, width: 8, height: 8, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
        ) else { return nil }
        context.setFillColor(CGColor(gray: 0.5, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: 8, height: 8))
        return context.makeImage()
    }

    /// Stable across launches and independent of Swift's randomized hashing.
    private static func stableKey(_ text: String) -> String {
        var hash: UInt64 = 14_695_981_039_346_656_037
        for byte in text.utf8 {
            hash ^= UInt64(byte)
            hash &*= 1_099_511_628_211
        }
        return String(hash, radix: 16)
    }
}

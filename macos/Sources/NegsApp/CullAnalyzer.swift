import AppKit
import ImageIO
import Vision

/// Why a frame could not be scored. The reason reaches the user; a fabricated
/// one hides the real failure.
enum CullFailure: Error, Sendable {
    case unreadable
    case vision(String)
    case engine(String)

    var reason: String {
        switch self {
        case .unreadable:
            return "Could not decode this image for culling; review it manually."
        case let .vision(detail):
            return "Vision could not analyze this image: \(detail)"
        case let .engine(detail):
            return "The image engine could not score this image: \(detail)"
        }
    }
}

/// A private, on-device culling pass. Vision supplies face/eye and aesthetic
/// inference; sharpness and subject placement remain explicitly labeled
/// image-analysis heuristics rather than opaque model claims. The blended score
/// is a ranking aid, not a calibrated probability or a model trained on a
/// photographer's personal keep/reject decisions.
enum CullAnalyzer {
    private struct ExposureMetrics {
        let score: Int
        let faceScore: Int?
        let clippedHighlightsPercent: Double
        let crushedShadowsPercent: Double
        let medianLuma: Int
    }

    /// Everything the analysis thumbnail yields before Facet scores it.
    private struct Prepared: @unchecked Sendable {
        let source: CGImageSource
        let image: CGImage
        let faces: [VNFaceObservation]
        let eyesOpen: Bool?
        let frameSharpness: Int
        let faceSharpness: Int?
        let faceQuality: Int?
        let exposure: ExposureMetrics
        let composition: Int?
        let fingerprint: Data?
        let aesthetic: (score: Int, utility: Bool)?
    }

    /// Vision blocks its caller, and enough blocked threads deadlock Swift's
    /// cooperative pool. Count on a plain concurrent queue, two frames at once.
    private static let queue = DispatchQueue(label: "dev.negs.cull", qos: .utility, attributes: .concurrent)
    private static let gate = DispatchSemaphore(value: 2)

    /// `library` is the catalog this frame belongs to, so the helper can score
    /// it against that library's own aesthetic distribution rather than the
    /// reference one.
    static func analyze(_ url: URL, engine: EngineClient?, library: String) async -> Result<CullAnalysis, CullFailure> {
        let measured: Result<Prepared, CullFailure> = await withCheckedContinuation { continuation in
            queue.async {
                gate.wait()
                defer { gate.signal() }
                continuation.resume(returning: measure(url))
            }
        }
        let prepared: Prepared
        switch measured {
        case let .success(value): prepared = value
        case let .failure(failure): return .failure(failure)
        }
        do {
            let facet = try await facetScore(prepared.image, source: prepared.source, engine: engine,
                                             library: library,
                                             faces: prepared.faces, eyesOpen: prepared.eyesOpen,
                                             faceSharpness: prepared.faceSharpness,
                                             faceQuality: prepared.faceQuality,
                                             composition: prepared.composition,
                                             aesthetic: prepared.aesthetic?.score)
            // The archive leaves the catalog here, once: one cache file per
            // photo, referenced by key.
            let fingerprintKey = prepared.fingerprint.flatMap {
                CullFingerprintStore.shared.store($0, for: url)
            }
            return .success(analysis(prepared, facet: facet, fingerprintKey: fingerprintKey))
        } catch let failure as CullFailure {
            return .failure(failure)
        } catch {
            return .failure(.engine(error.localizedDescription))
        }
    }

    /// Decode and measure on the cull queue. No engine calls here.
    private static func measure(_ url: URL) -> Result<Prepared, CullFailure> {
        guard let source = CGImageSourceCreateWithURL(url as CFURL, [kCGImageSourceShouldCache: false] as CFDictionary) else {
            return .failure(.unreadable)
        }
        let raw = EditorModel.rawExtensions.contains(url.pathExtension.lowercased())
        var options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: 1024,
            kCGImageSourceShouldCacheImmediately: true,
        ]
        if !raw {
            options[kCGImageSourceCreateThumbnailFromImageAlways] = true
        }
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else {
            return .failure(.unreadable)
        }

        let faceRequest = VNDetectFaceLandmarksRequest()
        let saliencyRequest = VNGenerateAttentionBasedSaliencyImageRequest()
        let fingerprintRequest = VNGenerateImageFeaturePrintRequest()
        fingerprintRequest.revision = VNGenerateImageFeaturePrintRequestRevision2
        fingerprintRequest.imageCropAndScaleOption = .scaleFit
        let handler = VNImageRequestHandler(cgImage: image, options: [:])
        do {
            // One perform for all three whole-frame requests.
            try handler.perform([faceRequest, saliencyRequest, fingerprintRequest])
        } catch {
            return .failure(.vision(error.localizedDescription))
        }

        let faces = faceRequest.results ?? []
        let eyesOpen = eyeState(faces)
        let sharpness = sharpnessMetrics(image, faces: faces)
        let faceCaptureRequest = VNDetectFaceCaptureQualityRequest()
        faceCaptureRequest.inputFaceObservations = faces
        let faceCaptureQuality: Int? = {
            guard !faces.isEmpty else { return nil }
            do {
                try handler.perform([faceCaptureRequest])
                return representativeFaceValue(faceCaptureRequest.results ?? []) {
                    guard let quality = $0.faceCaptureQuality else { return nil }
                    return Int((Double(quality) * 100).rounded())
                }
            } catch { return nil }
        }()
        let composition = compositionScore(saliencyRequest.results?.first)
        let fingerprint = fingerprintRequest.results?.first.flatMap { observation in
            try? NSKeyedArchiver.archivedData(withRootObject: observation, requiringSecureCoding: true)
        }
        let aesthetic = aestheticScore(image)

        return .success(Prepared(source: source, image: image, faces: faces, eyesOpen: eyesOpen,
                                 frameSharpness: sharpness.frame, faceSharpness: sharpness.face,
                                 faceQuality: faceCaptureQuality, exposure: sharpness.exposure,
                                 composition: composition, fingerprint: fingerprint,
                                 aesthetic: aesthetic))
    }

    /// Facet's score is in; explain it in the same terms the UI shows.
    private static func analysis(_ prepared: Prepared, facet: FacetScore,
                                 fingerprintKey: String?) -> CullAnalysis {
        let aesthetic = prepared.aesthetic
        let exposure = prepared.exposure
        let sharpness = (frame: prepared.frameSharpness, face: prepared.faceSharpness)
        let faceCaptureQuality = prepared.faceQuality
        let faces = prepared.faces
        let eyesOpen = prepared.eyesOpen
        let composition = prepared.composition
        var reasons: [String] = []
        if let aesthetic {
            if aesthetic.score >= 72 {
                reasons.append("Vision aesthetic model found a strong image")
            } else if aesthetic.score < 42 {
                reasons.append("Vision aesthetic model rated the image low")
            } else {
                reasons.append("Vision aesthetic model rated the image as mid-range")
            }
            if aesthetic.utility {
                reasons.append("Vision marked this as a utility image, not a memorable frame")
            }
        } else {
            reasons.append("Aesthetic AI requires macOS 15 or later; score uses available local signals")
        }
        if sharpness.frame < 30 {
            reasons.append("Low whole-frame edge detail suggests softness or motion blur")
        } else if sharpness.frame >= 70 {
            reasons.append("Strong whole-frame edge detail")
        }
        if let faceSharpness = sharpness.face {
            if faceSharpness < 25 {
                reasons.append("Primary face detail is very soft; this frame should not rank as a keeper")
            } else if faceSharpness < 40 {
                reasons.append("Primary face is soft; a strong background cannot compensate for missed focus")
            } else if faceSharpness < 55 {
                reasons.append("Primary face detail is borderline; review focus at full size")
            } else if faceSharpness >= 70 {
                reasons.append("Primary face has crisp edge detail")
            }
        }
        if let faceCaptureQuality {
            if faceCaptureQuality < 35 {
                reasons.append("Vision found low face capture quality; check focus, lighting and pose")
            } else if faceCaptureQuality >= 72 {
                reasons.append("Vision found a clear, well-captured face")
            }
        }
        if exposure.clippedHighlightsPercent >= 1 {
            reasons.append(String(format: "%.1f%% of pixels are at highlight clipping", exposure.clippedHighlightsPercent))
        }
        if exposure.crushedShadowsPercent >= 1 {
            reasons.append(String(format: "%.1f%% of pixels are crushed into black", exposure.crushedShadowsPercent))
        }
        if exposure.score < 45 {
            reasons.append("Overall tonal placement is far from the usable exposure range")
        }
        if let faceExposure = exposure.faceScore, faceExposure < 45 {
            reasons.append("Primary face exposure is low or clipped")
        }
        if let composition {
            if composition >= 70 {
                reasons.append("Salient subject placement balances well with the frame")
            } else if composition < 40 {
                reasons.append("Salient subject sits close to an edge; check framing")
            }
        }
        if let eyesOpen {
            reasons.append(eyesOpen ? "Detected eyes appear open" : "Face landmarks suggest closed eyes")
        } else if faces.isEmpty {
            reasons.append("No face detected; eye state does not apply")
        } else {
            reasons.append("Could not confidently determine eye state")
        }

        return CullAnalysis(score: Int((facet.score * 10).rounded()), facetCategory: facet.category,
                            sharpness: sharpness.frame, faceSharpness: sharpness.face,
                            faceCaptureQuality: faceCaptureQuality, faceExposure: exposure.faceScore,
                            exposure: exposure.score, clippedHighlightsPercent: exposure.clippedHighlightsPercent,
                            crushedShadowsPercent: exposure.crushedShadowsPercent,
                            sceneFingerprint: nil, fingerprintKey: fingerprintKey,
                            captureDate: captureDate(prepared.source),
                            aesthetics: aesthetic?.score,
                            composition: composition, eyesOpen: eyesOpen, faceCount: faces.count,
                            utilityImage: aesthetic?.utility ?? false, reasons: reasons)
    }

    private struct FacetScore {
        let score: Double
        let category: String
    }

    /// Facet's aggregate via the helper. Throws rather than failing silently:
    /// there is no second scorer to fall back on.
    private static func facetScore(_ image: CGImage, source: CGImageSource,
                                   engine: EngineClient?, library: String,
                                   faces: [VNFaceObservation],
                                   eyesOpen: Bool?, faceSharpness: Int?,
                                   faceQuality: Int?, composition: Int?,
                                   aesthetic: Int?) async throws -> FacetScore
    {
        guard let engine else { throw CullFailure.engine("The image engine is not running.") }
        guard let rgb = rgbBytes(image) else { throw CullFailure.unreadable }
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        let exif = properties?[kCGImagePropertyExifDictionary] as? [CFString: Any]
        let iso = (exif?[kCGImagePropertyExifISOSpeedRatings] as? [NSNumber])?.first?.doubleValue
        let fStop = (exif?[kCGImagePropertyExifFNumber] as? NSNumber)?.doubleValue
        let shutter = (exif?[kCGImagePropertyExifExposureTime] as? NSNumber)?.doubleValue
        let area = Double(image.width * image.height)
        let faceRatio = area > 0
            ? faces.reduce(0.0) { $0 + Double($1.boundingBox.width * $1.boundingBox.height) }
            : 0
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent("negs-cull-\(UUID().uuidString).rgb")
        do { try rgb.write(to: url) } catch { throw CullFailure.unreadable }
        defer { try? FileManager.default.removeItem(at: url) }

        // The helper nests every measurement under `inputs`; sent flat, they are
        // ignored and the scorer falls back to Facet's neutral defaults.
        var inputs: [String: JSONValue] = [
            "face_count": .number(Double(faces.count)),
            "face_ratio": .number(faceRatio),
        ]
        for (key, value) in [
            ("iso", iso),
            ("f_stop", fStop),
            ("shutter_speed", shutter),
            ("face_sharpness", faceSharpness.map { Double($0) / 10.0 }),
            ("face_quality", faceQuality.map { Double($0) / 10.0 }),
            ("comp_score", composition.map { Double($0) / 10.0 }),
            // Only used when the CLIP axis has no weights on this machine.
            ("aesthetic_vision", aesthetic.map { Double($0) / 10.0 }),
        ] where value != nil {
            inputs[key] = .number(value!)
        }
        if let eyesOpen { inputs["is_blink"] = .bool(!eyesOpen) }
        if faces.count >= 4 { inputs["is_group_portrait"] = .bool(true) }

        let command: [String: JSONValue] = [
            "command": .string("cull_score"),
            "image": .string(url.path),
            "width": .number(Double(image.width)),
            "height": .number(Double(image.height)),
            "library": .string(library),
            "inputs": .object(inputs),
        ]

        let reply: JSONValue
        do {
            (_, reply) = try await engine.request(command)
        } catch {
            throw CullFailure.engine(error.localizedDescription)
        }
        return FacetScore(score: reply["score"].double, category: reply["category"].string)
    }

    /// The analysis frame as packed RGB8, the buffer `negs-cull` reads.
    ///
    /// Quartz has no 24-bit RGB bitmap context: the 3-byte-per-pixel form below
    /// returns nil, which failed every frame before it could be scored. Draw
    /// into RGBA and drop the alpha byte instead.
    private static func rgbBytes(_ image: CGImage) -> Data? {
        let width = image.width, height = image.height
        guard width > 0, height > 0, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { bytes -> Bool in
            guard let context = CGContext(data: bytes.baseAddress, width: width, height: height,
                                          bitsPerComponent: 8, bytesPerRow: width * 4, space: space,
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }
        var rgb = [UInt8](repeating: 0, count: width * height * 3)
        for pixel in 0 ..< (width * height) {
            let source = pixel * 4, target = pixel * 3
            rgb[target] = pixels[source]
            rgb[target + 1] = pixels[source + 1]
            rgb[target + 2] = pixels[source + 2]
        }
        return Data(rgb)
    }

    /// Capture time from embedded image metadata (including RAW metadata).
    /// Used only for burst grouping; it does not replace file modification time
    /// shown in the Library.
    private static func captureDate(_ source: CGImageSource) -> Date? {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else {
            return nil
        }
        let exif = properties[kCGImagePropertyExifDictionary] as? [CFString: Any]
        let tiff = properties[kCGImagePropertyTIFFDictionary] as? [CFString: Any]
        let value = (exif?[kCGImagePropertyExifDateTimeOriginal] as? String)
            ?? (exif?[kCGImagePropertyExifDateTimeDigitized] as? String)
            ?? (tiff?[kCGImagePropertyTIFFDateTime] as? String)
        guard let value else { return nil }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.dateFormat = "yyyy:MM:dd HH:mm:ss"
        return formatter.date(from: value)
    }

    private static func aestheticScore(_ image: CGImage) -> (score: Int, utility: Bool)? {
        guard #available(macOS 15.0, *) else { return nil }
        let request = VNCalculateImageAestheticsScoresRequest()
        do {
            try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
            guard let result = request.results?.first else { return nil }
            return (Int((((Double(result.overallScore) + 1) / 2) * 100).rounded()), result.isUtility)
        } catch {
            return nil
        }
    }

    private static func eyeState(_ faces: [VNFaceObservation]) -> Bool? {
        guard !faces.isEmpty else { return nil }
        var observedEyes = 0
        var everyObservedEyeOpen = true
        for face in faces {
            guard let landmarks = face.landmarks else { continue }
            for eye in [landmarks.leftEye, landmarks.rightEye].compactMap(\.self) {
                let points = eye.normalizedPoints
                guard points.count >= 4 else { continue }
                let xs = points.map(\.x), ys = points.map(\.y)
                guard let minX = xs.min(), let maxX = xs.max(), let minY = ys.min(), let maxY = ys.max(), maxX > minX else { continue }
                observedEyes += 1
                if (maxY - minY) / (maxX - minX) < 0.13 {
                    everyObservedEyeOpen = false
                }
            }
        }
        guard observedEyes > 0 else { return nil }
        return everyObservedEyeOpen
    }

    private static func compositionScore(_ observation: VNSaliencyImageObservation?) -> Int? {
        guard let object = observation?.salientObjects?
            .max(by: { $0.boundingBox.width * $0.boundingBox.height < $1.boundingBox.width * $1.boundingBox.height })
        else {
            return nil
        }
        let box = object.boundingBox
        let x = box.midX, y = box.midY
        let thirdsDistance = [hypot(x - 1.0 / 3, y - 1.0 / 3), hypot(x - 2.0 / 3, y - 1.0 / 3),
                              hypot(x - 1.0 / 3, y - 2.0 / 3), hypot(x - 2.0 / 3, y - 2.0 / 3)].min() ?? 0.5
        // This is a frame-placement heuristic, not a learned composition grade.
        return min(100, max(0, Int((100 - thirdsDistance * 150).rounded())))
    }

    private static func representativeFaceValue(_ faces: [VNFaceObservation], value: (VNFaceObservation) -> Int?) -> Int? {
        guard let largest = faces.map({ $0.boundingBox.width * $0.boundingBox.height }).max(), largest > 0 else { return nil }
        // Ignore tiny background detections. Rank the largest visible faces and
        // take the lower quartile so one soft primary subject isn't hidden by
        // a sharper secondary face.
        let primary = faces.filter { $0.boundingBox.width * $0.boundingBox.height >= largest * 0.25 }
            .compactMap(value).sorted()
        guard !primary.isEmpty else { return nil }
        return primary[(primary.count - 1) / 4]
    }

    private static func sharpnessMetrics(_ image: CGImage, faces: [VNFaceObservation])
        -> (frame: Int, face: Int?, exposure: ExposureMetrics)
    {
        let width = image.width, height = image.height
        guard width > 2, height > 2 else {
            return (0, nil, ExposureMetrics(score: 0, faceScore: nil,
                                            clippedHighlightsPercent: 0, crushedShadowsPercent: 0, medianLuma: 0))
        }
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let rendered = pixels.withUnsafeMutableBytes { bytes -> Bool in
            guard let context = CGContext(data: bytes.baseAddress, width: width, height: height,
                                          bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard rendered else {
            return (0, nil, ExposureMetrics(score: 0, faceScore: nil,
                                            clippedHighlightsPercent: 0, crushedShadowsPercent: 0, medianLuma: 0))
        }
        var gray = [Float](repeating: 0, count: width * height)
        for index in 0 ..< (width * height) {
            let offset = index * 4
            gray[index] = 0.2126 * Float(pixels[offset]) + 0.7152 * Float(pixels[offset + 1]) + 0.0722 * Float(pixels[offset + 2])
        }
        let exposure = exposureMetrics(gray, width: width, height: height, faces: faces)

        func score(_ rect: CGRect) -> Int? {
            let x0 = max(1, Int(floor(rect.minX))), x1 = min(width - 1, Int(ceil(rect.maxX)))
            let y0 = max(1, Int(floor(rect.minY))), y1 = min(height - 1, Int(ceil(rect.maxY)))
            guard x1 - x0 >= 5, y1 - y0 >= 5 else { return nil }
            var sum: Double = 0, sumSquared: Double = 0, count = 0
            for y in y0 ..< y1 {
                for x in x0 ..< x1 {
                    let i = y * width + x
                    let laplacian = Double(4 * gray[i] - gray[i - 1] - gray[i + 1] - gray[i - width] - gray[i + width])
                    sum += laplacian
                    sumSquared += laplacian * laplacian
                    count += 1
                }
            }
            guard count > 0 else { return nil }
            let variance = max(0, sumSquared / Double(count) - pow(sum / Double(count), 2))
            let deviation = sqrt(variance)
            return min(100, max(0, Int((100 * (1 - exp(-deviation / 42))).rounded())))
        }

        let frameScore = score(CGRect(x: 1, y: 1, width: width - 2, height: height - 2)) ?? 0
        let faceScore = representativeFaceValue(faces) { face in
            let box = face.boundingBox
            let padX = box.width * 0.12, padY = box.height * 0.12
            let expanded = box.insetBy(dx: -padX, dy: -padY).intersection(CGRect(x: 0, y: 0, width: 1, height: 1))
            let pixelRect = CGRect(x: expanded.minX * CGFloat(width),
                                   y: (1 - expanded.maxY) * CGFloat(height),
                                   width: expanded.width * CGFloat(width),
                                   height: expanded.height * CGFloat(height))
            return score(pixelRect)
        }
        return (frameScore, faceScore, exposure)
    }

    private static func exposureMetrics(_ gray: [Float], width: Int, height: Int,
                                        faces: [VNFaceObservation]) -> ExposureMetrics
    {
        var histogram = [Int](repeating: 0, count: 256)
        for value in gray {
            histogram[min(255, max(0, Int(value.rounded())))] += 1
        }
        let total = max(1, gray.count)
        func percentile(_ bins: [Int], _ q: Double) -> Int {
            let target = Int(Double(bins.reduce(0, +) - 1) * q)
            var accumulated = 0
            for (value, count) in bins.enumerated() {
                accumulated += count
                if accumulated > target {
                    return value
                }
            }
            return 255
        }
        let median = percentile(histogram, 0.5)
        let highlights = Double(histogram[254] + histogram[255]) / Double(total) * 100
        let shadows = Double(histogram[0] + histogram[1] + histogram[2]) / Double(total) * 100
        var score = 100.0
        score -= min(36, max(0, highlights - 0.25) * 3.5)
        score -= min(36, max(0, shadows - 0.25) * 3.0)
        if median < 45 {
            score -= min(20, Double(45 - median) * 0.4)
        }
        if median > 218 {
            score -= min(15, Double(median - 218) * 0.35)
        }

        let largest = faces.map { $0.boundingBox.width * $0.boundingBox.height }.max() ?? 0
        let faceScores = faces.filter {
            largest > 0 && $0.boundingBox.width * $0.boundingBox.height >= largest * 0.25
        }.compactMap { face -> Int? in
            let box = face.boundingBox.insetBy(dx: -face.boundingBox.width * 0.12,
                                               dy: -face.boundingBox.height * 0.12)
                .intersection(CGRect(x: 0, y: 0, width: 1, height: 1))
            let x0 = max(0, Int(box.minX * CGFloat(width))), x1 = min(width, Int(ceil(box.maxX * CGFloat(width))))
            let y0 = max(0, Int((1 - box.maxY) * CGFloat(height))), y1 = min(height, Int(ceil((1 - box.minY) * CGFloat(height))))
            guard x1 > x0, y1 > y0 else { return nil }
            var faceHistogram = [Int](repeating: 0, count: 256)
            for y in y0 ..< y1 {
                for x in x0 ..< x1 {
                    faceHistogram[min(255, max(0, Int(gray[y * width + x].rounded())))] += 1
                }
            }
            let faceMedian = percentile(faceHistogram, 0.5)
            let penalty = faceMedian < 42
                ? Double(42 - faceMedian) * 1.2
                : faceMedian < 68 ? Double(68 - faceMedian) * 0.35
                : faceMedian > 232 ? Double(faceMedian - 232) * 1.25
                : faceMedian > 210 ? Double(faceMedian - 210) * 0.25
                : 0
            return min(100, max(0, Int((100 - penalty).rounded())))
        }.sorted()
        let faceScore = faceScores.isEmpty ? nil : faceScores[(faceScores.count - 1) / 4]
        return ExposureMetrics(score: min(100, max(0, Int(score.rounded()))),
                               faceScore: faceScore,
                               clippedHighlightsPercent: highlights,
                               crushedShadowsPercent: shadows,
                               medianLuma: median)
    }
}

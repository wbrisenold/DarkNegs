import Foundation

// The OpenPhotoCull port's driver for the new Library. `CullAnalyzer.swift`
// owns the per-frame decode/Vision work and `crates/negs-cull` owns every
// measurement and grouping rule; this type only schedules frames, writes the
// results into `MediaLibrary`, and asks the helper to regroup or cluster.

@MainActor
final class MediaCullPipeline {
    let library: MediaLibrary
    let engine: EngineClient
    private var regroupGeneration = 0
    private var clusterFailure: String?

    init(library: MediaLibrary, engine: EngineClient) {
        self.library = library
        self.engine = engine
    }

    /// Analyzes frames without a stored result. `force` re-runs the whole
    /// Library, including frames that already have measurements; `urls`
    /// narrows the run to a selection.
    func analyze(force: Bool = false, urls: Set<URL>? = nil) async {
        guard !library.isAnalyzing else { return }
        let photos = library.items.filter {
            !$0.missing && (urls?.contains($0.url) ?? true) && (force || $0.analysis == nil)
        }
        guard !photos.isEmpty else {
            // Nothing new: still regroup, since thresholds may have changed.
            await regroup()
            return
        }
        library.beginCull(total: photos.count)
        await CullFrameAnalyzer.warmUp()
        let engine = self.engine
        let faceDirectory = AppDataLocations.supportDirectory.appendingPathComponent("CullFaces", isDirectory: true)
        var frames: [CullFrameResult] = []
        await withTaskGroup(of: CullFrameResult.self) { group in
            var next = 0
            for _ in 0 ..< min(8, photos.count) {
                let file = photos[next].file
                next += 1
                group.addTask {
                    await CullFrameAnalyzer.analyzeAsync(file: file, engine: engine,
                                                         faceDirectory: faceDirectory)
                }
            }
            for await frame in group {
                frames.append(frame)
                await MainActor.run { library.noteCullProgress() }
                if next < photos.count {
                    let file = photos[next].file
                    next += 1
                    group.addTask {
                        await CullFrameAnalyzer.analyzeAsync(file: file, engine: engine,
                                                             faceDirectory: faceDirectory)
                    }
                }
            }
        }
        let byURL = Dictionary(uniqueKeysWithValues: frames.map { ($0.url, $0) })
        for photo in photos {
            guard let frame = byURL[photo.url] else { continue }
            if let analysis = frame.analysis {
                library.applyAnalysis(analysis, to: photo.url)
            } else if force {
                library.clearAnalysis(for: photo.url)
            }
        }
        clusterFailure = nil
        await clusterFaces(frames.flatMap(\.embeddings))
        await regroup()
        // Faces and grouping are part of the same run; until they finish a
        // second scan must not start over the same cache.
        library.endCull(total: photos.count)
        library.saveAnalysisCache()
        let failed = photos.filter { byURL[$0.url]?.analysis == nil }.count
        if let clusterFailure {
            library.cullFail(clusterFailure)
            self.clusterFailure = nil
        } else if failed > 0 {
            library.cullFail("\(failed) photograph\(failed == 1 ? "" : "s") couldn’t be analyzed; they’ll be retried next time.")
        }
    }

    /// Duplicate and scene grouping only need a stored hash and timestamp, so
    /// changing those thresholds never decodes a frame again.
    func regroup() async {
        regroupGeneration += 1
        let generation = regroupGeneration
        let analyzed = library.items.filter { !$0.missing && $0.analysis != nil }
        guard !analyzed.isEmpty else { return }
        let entries = analyzed.enumerated().map { index, photo -> JSONValue in
            .object([
                "index": .number(Double(index)),
                "timestamp": .number(Double(photo.analysis?.captureTimestamp
                        ?? photo.file.modified.map { Int64($0.timeIntervalSince1970) } ?? 0)),
                "phash": photo.analysis?.phash.map(JSONValue.string) ?? .null,
            ])
        }
        let settings = library.cullSettings
        let command: [String: JSONValue] = [
            "command": .string("cull_regroup"),
            "entries": .array(entries),
            "duplicate_threshold": .number(Double(settings.duplicateThreshold)),
            "scene_window_secs": .number(Double(settings.sceneWindowSecs)),
        ]
        do {
            let (_, reply) = try await engine.request(command)
            guard generation == regroupGeneration, !Task.isCancelled else { return }
            var duplicates: [URL: String?] = [:]
            var scenes: [URL: String?] = [:]
            for (index, photo) in analyzed.enumerated() {
                let duplicate = reply["duplicate_groups"]["\(index)"].string
                let scene = reply["scene_groups"]["\(index)"].string
                duplicates[photo.url] = duplicate.isEmpty ? nil : duplicate
                scenes[photo.url] = scene.isEmpty ? nil : scene
            }
            library.applyGrouping(duplicates: duplicates, scenes: scenes)
        } catch {
            guard generation == regroupGeneration, !Task.isCancelled else { return }
            library.cullFail(error.localizedDescription)
        }
    }

    private func clusterFaces(_ allRefs: [CullEmbedding]) async {
        let refs = allRefs.filter { !$0.values.isEmpty }
        guard refs.count >= 2 else { return }
        let command: [String: JSONValue] = [
            "command": .string("cull_cluster"),
            "embeddings": .array(refs.map { .array($0.values.map { .number(Double($0)) }) }),
            "similarity_threshold": .number(0.65),
        ]
        do {
            let (_, reply) = try await engine.request(command)
            var people: [URL: [Int: String]] = [:]
            for ref in refs { people[ref.url] = people[ref.url] ?? [:] }
            for (groupIndex, group) in reply["groups"].array.enumerated() {
                let person = "person-\(groupIndex + 1)"
                for value in group.array {
                    let index = Int(value.double)
                    guard refs.indices.contains(index) else { continue }
                    people[refs[index].url, default: [:]][refs[index].faceIndex] = person
                }
            }
            library.applyPeople(people)
        } catch {
            clusterFailure = error.localizedDescription
        }
    }
}

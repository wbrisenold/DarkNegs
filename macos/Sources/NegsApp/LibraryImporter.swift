import Foundation

/// Copies Library imports in a detached task. No model state is touched;
/// the caller rescans only when at least one photograph landed.
enum LibraryImporter {
    static func copyPhotos(_ sources: [URL], to destination: URL) -> LibraryFileReport {
        var report = LibraryFileReport()
        let manager = FileManager.default
        for source in sources {
            let scoped = source.startAccessingSecurityScopedResource()
            defer { if scoped { source.stopAccessingSecurityScopedResource() } }
            var directory: ObjCBool = false
            guard manager.fileExists(atPath: source.path, isDirectory: &directory) else {
                report.failures.append("\(source.lastPathComponent) is not available")
                continue
            }
            if directory.boolValue {
                let sourceURL = source.resolvingSymlinksInPath().standardizedFileURL
                let destinationURL = destination.resolvingSymlinksInPath().standardizedFileURL
                let sourcePath = canonicalPath(of: sourceURL)
                let destinationPath = canonicalPath(of: destinationURL)
                guard !sameFile(source, destination),
                      !destinationPath.hasPrefix(sourcePath + "/") else {
                    report.failures.append(LibraryFileError.destinationInsideSource.localizedDescription)
                    continue
                }
                let folder = availableURL(for: source, in: destination)
                var copied = 0
                let keys: [URLResourceKey] = [.isRegularFileKey, .isSymbolicLinkKey]
                if let walk = manager.enumerator(at: sourceURL, includingPropertiesForKeys: keys,
                                                 options: [.skipsHiddenFiles, .skipsPackageDescendants]) {
                    for case let file as URL in walk {
                        guard (try? file.resourceValues(forKeys: Set(keys)))?.isRegularFile == true else { continue }
                        let ext = file.pathExtension.lowercased()
                        guard PhotoFolder.extensions.contains(ext) else { continue }
                        // `temporaryDirectory` is /var, enumerator URLs can be
                        // /private/var: compare canonical paths, not spellings.
                        let filePath = canonicalPath(of: file)
                        guard filePath.hasPrefix(sourcePath + "/") else { continue }
                        let relative = String(filePath.dropFirst(sourcePath.count))
                            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
                        let target = folder.appendingPathComponent(relative)
                        do {
                            try manager.createDirectory(at: target.deletingLastPathComponent(),
                                                        withIntermediateDirectories: true)
                            try manager.copyItem(at: file, to: target)
                            do {
                                try copySidecar(for: file, to: target, manager: manager)
                            } catch {
                                // No photograph without its marks: undo the copy.
                                ImportCleanup.remove(target, sidecarOf: target, manager: manager)
                                throw error
                            }
                            copied += 1
                        } catch {
                            report.failures.append("\(file.lastPathComponent): \(error.localizedDescription)")
                        }
                    }
                }
                if copied == 0 {
                    try? manager.removeItem(at: folder)
                    report.skipped += 1
                } else {
                    report.imported += copied
                }
                continue
            }
            let ext = source.pathExtension.lowercased()
            guard PhotoFolder.extensions.contains(ext) else {
                report.skipped += 1
                continue
            }
            let target = availableURL(for: source, in: destination, avoidSidecar: true)
            do {
                try manager.copyItem(at: source, to: target)
                do {
                    try copySidecar(for: source, to: target, manager: manager)
                } catch {
                    // No photograph without its marks: undo the copy.
                    ImportCleanup.remove(target, sidecarOf: target, manager: manager)
                    throw error
                }
                report.imported += 1
            } catch {
                report.failures.append("\(source.lastPathComponent): \(error.localizedDescription)")
            }
        }
        return report
    }

    /// Resolves symlinks and the on-disk spelling, so `/var` and
    /// `/private/var` or a link to a folder compare as the same place.
    static func canonicalPath(of url: URL) -> String {
        if let path = try? url.resourceValues(forKeys: [.canonicalPathKey]).canonicalPath {
            return path
        }
        return url.resolvingSymlinksInPath().standardizedFileURL.path
    }

    /// Catches case-only aliases on a case-insensitive volume, where the
    /// canonical paths can still differ in spelling.
    static func sameFile(_ first: URL, _ second: URL) -> Bool {
        let first = first.resolvingSymlinksInPath().standardizedFileURL
        let second = second.resolvingSymlinksInPath().standardizedFileURL
        let keys: Set<URLResourceKey> = [.fileResourceIdentifierKey]
        if let a = try? first.resourceValues(forKeys: keys).fileResourceIdentifier,
           let b = try? second.resourceValues(forKeys: keys).fileResourceIdentifier,
           a.isEqual(b) {
            return true
        }
        return canonicalPath(of: first) == canonicalPath(of: second)
    }

    /// Removes a half-made import, so a failed sidecar never leaves a
    /// photograph that the import also reports as failed.
    enum ImportCleanup {
        static func remove(_ photo: URL, sidecarOf photoAgain: URL, manager: FileManager) {
            try? manager.removeItem(at: photoAgain.appendingPathExtension(PhotoSidecar.fileExtension))
            try? manager.removeItem(at: photo)
        }
    }

    static func copySidecar(for source: URL, to target: URL, manager: FileManager) throws {
        let sidecar = source.appendingPathExtension(PhotoSidecar.fileExtension)
        guard manager.fileExists(atPath: sidecar.path) else { return }
        let destination = target.appendingPathExtension(PhotoSidecar.fileExtension)
        try manager.copyItem(at: sidecar, to: destination)
    }

    /// With `avoidSidecar`, a photograph's name is free only when its
    /// sidecar's name is free too: an orphaned `.negs` must not make copied
    /// marks fail or attach to a different photograph.
    static func availableURL(for source: URL, in destination: URL,
                                                avoidSidecar: Bool = false) -> URL {
        let manager = FileManager.default
        let base = source.deletingPathExtension().lastPathComponent
        let ext = source.pathExtension
        var index = 1
        while true {
            let name = index == 1 ? source.lastPathComponent
                : "\(base) (\(index))\(ext.isEmpty ? "" : ".\(ext)")"
            let candidate = destination.appendingPathComponent(name)
            let sidecar = candidate.appendingPathExtension(PhotoSidecar.fileExtension)
            let photoFree = !manager.fileExists(atPath: candidate.path)
            let sidecarFree = !avoidSidecar || !manager.fileExists(atPath: sidecar.path)
            if photoFree, sidecarFree { return candidate }
            index += 1
        }
    }
}

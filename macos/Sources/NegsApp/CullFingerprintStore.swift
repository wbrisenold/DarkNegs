import CryptoKit
import Foundation

/// Scene fingerprints live outside the catalog: one small file per photograph,
/// named by a digest of its path. A rating no longer re-encodes megabytes of
/// archives, launch no longer parses them, and a cull pass overwrites in place.
final class CullFingerprintStore: @unchecked Sendable {
    static let shared = CullFingerprintStore()

    private let directory: URL
    private let lock = NSLock()
    /// Recent prints only: 64 × ~8 KB. The disk holds the rest.
    private let recent = NSCache<NSString, NSData>()

    init(directory: URL = AppDataLocations.cachesDirectory
        .appendingPathComponent("fingerprints", isDirectory: true)) {
        self.directory = directory
        recent.countLimit = 64
    }

    /// Stable file name for a photo: the same path always maps to the same key.
    static func key(for url: URL) -> String {
        let digest = SHA256.hash(data: Data(url.standardizedFileURL.path.utf8))
        return digest.map { String(format: "%02x", $0) }.joined()
    }

    /// Saves `data` and returns the catalog key, or nil if the write failed
    /// (the frame still scores; only burst clustering loses its fingerprint).
    @discardableResult
    func store(_ data: Data, for url: URL) -> String? {
        let key = Self.key(for: url)
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try data.write(to: file(key), options: .atomic)
        } catch {
            return nil
        }
        recent.setObject(data as NSData, forKey: key as NSString)
        return key
    }

    /// Reads a stored print; misses cache the decoded bytes for the next pass.
    func data(for key: String) -> Data? {
        let name = key as NSString
        if let hit = recent.object(forKey: name) {
            return hit as Data
        }
        guard let data = try? Data(contentsOf: file(key), options: .mappedIfSafe) else {
            return nil
        }
        recent.setObject(data as NSData, forKey: name)
        return data
    }

    private func file(_ key: String) -> URL {
        directory.appendingPathComponent(key).appendingPathExtension("print")
    }
}

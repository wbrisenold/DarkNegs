import Foundation

enum RapidRetouchInstaller {
    static func removeRuntime() throws {
        let root = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Negs/RapidRetouch", isDirectory: true)
        if FileManager.default.fileExists(atPath: root.path) { try FileManager.default.removeItem(at: root) }
        try removeModels()
    }

    static func removeModels() throws {
        let models = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("RapidRetouch/models", isDirectory: true)
        if FileManager.default.fileExists(atPath: models.path) { try FileManager.default.removeItem(at: models) }
    }

    static func install() async throws {
        let fm = FileManager.default
        guard let resources = Bundle.main.resourceURL else {
            throw EngineError(message: "Negs could not locate its optional RapidRetouch source bundle.")
        }
        let bundled = resources.appendingPathComponent("RapidRetouch", isDirectory: true)
        let root = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Negs/RapidRetouch", isDirectory: true)
        let engine = root.appendingPathComponent("engine", isDirectory: true)
        guard fm.fileExists(atPath: bundled.appendingPathComponent("src/rapidretouch_engine/server.py").path) else {
            throw EngineError(message: "The app bundle does not include the RapidRetouch engine source.")
        }
        try fm.createDirectory(at: root, withIntermediateDirectories: true)
        if fm.fileExists(atPath: engine.path) { try fm.removeItem(at: engine) }
        try fm.copyItem(at: bundled, to: engine)
        guard let uv = findUV() else {
            throw EngineError(message: "Install Astral uv, then choose Install Runtime again. Negs will use uv to create its isolated Python 3.12 environment.")
        }
        try await run(uv, arguments: ["sync", "--locked", "--python", "3.12"], directory: engine,
                      environment: [
                        "UV_PROJECT_ENVIRONMENT": root.appendingPathComponent("venv").path,
                        "UV_CACHE_DIR": root.appendingPathComponent("uv-cache").path,
                        "UV_PYTHON_DOWNLOADS": "automatic",
                        "UV_NO_PROGRESS": "1"
                      ])
        guard let paths = RapidRetouchWorkerPaths.installed() else {
            throw EngineError(message: "The isolated RapidRetouch environment was created but its worker could not be found.")
        }
        let worker = RapidRetouchWorker(paths: paths)
        defer { worker.stop() }
        let ping = try await worker.request(method: "ping")
        guard !ping["device"].string.isEmpty else {
            throw EngineError(message: "RapidRetouch runtime setup did not pass its startup check.")
        }
    }

    private static func findUV() -> URL? {
        let fm = FileManager.default
        let paths = (ProcessInfo.processInfo.environment["PATH"] ?? "").split(separator: ":").map(String.init)
            + ["/opt/homebrew/bin", "/usr/local/bin", NSHomeDirectory() + "/.local/bin"]
        for directory in paths {
            let candidate = URL(fileURLWithPath: directory).appendingPathComponent("uv")
            if fm.isExecutableFile(atPath: candidate.path) { return candidate }
        }
        return nil
    }

    private static func run(_ executable: URL, arguments: [String], directory: URL,
                            environment additions: [String: String]) async throws {
        try await withCheckedThrowingContinuation { continuation in
            let process = Process()
            let logURL = FileManager.default.temporaryDirectory.appendingPathComponent("negs-rapidretouch-setup.log")
            FileManager.default.createFile(atPath: logURL.path, contents: nil)
            let log = try? FileHandle(forWritingTo: logURL)
            process.executableURL = executable
            process.arguments = arguments
            process.currentDirectoryURL = directory
            process.environment = ProcessInfo.processInfo.environment.merging(additions) { _, new in new }
            process.standardOutput = log
            process.standardError = log
            process.terminationHandler = { child in
                try? log?.close()
                let diagnostic = (try? Data(contentsOf: logURL)) ?? Data()
                if child.terminationStatus == 0 { continuation.resume() }
                else {
                    let message = String(decoding: diagnostic.suffix(5000), as: UTF8.self)
                    continuation.resume(throwing: EngineError(message: "RapidRetouch runtime setup failed (exit \(child.terminationStatus)).\n\(message)"))
                }
            }
            do { try process.run() }
            catch { continuation.resume(throwing: error) }
        }
    }
}

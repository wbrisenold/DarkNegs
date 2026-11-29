import Foundation
import Darwin

/// Optional, separately provisioned RapidRetouch CPU runtime. The model and
/// Python environment stay outside the Negs app bundle and are never downloaded
/// until the user explicitly installs the retouch engine.
struct RapidRetouchWorkerPaths: Sendable {
    let python: URL
    let sourceRoot: URL

    static var isInstalled: Bool { installed() != nil }

    static func installed(applicationSupport: URL = FileManager.default.urls(
        for: .applicationSupportDirectory, in: .userDomainMask
    )[0]) -> RapidRetouchWorkerPaths? {
        let root = applicationSupport.appendingPathComponent("Negs/RapidRetouch", isDirectory: true)
        let python = root.appendingPathComponent("venv/bin/python3")
        let source = root.appendingPathComponent("engine/src", isDirectory: true)
        guard FileManager.default.isExecutableFile(atPath: python.path),
              FileManager.default.fileExists(atPath: source.appendingPathComponent("rapidretouch_engine/server.py").path)
        else { return nil }
        return RapidRetouchWorkerPaths(python: python, sourceRoot: source)
    }
}

/// Serialized JSON-lines client for the optional local portrait engine.
/// Requests run away from the main thread; only one stateful engine request is
/// in flight, matching RapidRetouch's session/cache model.
final class RapidRetouchWorker: @unchecked Sendable {
    private let paths: RapidRetouchWorkerPaths
    private let queue = DispatchQueue(label: "dev.negs.rapidretouch", qos: .userInitiated)
    private var process: Process?
    private var input: FileHandle?
    private var output: FileHandle?
    private var log: FileHandle?
    private var pending = Data()
    private var sequence = 0
    private let cancellationLock = NSLock()
    private var activeRequestToken: UUID?
    private var queuedRequestTokens = Set<UUID>()
    private var cancelledRequestTokens = Set<UUID>()
    private var runningProcessID: pid_t?
    private let maxReplyBytes = 128 * 1024 * 1024

    init(paths: RapidRetouchWorkerPaths) { self.paths = paths }

    func request(method: String, params: [String: JSONValue] = [:]) async throws -> JSONValue {
        let token = UUID()
        enqueueRequest(token)
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<JSONValue, Error>) in
                queue.async {
                    guard self.beginRequest(token) else { continuation.resume(throwing: CancellationError()); return }
                    defer { self.finishRequest(token) }
                    do { continuation.resume(returning: try self.exchange(method: method, params: params, token: token)) }
                    catch { continuation.resume(throwing: self.isCancelled(token) ? CancellationError() : error) }
                }
            }
        } onCancel: {
            self.cancel(token)
        }
    }

    func stop() {
        cancelActiveRequest()
        queue.async {
            if let process = self.process, process.isRunning {
                kill(process.processIdentifier, SIGTERM)
                process.waitUntilExit()
            }
            self.closeHandles()
        }
    }

    func cancelActiveRequest() {
        cancellationLock.lock()
        let token = activeRequestToken
        let pid = runningProcessID
        if let token { cancelledRequestTokens.insert(token) }
        cancellationLock.unlock()
        if let pid { kill(pid, SIGTERM) }
    }

    /// Stable request encoding is also used by protocol tests.
    static func requestLine(id: Int, method: String, params: [String: JSONValue]) throws -> Data {
        let value: JSONValue = .object([
            "id": .number(Double(id)),
            "method": .string(method),
            "params": .object(params)
        ])
        var data = try JSONEncoder().encode(value)
        data.append(10)
        return data
    }

    private func exchange(method: String, params: [String: JSONValue], token: UUID) throws -> JSONValue {
        guard !isCancelled(token) else { throw CancellationError() }
        try startIfNeeded(token: token)
        sequence += 1
        let id = sequence
        try input?.write(contentsOf: Self.requestLine(id: id, method: method, params: params))
        while true {
            let line = try readLine()
            let reply = try JSONDecoder().decode(JSONValue.self, from: line)
            guard !isCancelled(token) else { throw CancellationError() }
            // Status/progress events are intentionally ignored here; UI callers
            // can add a progress observer without allowing events to desync IDs.
            guard reply["event"] == .null else { continue }
            guard reply["id"].double == Double(id) else {
                throw EngineError(message: "RapidRetouch returned an out-of-sequence response.")
            }
            let error = reply["error"]
            if error != .null {
                let message = error["message"].string
                throw EngineError(message: message.isEmpty ? "RapidRetouch could not complete the request." : message)
            }
            return reply["result"]
        }
    }

    private func startIfNeeded(token: UUID) throws {
        if process?.isRunning == true { return }
        closeHandles()
        let child = Process(), stdin = Pipe(), stdout = Pipe()
        child.executableURL = paths.python
        child.arguments = ["-m", "rapidretouch_engine.cli", "serve"]
        child.currentDirectoryURL = paths.sourceRoot.deletingLastPathComponent().deletingLastPathComponent()
        child.environment = ProcessInfo.processInfo.environment.merging([
            "PYTHONPATH": paths.sourceRoot.path,
            "OMP_NUM_THREADS": "2",
            "OPENBLAS_NUM_THREADS": "1",
            "MKL_NUM_THREADS": "2",
            "PYTORCH_ENABLE_MPS_FALLBACK": "1"
        ]) { _, new in new }
        let logURL = FileManager.default.temporaryDirectory
            .appendingPathComponent("Negs", isDirectory: true)
            .appendingPathComponent("rapidretouch-worker.log")
        try FileManager.default.createDirectory(at: logURL.deletingLastPathComponent(), withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: logURL.path, contents: nil)
        log = try FileHandle(forWritingTo: logURL)
        child.standardInput = stdin
        child.standardOutput = stdout
        child.standardError = log
        try child.run()
        process = child
        cancellationLock.lock()
        runningProcessID = child.processIdentifier
        let cancelled = cancelledRequestTokens.contains(token)
        cancellationLock.unlock()
        if cancelled {
            kill(child.processIdentifier, SIGTERM)
            throw CancellationError()
        }
        input = stdin.fileHandleForWriting
        output = stdout.fileHandleForReading
    }

    private func readLine() throws -> Data {
        while true {
            if let newline = pending.firstIndex(of: 10) {
                let line = Data(pending[..<newline])
                pending.removeSubrange(...newline)
                return line
            }
            let start = pending.count
            let bytes = output?.availableData ?? Data()
            guard !bytes.isEmpty else {
                closeHandles()
                throw EngineError(message: "The portrait retouch engine stopped unexpectedly.")
            }
            pending.append(bytes)
            guard pending.count <= maxReplyBytes else {
                if let process, process.isRunning { kill(process.processIdentifier, SIGKILL) }
                closeHandles()
                throw EngineError(message: "RapidRetouch returned an oversized response.")
            }
            // Bound line scanning to bytes added by this read.
            if let newline = pending[start...].firstIndex(of: 10) {
                let line = Data(pending[..<newline])
                pending.removeSubrange(...newline)
                return line
            }
        }
    }

    private func closeHandles() {
        try? input?.close()
        try? output?.close()
        try? log?.close()
        input = nil
        output = nil
        log = nil
        pending.removeAll(keepingCapacity: false)
        process = nil
        cancellationLock.lock(); runningProcessID = nil; cancellationLock.unlock()
    }

    private func beginRequest(_ token: UUID) -> Bool {
        cancellationLock.lock(); defer { cancellationLock.unlock() }
        queuedRequestTokens.remove(token)
        if cancelledRequestTokens.remove(token) != nil { return false }
        activeRequestToken = token
        return true
    }

    private func enqueueRequest(_ token: UUID) {
        cancellationLock.lock(); queuedRequestTokens.insert(token); cancellationLock.unlock()
    }

    private func finishRequest(_ token: UUID) {
        cancellationLock.lock(); defer { cancellationLock.unlock() }
        if activeRequestToken == token { activeRequestToken = nil }
        queuedRequestTokens.remove(token)
        cancelledRequestTokens.remove(token)
    }

    private func isCancelled(_ token: UUID) -> Bool {
        cancellationLock.lock(); defer { cancellationLock.unlock() }
        return cancelledRequestTokens.contains(token)
    }

    private func cancel(_ token: UUID) {
        cancellationLock.lock()
        let active = activeRequestToken == token
        if active || queuedRequestTokens.contains(token) { cancelledRequestTokens.insert(token) }
        let pid = active ? runningProcessID : nil
        cancellationLock.unlock()
        if let pid { kill(pid, SIGTERM) }
    }
}

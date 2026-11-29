import Foundation
import XCTest
@testable import NegsApp

final class RapidRetouchWorkerTests: XCTestCase {
    func testRequestLineUsesUpstreamJSONLinesEnvelope() throws {
        let data = try RapidRetouchWorker.requestLine(
            id: 17,
            method: "render",
            params: ["eyes": .object(["whites": .number(0.4)]), "removals": .bool(true)]
        )

        XCTAssertEqual(data.last, 10)
        let value = try JSONDecoder().decode(JSONValue.self, from: Data(data.dropLast()))
        XCTAssertEqual(value["id"].double, 17)
        XCTAssertEqual(value["method"].string, "render")
        XCTAssertEqual(value["params.eyes.whites"].double, 0.4)
        XCTAssertTrue(value["params.removals"].bool)
    }

    func testInstalledPathsRequireBothPythonAndEngineSource() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let engine = root.appendingPathComponent("Negs/RapidRetouch", isDirectory: true)
        let python = engine.appendingPathComponent("venv/bin/python3")
        let source = engine.appendingPathComponent("engine/src/rapidretouch_engine", isDirectory: true)
        try FileManager.default.createDirectory(at: python.deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.createDirectory(at: source, withIntermediateDirectories: true)
        try Data().write(to: source.appendingPathComponent("server.py"))
        try Data("#!/bin/sh\n".utf8).write(to: python)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: python.path)

        let paths = try XCTUnwrap(RapidRetouchWorkerPaths.installed(applicationSupport: root))
        XCTAssertEqual(paths.python.path, python.path)
        XCTAssertEqual(paths.sourceRoot.path, engine.appendingPathComponent("engine/src").path)
    }
}

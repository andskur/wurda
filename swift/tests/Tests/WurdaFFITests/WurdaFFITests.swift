import Foundation
import XCTest
@testable import WurdaFFIBridge

final class WurdaFFITests: XCTestCase {
    private static let decoder = JSONDecoder()

    func testPacklessCoreOperationsAndErrors() throws {
        let core = try WurdaCore.open(packs: [], inscriptionsPack: nil)

        let infoRaw = core.call(op: "info", requestJson: "{}")
        let info = try Self.parseObject(infoRaw)
        XCTAssertEqual(info["ok"] as? Bool, true)
        XCTAssertEqual(info["command"] as? String, "info")

        let writeRaw = core.call(op: "write", requestJson: #"{"text_or_id":"wulfaz"}"#)
        let write = try Self.parseObject(writeRaw)
        XCTAssertEqual(write["ok"] as? Bool, true)
        let writeResult = try XCTUnwrap(write["result"] as? [String: Any])
        XCTAssertEqual(writeResult["text"] as? String, "ᚹᚢᛚᚠᚨᛉ")
        XCTAssertEqual(writeResult["transliteration"] as? String, "wulfaz")

        let unknownRaw = core.call(op: "does_not_exist", requestJson: "{}")
        let unknown = try Self.parseObject(unknownRaw)
        XCTAssertEqual(unknown["ok"] as? Bool, false)
        let err = try XCTUnwrap(unknown["error"] as? [String: Any])
        XCTAssertEqual(err["code"] as? String, "invalid_input")

        let badPack = verifyPack(pack: Data("tampered".utf8), packSig: "not-a-sig")
        let badPackObj = try Self.parseObject(badPack)
        XCTAssertEqual(badPackObj["ok"] as? Bool, false)
        let sigErr = try XCTUnwrap(badPackObj["error"] as? [String: Any])
        XCTAssertEqual(sigErr["code"] as? String, "signature")
    }

    func testConformanceVectorsByteForByte() throws {
        let env = ProcessInfo.processInfo.environment
        let isCI = env["CI"] == "true"
        guard let vectorsDirPath = env["WURDA_VECTORS_DIR"], !vectorsDirPath.isEmpty else {
            let msg = "Set WURDA_VECTORS_DIR to tests/vectors to run conformance vectors."
            if isCI { XCTFail(msg); return }
            throw XCTSkip(msg)
        }
        guard let fixturePackPath = env["WURDA_FIXTURE_PACK"], !fixturePackPath.isEmpty else {
            let msg = "Set WURDA_FIXTURE_PACK to the built fixture lexicon .wpk path."
            if isCI { XCTFail(msg); return }
            throw XCTSkip(msg)
        }

        let vectorsDir = URL(fileURLWithPath: vectorsDirPath, isDirectory: true)
        let fixtureData = try Data(contentsOf: URL(fileURLWithPath: fixturePackPath))
        let sdkCore = try WurdaCore.open(packs: [fixtureData], inscriptionsPack: nil)
        let packlessCore = try WurdaCore.open(packs: [], inscriptionsPack: nil)

        let suites: [(file: String, core: WurdaCore)] = [
            ("sdk.json", sdkCore),
            ("alphabet.json", packlessCore),
            ("morphology.json", packlessCore),
        ]

        var totalCases = 0
        for (fileName, core) in suites {
            let fileURL = vectorsDir.appendingPathComponent(fileName)
            let data = try Data(contentsOf: fileURL)
            let fileObj = try Self.parseObject(String(decoding: data, as: UTF8.self))
            let cases = try XCTUnwrap(fileObj["cases"] as? [[String: Any]])

            for testCase in cases {
                totalCases += 1
                let id = try XCTUnwrap(testCase["id"] as? String)
                let op = try XCTUnwrap(testCase["op"] as? String)
                let reqObj = try XCTUnwrap(testCase["request"])
                let expectedResp = try XCTUnwrap(testCase["response"])

                let reqJSON = try Self.canonicalJSON(reqObj)
                let envRaw = core.call(op: op, requestJson: reqJSON)
                let envObj = try Self.parseObject(envRaw)
                let ok = try XCTUnwrap(envObj["ok"] as? Bool, "\(fileName) \(id): missing ok")

                var actualResp: [String: Any] = ["ok": ok]
                if ok {
                    actualResp["result"] = envObj["result"]
                } else {
                    actualResp["error"] = envObj["error"]
                }

                XCTAssertEqual(
                    try Self.canonicalJSON(actualResp),
                    try Self.canonicalJSON(expectedResp),
                    "\(fileName) case '\(id)' (op: \(op)) mismatch"
                )
            }
        }

        print("WurdaFFI conformance passed: \(totalCases) case(s) across \(suites.count) suites.")
        XCTAssertGreaterThan(totalCases, 0)
    }

    private static func parseObject(_ json: String) throws -> [String: Any] {
        let obj = try JSONSerialization.jsonObject(with: Data(json.utf8), options: [])
        return try XCTUnwrap(obj as? [String: Any])
    }

    private static func canonicalJSON(_ value: Any) throws -> String {
        let data = try JSONSerialization.data(
            withJSONObject: value,
            options: [.sortedKeys, .withoutEscapingSlashes]
        )
        return String(decoding: data, as: UTF8.self)
    }
}

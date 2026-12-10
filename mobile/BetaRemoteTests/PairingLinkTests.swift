import XCTest
@testable import BetaRemote

final class PairingLinkTests: XCTestCase {
    private let key = "0123456789abcdef0123456789ABCDEF"

    func testValidLinkIsParsed() {
        let result = PairingLink.parse("beta://remote?host=192.168.1.20&port=47476&key=\(key)&name=MacBook%20%C2%B7%20super-ui")
        XCTAssertEqual(result, .success(PairingLink(host: "192.168.1.20", port: 47476, key: key, name: "MacBook · super-ui")))
    }

    func testShortLinkIsParsed() {
        let result = PairingLink.parse("beta://r?h=10.20.0.8&p=47476&k=\(key)")
        XCTAssertEqual(result, .success(PairingLink(host: "10.20.0.8", port: 47476, key: key, name: "10.20.0.8")))
    }

    func testMissingNameFallsBackToTheHost() {
        let result = PairingLink.parse("  beta://remote?host=10.0.0.2&port=1&key=\(key)\n")
        XCTAssertEqual(result, .success(PairingLink(host: "10.0.0.2", port: 1, key: key, name: "10.0.0.2")))
    }

    func testPortOutsideTheRangeIsRefused() {
        for port in ["0", "65536", "abc", ""] {
            XCTAssertEqual(PairingLink.parse("beta://remote?host=h&port=\(port)&key=\(key)"), .failure(.badPort), port)
        }
    }

    func testKeyMustBeThirtyTwoHexCharacters() {
        for bad in [String(key.dropLast()), key + "0", "g" + key.dropFirst(), ""] {
            XCTAssertEqual(PairingLink.parse("beta://remote?host=h&port=80&key=\(bad)"), .failure(.badKey), bad)
        }
    }

    func testMissingHostIsRefused() {
        XCTAssertEqual(PairingLink.parse("beta://remote?port=80&key=\(key)"), .failure(.badHost))
        XCTAssertEqual(PairingLink.parse("beta://remote?host=&port=80&key=\(key)"), .failure(.badHost))
        XCTAssertEqual(PairingLink.parse("beta://remote?host=a/b&port=80&key=\(key)"), .failure(.badHost))
    }

    func testOtherLinksAreRefused() {
        XCTAssertEqual(PairingLink.parse("https://remote?host=h&port=80&key=\(key)"), .failure(.notALink))
        XCTAssertEqual(PairingLink.parse("beta://other?host=h&port=80&key=\(key)"), .failure(.notALink))
        XCTAssertEqual(PairingLink.parse("hello"), .failure(.notALink))
    }

    func testEndpointUsesTheRemotePath() {
        let computer = Computer(host: "10.0.0.2", port: 47476, name: "Mac")
        XCTAssertEqual(computer.endpoint(key: key)?.absoluteString, "ws://10.0.0.2:47476/remote?key=\(key)")
    }
}

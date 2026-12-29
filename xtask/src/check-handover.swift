import Foundation

/// Let the real client talk to an anonymous socket. The peer sends its
/// entire reply up front, then checks exactly when it received "yours".
func checkHandover() throws {
    enum Outcome { case refused, invalid, lost, answered }

    func check(_ reply: String, _ expected: Outcome) throws {
        var pair: [Int32] = [-1, -1]
        precondition(socketpair(AF_UNIX, SOCK_STREAM, 0, &pair) == 0)
        let peer = FileHandle(fileDescriptor: pair[1], closeOnDealloc: true)
        let client = Line(socket: pair[0])
        try peer.write(contentsOf: Data(reply.utf8))
        precondition(shutdown(pair[1], SHUT_WR) == 0)

        let outcome: Outcome
        do {
            if let response = try client.ask(Data("command".utf8)) {
                precondition(response.output == "done")
                outcome = .answered
            } else {
                outcome = .refused
            }
        } catch is DecodingError {
            outcome = .lost
        } catch is Problem {
            outcome = .invalid
        }
        // End the stream for readToEnd before the client closes its descriptor.
        withExtendedLifetime(client) {
            precondition(shutdown(pair[0], SHUT_WR) == 0)
        }
        let bytes = try peer.readToEnd()
        let confirmed = expected == .lost || expected == .answered
        let sent = confirmed ? "command\nyours\n" : "command\n"
        guard outcome == expected, bytes == Data(sent.utf8) else {
            throw NSError(domain: "Handover", code: 1, userInfo: [
                NSLocalizedDescriptionKey: "Incorrect confirmation for \(reply.debugDescription)"
            ])
        }
    }

    let answer = "{\"status\":0,\"output\":\"done\",\"problem\":\"\"}\n"
    let longest = "ready " + String(repeating: "0", count: 56) + "1"
    for offer in ["ready 17", "ready 4294967295", longest] {
        try check(offer + "\n" + answer, .answered)
    }
    try check("closed\n", .refused)
    try check("ready 17\n", .lost)
    try check("ready 17", .invalid)
    for offer in ["unknown", "ready ", "ready now", "ready -1", "ready -0", "ready 1 more",
                  "ready 4294967296", longest + "2"] {
        try check(offer + "\n", .invalid)
    }
    print("Verified the Shortcuts handover on a local socket pair.")
}

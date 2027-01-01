import Foundation

#if canImport(Glibc)
import Glibc
#elseif canImport(Darwin)
import Darwin
#endif

guard CommandLine.arguments.count >= 2 else {
    FileHandle.standardError.write(Data("error: usage: replay_transition_swift <fixture-path>\n".utf8))
    exit(2)
}

let fixturePath = CommandLine.arguments[1]
do {
    let fixtureJSON = try String(contentsOfFile: fixturePath, encoding: .utf8)
    let result = try replayTransitionConformanceJson(fixtureJSON)
    print(result)
} catch {
    FileHandle.standardError.write(Data("error: transition replay failed: \(error)\n".utf8))
    exit(1)
}

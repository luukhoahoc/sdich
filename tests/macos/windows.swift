// windows.swift PID: the windows of a process that are on the screen, as JSON. Their positions count
// from the top left corner of the main screen, like the mouse events.
import CoreGraphics
import Foundation

let wanted = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
let found = all.filter { $0[kCGWindowOwnerPID as String] as? Int == wanted }
    .compactMap { $0[kCGWindowBounds as String] as? [String: Double] }
    .map { [$0["X"]!, $0["Y"]!, $0["Width"]!, $0["Height"]!] }
print(String(data: try JSONSerialization.data(withJSONObject: found), encoding: .utf8)!)

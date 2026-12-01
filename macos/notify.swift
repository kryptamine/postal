import AppKit
import UserNotifications

/// Shows `title` over `body` as Postal; a click runs `click`, a program and
/// its arguments, when there is one. See docs/adr/0041.
func notify(title: String, body: String, click: [String]) -> Int32 {
    // Notification Center keeps the icon it first finds for an identifier:
    // the record must be this app's before the first notification.
    LSRegisterURL(Bundle.main.bundleURL as CFURL, true)
    let center = UNUserNotificationCenter.current()
    return awaitStatus { done in
        center.requestAuthorization(options: [.alert]) { granted, error in
            guard granted else {
                warn(error?.localizedDescription ?? "notifications are off for Postal")
                return done(1)
            }

            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            content.userInfo = ["click": click]
            let request = UNNotificationRequest(
                identifier: UUID().uuidString, content: content, trigger: nil)
            center.add(request) { error in
                if let error { warn(error.localizedDescription) }
                done(error == nil ? 0 : 1)
            }
        }
    }
}

/// Runs the command the clicked notification holds, through no shell.
func clicked(_ info: [AnyHashable: Any]) {
    guard let click = info["click"] as? [String], let program = click.first else { return }
    let process = Process()
    process.executableURL = URL(fileURLWithPath: program)
    process.arguments = Array(click.dropFirst())
    do {
        try process.run()
        process.waitUntilExit()
    } catch {
        NSLog("postal: cannot run \(program): \(error)")
    }
}

private func warn(_ message: String) {
    FileHandle.standardError.write(Data("postal: \(message)\n".utf8))
}

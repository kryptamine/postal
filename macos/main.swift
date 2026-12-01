// Postal's app on macOS: only an app receives a link from the system
// (docs/adr/0034), and a notification shows the icon of the app that
// sends it (docs/adr/0041).
import AppKit
import UserNotifications

final class Opener: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    private var quitting: Timer?

    // Installed before launch ends, so the link or the click that launched
    // the app arrives.
    func applicationWillFinishLaunching(_: Notification) {
        NSAppleEventManager.shared().setEventHandler(
            self, andSelector: #selector(open(_:reply:)),
            forEventClass: AEEventClass(kInternetEventClass), andEventID: AEEventID(kAEGetURL))
        UNUserNotificationCenter.current().delegate = self
        linger()
    }

    // The link as the event carries it: a URL would re-encode what it holds.
    @objc func open(_ event: NSAppleEventDescriptor, reply _: NSAppleEventDescriptor) {
        defer { linger() }
        if let link = event.paramDescriptor(forKeyword: keyDirectObject)?.stringValue {
            openInTerminal(link: link)
        }
    }

    func userNotificationCenter(
        _: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler done: @escaping () -> Void
    ) {
        defer { linger() }
        clicked(response.notification.request.content.userInfo)
        done()
    }

    // Quits once nothing has come for a while, as links arrive one event each.
    private func linger() {
        quitting?.invalidate()
        quitting = Timer.scheduledTimer(withTimeInterval: 2, repeats: false) { _ in
            NSApp.terminate(nil)
        }
    }
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch (arguments.first, arguments.count) {
case ("register", 2): exit(register(postal: arguments[1]))
case ("unregister", 1): exit(unregister())
case ("notify", 3...):
    exit(notify(title: arguments[1], body: arguments[2], click: Array(arguments.dropFirst(3))))
default:
    let app = NSApplication.shared
    let opener = Opener()
    app.delegate = opener
    app.setActivationPolicy(.prohibited)
    app.run()
}

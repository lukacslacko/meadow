import Cocoa
@preconcurrency import WebKit

private let origin = URL(string: "meadow://local/index.html")!

final class Assets: NSObject, WKURLSchemeHandler {
    private let directory: URL

    init(directory: URL) {
        self.directory = directory
    }

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url, url.host == origin.host else {
            task.didFailWithError(URLError(.badURL))
            return
        }
        let name = String(url.path.dropFirst())
        let files = [
            "index.html": "text/html", "style.css": "text/css",
            "app.js": "text/javascript", "scene.js": "text/javascript",
            "snow.js": "text/javascript", "landscape.js": "text/javascript",
            "field-model.js": "text/javascript", "plum-bark.webp": "image/webp",
            "foothills-summer.webp": "image/webp", "foothills-winter.webp": "image/webp",
            "native.js": "text/javascript", "model-layout.js": "text/javascript",
            "rose-model.js": "text/javascript", "woody-model.js": "text/javascript", "deadwood-model.js": "text/javascript", "grain.png": "image/png",
            "vendor/three.core.min.js": "text/javascript", "vendor/three.module.min.js": "text/javascript",
            "vendor/serif.woff2": "font/woff2", "vendor/sans.woff2": "font/woff2",
        ]
        guard let type = files[name],
              let data = try? Data(contentsOf: directory.appendingPathComponent(name)),
              let response = HTTPURLResponse(
                url: url, statusCode: 200, httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": type, "Access-Control-Allow-Origin": "*"]
              ) else {
            task.didFailWithError(URLError(.fileDoesNotExist))
            return
        }
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

final class EngineBridge: NSObject, WKScriptMessageHandlerWithReply {
    private let engine: OpaquePointer
    private let queue = DispatchQueue(label: "Meadow simulation controls", qos: .userInitiated)

    init?(engine: OpaquePointer?) {
        guard let engine else { return nil }
        self.engine = engine
    }

    deinit { meadow_destroy(engine) }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage,
                               replyHandler: @escaping (Any?, String?) -> Void) {
        guard message.frameInfo.isMainFrame,
              message.frameInfo.request.url?.host == origin.host,
              message.frameInfo.request.url?.scheme == origin.scheme,
              let payload = message.body as? [String: Any],
              let command = payload["type"] as? String else {
            replyHandler(nil, "Invalid simulation request.")
            return
        }
        queue.async {
            let result = self.handle(command, payload)
            DispatchQueue.main.async {
                if let result { replyHandler(result, nil) }
                else { replyHandler(nil, "Invalid simulation command.") }
            }
        }
    }

    private func handle(_ command: String, _ payload: [String: Any]) -> [String: Any]? {
        switch command {
        case "threads":
            return ["threads": meadow_threads(engine), "available": meadow_available_threads(engine)]
        case "workers":
            guard let threads = payload["threads"] as? Int,
                  threads > 0, meadow_set_threads(engine, threads) else { return nil }
            return ["threads": meadow_threads(engine), "available": meadow_available_threads(engine)]
        case "snapshot":
            let x = (payload["x"] as? Double).map(Float.init) ?? .nan
            let z = (payload["z"] as? Double).map(Float.init) ?? .nan
            meadow_set_view(engine, x, z, payload["selected"] as? UInt32 ?? 0)
            let snapshot = meadow_snapshot(engine)
            guard let pointer = snapshot.data else { return nil }
            let bytes = Data(bytes: pointer, count: snapshot.count * MemoryLayout<Float>.stride)
            return ["grid": snapshot.grid, "plants": snapshot.plants, "organs": snapshot.organs,
                    "bytes": bytes.base64EncodedString()]
        case "advance":
            guard let days = payload["days"] as? UInt32, days <= 256 else { return nil }
            meadow_advance(engine, days)
        case "conditions", "reset":
            guard let values = payload["values"] as? [Double], values.count == 4,
                  values.allSatisfy(\.isFinite) else { return nil }
            if command == "reset" {
                guard let grid = payload["grid"] as? UInt32, [20, 50, 100, 200, 300].contains(grid),
                      let empty = payload["empty"] as? Bool else { return nil }
                meadow_conditions(engine, Float(values[0]), Float(values[1]), Float(values[2]), Float(values[3]))
                meadow_reset(engine, grid, empty)
            } else {
                meadow_conditions(engine, Float(values[0]), Float(values[1]), Float(values[2]), Float(values[3]))
            }
        case "sow":
            guard let kind = payload["species"] as? UInt32, kind <= 5,
                  let count = payload["count"] as? UInt32, count <= 500,
                  let genes = payload["genes"] as? [Double], genes.count == 4,
                  genes.allSatisfy({ (0...1).contains($0) }) else { return nil }
            let x = (payload["x"] as? Double).map { Float($0) } ?? .nan
            let z = (payload["z"] as? Double).map { Float($0) } ?? .nan
            return ["count": meadow_sow(engine, kind, x, z, count,
                Float(genes[0]), Float(genes[1]), Float(genes[2]), Float(genes[3]))]
        default:
            return nil
        }
        return [:]
    }
}

final class MeadowApplication: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate {
    private var window: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        guard let resources = Bundle.main.resourceURL,
              let bridge = EngineBridge(engine: meadow_create()) else {
            NSAlert(error: NSError(domain: "Meadow Simulator", code: 1,
                                   userInfo: [NSLocalizedDescriptionKey: "Could not start the simulation engine."])).runModal()
            NSApp.terminate(nil)
            return
        }
        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(Assets(directory: resources.appendingPathComponent("Assets")), forURLScheme: "meadow")
        configuration.userContentController.addScriptMessageHandler(bridge, contentWorld: .page, name: "meadow")
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = self

        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1180, height: 880),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable],
                              backing: .buffered, defer: false)
        window.delegate = self
        window.collectionBehavior.insert(.fullScreenPrimary)
        window.title = "Meadow Simulator"
        window.minSize = NSSize(width: 640, height: 540)
        window.contentView = view
        window.center()
        window.makeKeyAndOrderFront(nil)
        view.load(URLRequest(url: origin))
        self.window = window
        NSApp.activate(ignoringOtherApps: true)
    }

    func windowDidEnterFullScreen(_ notification: Notification) {
        updateFullscreen(true)
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        updateFullscreen(false)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        updateFullscreen(window?.styleMask.contains(.fullScreen) == true)
    }

    private func updateFullscreen(_ expanded: Bool) {
        (window?.contentView as? WKWebView)?.evaluateJavaScript(
            "document.documentElement.classList.toggle('window-fullscreen', \(expanded))"
        )
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        let url = action.request.url
        decisionHandler(url?.scheme == origin.scheme && url?.host == origin.host ? .allow : .cancel)
    }
}

let main = NSMenu()
let applicationMenu = NSMenuItem()
applicationMenu.submenu = NSMenu()
applicationMenu.submenu?.addItem(withTitle: "Quit Meadow Simulator", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
main.addItem(applicationMenu)
let viewMenu = NSMenuItem()
viewMenu.submenu = NSMenu(title: "View")
let fullScreen = NSMenuItem(title: "Toggle Full Screen", action: #selector(NSWindow.toggleFullScreen(_:)), keyEquivalent: "f")
fullScreen.keyEquivalentModifierMask = [.control, .command]
viewMenu.submenu?.addItem(fullScreen)
main.addItem(viewMenu)
NSApplication.shared.mainMenu = main
let delegate = MeadowApplication()
NSApplication.shared.delegate = delegate
NSApplication.shared.setActivationPolicy(.regular)
NSApplication.shared.run()

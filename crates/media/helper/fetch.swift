// mycut-av fetch: size-limited downloads.

import Foundation

// MARK: - Downloads

/// Streams a download to disk and stops as soon as it passes the size limit.
final class Fetcher: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    let out: URL
    let max: Int64
    var file: FileHandle?
    var written: Int64 = 0
    var failure: (String, String)?
    let done = DispatchSemaphore(value: 0)

    init(out: URL, max: Int64) { self.out = out; self.max = max }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            failure = ("fetch_failed", "The file isn't available right now.")
            return completionHandler(.cancel)
        }
        if response.expectedContentLength > max {
            failure = ("too_big", "That file is too big to download.")
            return completionHandler(.cancel)
        }
        FileManager.default.createFile(atPath: out.path, contents: nil)
        file = try? FileHandle(forWritingTo: out)
        completionHandler(file == nil ? .cancel : .allow)
    }

    /// Redirects could lead off the allowed hosts, so none are followed.
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        failure = ("fetch_failed", "The file has moved. Search again.")
        completionHandler(nil)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        written += Int64(data.count)
        if written > max {
            failure = ("too_big", "That file is too big to download.")
            dataTask.cancel()
            return
        }
        file?.write(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        try? file?.close()
        if failure == nil, error != nil { failure = ("offline", "Couldn't download. Check the internet connection.") }
        done.signal()
    }
}

func fetch(url: String, outPath: String, max: Int64) {
    guard let u = URL(string: url), u.scheme == "https" else { fail("bad_url", "MyCut only downloads over https.") }
    let out = URL(fileURLWithPath: outPath)
    let partial = out.appendingPathExtension("partial")
    try? FileManager.default.createDirectory(at: out.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? FileManager.default.removeItem(at: partial)
    let fetcher = Fetcher(out: partial, max: max)
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForRequest = 30
    config.httpAdditionalHeaders = ["User-Agent": "MyCut (personal video editor)"]
    let session = URLSession(configuration: config, delegate: fetcher, delegateQueue: nil)
    session.dataTask(with: u).resume()
    fetcher.done.wait()
    session.finishTasksAndInvalidate()
    if let (code, message) = fetcher.failure {
        try? FileManager.default.removeItem(at: partial)
        fail(code, message)
    }
    try? FileManager.default.removeItem(at: out)
    do { try FileManager.default.moveItem(at: partial, to: out) } catch { fail("fetch_failed", "Couldn't save the download.") }
    say("progress 1.0")
    say("done")
}

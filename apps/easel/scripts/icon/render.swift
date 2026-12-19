// Rasterizes an SVG with AppKit (macOS 14+ reads SVG natively).
// Usage: swift render.swift <in.svg> <out.png> <width> [height]
import AppKit

let args = CommandLine.arguments
guard args.count >= 4, let image = NSImage(contentsOf: URL(fileURLWithPath: args[1])) else {
    fatalError("usage: render <in.svg> <out.png> <width> [height]")
}
let width = Int(args[3])!
let height = args.count > 4 ? Int(args[4])! : width
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
                           samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                           bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = NSSize(width: width, height: height)
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSGraphicsContext.current?.imageInterpolation = .high
image.draw(in: NSRect(x: 0, y: 0, width: width, height: height), from: .zero, operation: .copy, fraction: 1)
NSGraphicsContext.restoreGraphicsState()
try rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))

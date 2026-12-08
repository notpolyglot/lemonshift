// Renders the LemonShift app icon: the Lemon collection's tile, shifting from
// Mediterranean blue to a warm sunset, with a lemon-slice sun setting into the sea.
//
// Usage:
//   swift scripts/make-icon.swift <output-dir>            → <output-dir>/AppIcon.iconset
//   swift scripts/make-icon.swift <output-dir> --preview  → also <output-dir>/icon-preview.png (1024px)
import AppKit

let args = CommandLine.arguments
let out = URL(fileURLWithPath: args.count > 1 ? args[1] : "build")
let wantPreview = args.contains("--preview")

func color(_ hex: UInt32, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255, alpha: a)
}

func shadow(_ c: NSColor, blur: CGFloat, y: CGFloat) {
    let s = NSShadow()
    s.shadowColor = c
    s.shadowBlurRadius = blur
    s.shadowOffset = NSSize(width: 0, height: y)
    s.set()
}

/// The Lemon tile, but shifting from blue (top) to warm (bottom), which is the whole
/// idea of a blue light filter.
func drawTile() {
    let tile = NSRect(x: 100, y: 100, width: 824, height: 824)
    let path = NSBezierPath(roundedRect: tile, xRadius: 185, yRadius: 185)
    NSGraphicsContext.saveGraphicsState()
    shadow(color(0x000000, 0.28), blur: 28, y: -12)
    color(0x2F86D6).setFill()
    path.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(colors: [color(0x2F86D6), color(0x6A8FE0), color(0xF29A6B), color(0xFFC46B)],
               atLocations: [0, 0.38, 0.72, 1], colorSpace: .sRGB)!.draw(in: path, angle: -90)
    NSGraphicsContext.saveGraphicsState()
    path.addClip()
    NSGradient(colors: [color(0xFFFFFF, 0.28), color(0xFFFFFF, 0)])!
        .draw(in: NSRect(x: 100, y: 600, width: 824, height: 324), angle: -90)
    NSGraphicsContext.restoreGraphicsState()
}

/// The shared Lemon leaf, centred at `at`, rotated by `deg`.
func drawLeaf(at: NSPoint, deg: CGFloat, scale: CGFloat = 1) {
    NSGraphicsContext.saveGraphicsState()
    let xf = NSAffineTransform()
    xf.translateX(by: at.x, yBy: at.y)
    xf.rotate(byDegrees: deg)
    xf.scale(by: scale)
    xf.concat()
    let leaf = NSBezierPath()
    leaf.move(to: NSPoint(x: -120, y: 0))
    leaf.curve(to: NSPoint(x: 120, y: 0), controlPoint1: NSPoint(x: -60, y: 92), controlPoint2: NSPoint(x: 70, y: 82))
    leaf.curve(to: NSPoint(x: -120, y: 0), controlPoint1: NSPoint(x: 70, y: -82), controlPoint2: NSPoint(x: -60, y: -92))
    leaf.close()
    shadow(color(0x0B3D1A, 0.35), blur: 14, y: -6)
    color(0x3FA34D).setFill()
    leaf.fill()
    NSGradient(colors: [color(0x7DD36B), color(0x2E8B3E)])!.draw(in: leaf, angle: -70)
    let vein = NSBezierPath()
    vein.move(to: NSPoint(x: -105, y: 0))
    vein.curve(to: NSPoint(x: 105, y: 4), controlPoint1: NSPoint(x: -30, y: 10), controlPoint2: NSPoint(x: 40, y: 10))
    vein.lineWidth = 7
    vein.lineCapStyle = .round
    color(0xD9F5C8, 0.75).setStroke()
    vein.stroke()
    NSGraphicsContext.restoreGraphicsState()
}

func drawIcon() {
    drawTile()
    let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    let horizon: CGFloat = 400
    let c = NSPoint(x: 512, y: horizon + 18)
    let r: CGFloat = 230

    NSGraphicsContext.saveGraphicsState()
    tile.addClip()

    // Warm glow behind the sun.
    NSGradient(colors: [color(0xFFE27A, 0.75), color(0xFFE27A, 0)])!
        .draw(fromCenter: c, radius: 0, toCenter: c, radius: r * 1.9, options: [])

    // Leaf on top of the sun.
    drawLeaf(at: NSPoint(x: c.x + 128, y: c.y + r + 36), deg: 28, scale: 0.9)

    // Lemon-slice sun: rind, flesh, segments.
    let rind = NSBezierPath(ovalIn: NSRect(x: c.x - r, y: c.y - r, width: r * 2, height: r * 2))
    NSGraphicsContext.saveGraphicsState()
    shadow(color(0x8A3A10, 0.35), blur: 24, y: -8)
    color(0xFFD23F).setFill()
    rind.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(colors: [color(0xFFE066), color(0xF5B800)])!.draw(in: rind, angle: -90)
    let pith = NSBezierPath(ovalIn: NSRect(x: c.x - r + 22, y: c.y - r + 22, width: (r - 22) * 2, height: (r - 22) * 2))
    color(0xFFF8DC).setFill()
    pith.fill()
    let flesh = NSBezierPath(ovalIn: NSRect(x: c.x - r + 40, y: c.y - r + 40, width: (r - 40) * 2, height: (r - 40) * 2))
    NSGradient(colors: [color(0xFFF2A8), color(0xFFE170)])!.draw(in: flesh, angle: -90)
    color(0xFFFCEB).setStroke()
    for i in 0..<10 {
        let a = CGFloat(i) * .pi / 5
        let seg = NSBezierPath()
        seg.move(to: c)
        seg.line(to: NSPoint(x: c.x + cos(a) * (r - 44), y: c.y + sin(a) * (r - 44)))
        seg.lineWidth = 10
        seg.lineCapStyle = .round
        seg.stroke()
    }
    color(0xFFFCEB).setFill()
    NSBezierPath(ovalIn: NSRect(x: c.x - 20, y: c.y - 20, width: 40, height: 40)).fill()

    // Sea: covers the lower part of the sun.
    let sea = NSRect(x: 100, y: 100, width: 824, height: horizon - 100)
    NSGradient(colors: [color(0xE8774E), color(0xB94A3C)])!.draw(in: sea, angle: -90)
    color(0xFFFFFF, 0.25).setFill()
    NSBezierPath(rect: NSRect(x: 100, y: horizon - 4, width: 824, height: 4)).fill()
    // Sun reflections on the water.
    color(0xFFE27A, 0.75).setStroke()
    for (i, w) in [CGFloat(300), 220, 150, 90].enumerated() {
        let y = horizon - 52 - CGFloat(i) * 54
        let line = NSBezierPath()
        line.move(to: NSPoint(x: 512 - w / 2, y: y))
        line.line(to: NSPoint(x: 512 + w / 2, y: y))
        line.lineWidth = 14
        line.lineCapStyle = .round
        line.stroke()
    }
    NSGraphicsContext.restoreGraphicsState()
}

func render(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = ctx
    ctx.imageInterpolation = .high
    ctx.cgContext.scaleBy(x: CGFloat(px) / 1024, y: CGFloat(px) / 1024)
    drawIcon()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let iconset = out.appendingPathComponent("AppIcon.iconset")
try? FileManager.default.removeItem(at: iconset)
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
for base in [16, 32, 128, 256, 512] {
    try render(base).write(to: iconset.appendingPathComponent("icon_\(base)x\(base).png"))
    try render(base * 2).write(to: iconset.appendingPathComponent("icon_\(base)x\(base)@2x.png"))
}
if wantPreview {
    try render(1024).write(to: out.appendingPathComponent("icon-preview.png"))
}
print(iconset.path)

import AppKit

let output = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)

func key(_ title: String, center: CGPoint, angle: CGFloat, size: CGFloat, fontSize: CGFloat) {
  let front = title == "文"
  let rect = CGRect(x: -size / 2, y: -size / 2, width: size, height: size)
  let outline = NSBezierPath(roundedRect: rect, xRadius: size * 0.255, yRadius: size * 0.255)
  NSGraphicsContext.saveGraphicsState()
  let cg = NSGraphicsContext.current!.cgContext
  cg.translateBy(x: center.x, y: center.y)
  cg.rotate(by: angle * .pi / 180)
  let light = front ? NSColor(srgbRed: 0.91, green: 0.32, blue: 0.13, alpha: 1) : .white
  let dark = front ? NSColor(srgbRed: 0.71, green: 0.19, blue: 0.065, alpha: 1)
                   : NSColor(white: 0.92, alpha: 1)
  NSGraphicsContext.saveGraphicsState()
  let shadow = NSShadow()
  shadow.shadowColor = NSColor.black.withAlphaComponent(front ? 0.28 : 0.18)
  shadow.shadowBlurRadius = 24
  shadow.shadowOffset = NSSize(width: 1, height: -19)
  shadow.set()
  dark.setFill()
  outline.fill()
  NSGraphicsContext.restoreGraphicsState()
  NSGradient(starting: dark, ending: light)!.draw(in: outline, angle: 65)
  (front ? NSColor.white.withAlphaComponent(0.44) : NSColor.black.withAlphaComponent(0.10)).setStroke()
  outline.lineWidth = 5
  outline.stroke()
  let attributes: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: fontSize, weight: .semibold),
    .foregroundColor: front ? NSColor.white : NSColor(white: 0.19, alpha: 1),
  ]
  let text = title as NSString
  let metrics = text.size(withAttributes: attributes)
  let x = -metrics.width / 2 - (front ? 0 : 24)
  let y = -metrics.height / 2 + (front ? 8 : 26)
  text.draw(at: NSPoint(x: x, y: y), withAttributes: attributes)
  NSGraphicsContext.restoreGraphicsState()
}

for edge in [16, 32, 128, 256, 512] {
  for scale in [1, 2] {
    let n = edge * scale
    let bitmap = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: n, pixelsHigh: n,
      bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
      colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    let ctx = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = ctx
    ctx.cgContext.scaleBy(x: CGFloat(n) / 1024, y: CGFloat(n) / 1024)
    key("A", center: CGPoint(x: 357, y: 655), angle: 10, size: 518, fontSize: 336)
    key("文", center: CGPoint(x: 662, y: 367), angle: -8, size: 532, fontSize: 316)
    NSGraphicsContext.restoreGraphicsState()
    let file = "icon_\(edge)x\(edge)\(scale==2 ? "@2x":"").png"
    try bitmap.representation(using: .png, properties: [:])!.write(
      to: output.appendingPathComponent(file))
  }
}

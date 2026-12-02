// EditR's logo, drawn from its shapes: a diagonal stroke between two corner brackets, white on
// near-black. This file is the source for every icon: it renders the Mac app icon at each size
// and writes the Android launcher, monochrome and notification drawables.
//
//   swift scripts/make-icons.swift        (from the repository root)
import AppKit

/// The logo on a 1024 × 1024 canvas, y down.
let shapes: [[CGPoint]] = [
  // The diagonal stroke.
  [CGPoint(x: 315, y: 222), CGPoint(x: 373, y: 222), CGPoint(x: 702, y: 800), CGPoint(x: 644, y: 800)],
  // The top-right bracket.
  [CGPoint(x: 587, y: 222), CGPoint(x: 795, y: 222), CGPoint(x: 795, y: 434), CGPoint(x: 743, y: 434),
   CGPoint(x: 743, y: 274), CGPoint(x: 587, y: 274)],
  // The bottom-left bracket.
  [CGPoint(x: 229, y: 589), CGPoint(x: 281, y: 589), CGPoint(x: 281, y: 748), CGPoint(x: 434, y: 748),
   CGPoint(x: 434, y: 800), CGPoint(x: 229, y: 800)],
]
let background = (r: 0x23, g: 0x23, b: 0x21)
let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)

// MARK: Mac app icon, full-bleed like EditR's earlier icons; macOS rounds it.

func render(_ pixels: Int) -> Data {
  let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
  rep.size = NSSize(width: pixels, height: pixels)
  NSGraphicsContext.saveGraphicsState()
  let context = NSGraphicsContext(bitmapImageRep: rep)!
  NSGraphicsContext.current = context
  let cg = context.cgContext
  cg.setShouldAntialias(true)
  cg.setFillColor(CGColor(srgbRed: CGFloat(background.r) / 255, green: CGFloat(background.g) / 255, blue: CGFloat(background.b) / 255, alpha: 1))
  cg.fill(CGRect(x: 0, y: 0, width: pixels, height: pixels))
  let k = CGFloat(pixels) / 1024
  cg.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
  for shape in shapes {
    // Core Graphics draws y up; the shapes are y down.
    cg.addLines(between: shape.map { CGPoint(x: $0.x * k, y: CGFloat(pixels) - $0.y * k) })
    cg.closePath()
  }
  cg.fillPath()
  NSGraphicsContext.restoreGraphicsState()
  return rep.representation(using: .png, properties: [:])!
}

let iconSet = root.appendingPathComponent("macos/EditR/Assets.xcassets/AppIcon.appiconset")
for (size, scale) in [(16, 1), (16, 2), (32, 1), (32, 2), (128, 1), (128, 2), (256, 1), (256, 2), (512, 1), (512, 2)] {
  try! render(size * scale).write(to: iconSet.appendingPathComponent("icon-\(size)@\(scale)x.png"))
}

// MARK: Android vector drawables

/// The shapes as path data, scaled so the logo's height is `height` and centred in `box`.
func pathData(box: Double, height: Double) -> String {
  let k = height / 578  // the logo spans y 222…800
  let cx = (229.0 + 795) / 2, cy = (222.0 + 800) / 2
  return shapes.map { shape in
    shape.enumerated().map { i, p in
      String(format: "%@%.2f,%.2f", i == 0 ? "M" : "L", box / 2 + (Double(p.x) - cx) * k, box / 2 + (Double(p.y) - cy) * k)
    }.joined() + "Z"
  }.joined()
}

func vector(_ box: Double, _ size: Int, _ fill: String, _ path: String, comment: String) -> String {
  """
  <?xml version="1.0" encoding="utf-8"?>
  <!-- \(comment) Made by scripts/make-icons.swift; edit the shapes there. -->
  <vector xmlns:android="http://schemas.android.com/apk/res/android"
      android:width="\(size)dp" android:height="\(size)dp" android:viewportWidth="\(Int(box))" android:viewportHeight="\(Int(box))">
      <path android:fillColor="\(fill)" android:pathData="\(path)" />
  </vector>

  """
}

let drawables = root.appendingPathComponent("android/app/src/main/res/drawable")
let hex = String(format: "#%02X%02X%02X", background.r, background.g, background.b)
// Adaptive icons are 108 dp with a 66 dp safe circle; the logo stays well inside it.
try! vector(108, 108, "#FFFFFF", pathData(box: 108, height: 50), comment: "The logo for the launcher icon.")
  .write(to: drawables.appendingPathComponent("ic_launcher_foreground.xml"), atomically: true, encoding: .utf8)
try! """
  <?xml version="1.0" encoding="utf-8"?>
  <!-- Made by scripts/make-icons.swift. -->
  <vector xmlns:android="http://schemas.android.com/apk/res/android"
      android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">
      <path android:fillColor="\(hex)" android:pathData="M0,0h108v108h-108z" />
  </vector>

  """.write(to: drawables.appendingPathComponent("ic_launcher_background.xml"), atomically: true, encoding: .utf8)
try! vector(24, 24, "#FFFFFF", pathData(box: 24, height: 19), comment: "The logo for notifications.")
  .write(to: drawables.appendingPathComponent("ic_notification.xml"), atomically: true, encoding: .utf8)
// For screens: the logo alone, drawn in the current text colour by the app.
try! vector(100, 100, "#FFFFFF", pathData(box: 100, height: 76), comment: "The logo for screens inside the app.")
  .write(to: drawables.appendingPathComponent("ic_logo.xml"), atomically: true, encoding: .utf8)
print("Icons written.")

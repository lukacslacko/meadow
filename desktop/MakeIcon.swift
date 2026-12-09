import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

private let rgb = CGColorSpace(name: CGColorSpace.sRGB)!

private func color(_ hex: UInt32, alpha: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 255) / 255,
            green: CGFloat((hex >> 8) & 255) / 255,
            blue: CGFloat(hex & 255) / 255,
            alpha: alpha)
}

private func gradient(_ colors: [CGColor]) -> CGGradient {
    CGGradient(colorsSpace: rgb, colors: colors as CFArray, locations: nil)!
}

private func render(size: Int) -> CGImage {
    let canvas = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                           space: rgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let scale = CGFloat(size) / 1024
    canvas.scaleBy(x: scale, y: scale)
    canvas.setLineCap(.round)
    canvas.setLineJoin(.round)

    let face = CGPath(roundedRect: CGRect(x: 93, y: 98, width: 838, height: 838),
                      cornerWidth: 198, cornerHeight: 198, transform: nil)
    canvas.saveGState()
    canvas.setShadow(offset: CGSize(width: 0, height: -15 * scale), blur: 30 * scale,
                     color: color(0x182319, alpha: 0.40))
    canvas.addPath(face)
    canvas.setFillColor(color(0x213525))
    canvas.fillPath()
    canvas.restoreGState()

    canvas.saveGState()
    canvas.addPath(face)
    canvas.clip()
    canvas.drawLinearGradient(gradient([color(0x59704a), color(0x344e36), color(0x213527)]),
                              start: CGPoint(x: 190, y: 915), end: CGPoint(x: 831, y: 111),
                              options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    canvas.drawRadialGradient(gradient([color(0xd4df99, alpha: 0.21), color(0xd4df99, alpha: 0)]),
                              startCenter: CGPoint(x: 280, y: 859), startRadius: 0,
                              endCenter: CGPoint(x: 280, y: 859), endRadius: 610, options: [])
    canvas.addPath(face)
    canvas.setStrokeColor(color(0xe5eaca, alpha: 0.18))
    canvas.setLineWidth(9)
    canvas.strokePath()
    canvas.restoreGState()

    func line(_ start: CGPoint, _ end: CGPoint, via first: CGPoint, _ second: CGPoint,
              width: CGFloat, ink: CGColor) {
        canvas.beginPath()
        canvas.move(to: start)
        canvas.addCurve(to: end, control1: first, control2: second)
        canvas.setStrokeColor(ink)
        canvas.setLineWidth(width)
        canvas.strokePath()
    }

    func leaf(base: CGPoint, tip: CGPoint, first: CGPoint, second: CGPoint,
              third: CGPoint, fourth: CGPoint, colors: [CGColor]) {
        canvas.saveGState()
        canvas.beginPath()
        canvas.move(to: base)
        canvas.addCurve(to: tip, control1: first, control2: second)
        canvas.addCurve(to: base, control1: third, control2: fourth)
        canvas.closePath()
        canvas.clip()
        canvas.drawLinearGradient(gradient(colors), start: base, end: tip,
                                  options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        canvas.restoreGState()
    }

    line(CGPoint(x: 502, y: 300), CGPoint(x: 574, y: 596),
         via: CGPoint(x: 501, y: 412), CGPoint(x: 503, y: 528),
         width: 36, ink: color(0xdde7b6))
    leaf(base: CGPoint(x: 522, y: 461), tip: CGPoint(x: 274, y: 665),
         first: CGPoint(x: 381, y: 435), second: CGPoint(x: 294, y: 501),
         third: CGPoint(x: 414, y: 666), fourth: CGPoint(x: 510, y: 606),
         colors: [color(0x99b577), color(0xc6d69d)])
    leaf(base: CGPoint(x: 540, y: 522), tip: CGPoint(x: 756, y: 744),
         first: CGPoint(x: 507, y: 646), second: CGPoint(x: 612, y: 758),
         third: CGPoint(x: 767, y: 604), fourth: CGPoint(x: 657, y: 517),
         colors: [color(0xbacc8c), color(0xf0ecc5)])
    line(CGPoint(x: 522, y: 455), CGPoint(x: 331, y: 619),
         via: CGPoint(x: 465, y: 531), CGPoint(x: 387, y: 554),
         width: 11, ink: color(0x698651, alpha: 0.78))
    line(CGPoint(x: 548, y: 537), CGPoint(x: 709, y: 693),
         via: CGPoint(x: 576, y: 611), CGPoint(x: 658, y: 657),
         width: 11, ink: color(0x81965b, alpha: 0.78))
    line(CGPoint(x: 326, y: 299), CGPoint(x: 698, y: 299),
         via: CGPoint(x: 428, y: 348), CGPoint(x: 596, y: 348),
         width: 25, ink: color(0xb9c79a))
    return canvas.makeImage()!
}

// An ICNS file stores typed image chunks with big-endian lengths.
func chunk(_ type: String, _ payload: Data) -> Data {
    var result = Data(type.utf8)
    var length = UInt32(payload.count + 8).bigEndian
    withUnsafeBytes(of: &length) { result.append(contentsOf: $0) }
    result.append(payload)
    return result
}

func png(size: Int) -> Data {
    let data = NSMutableData()
    let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(destination, render(size: size), nil)
    guard CGImageDestinationFinalize(destination) else { fatalError("Could not encode the app icon") }
    return data as Data
}

var images = Data()
for (size, types) in [
    (16, ["icp4"]), (32, ["icp5", "ic11"]), (64, ["ic12"]),
    (128, ["ic07"]), (256, ["ic08", "ic13"]), (512, ["ic09", "ic14"]), (1024, ["ic10"]),
] {
    let image = png(size: size)
    for type in types {
        images.append(chunk(type, image))
    }
}
let destination = URL(fileURLWithPath: CommandLine.arguments[1])
try chunk("icns", images).write(to: destination, options: .atomic)

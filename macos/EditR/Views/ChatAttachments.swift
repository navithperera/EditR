import AppKit
import ImageIO
import SwiftUI

/// A message's files and pictures: pictures as thumbnails, other files as chips with their icon,
/// name and size. Clicking one opens it in its own app. A file whose copy isn't on this Mac, as
/// in a chat saved on another one, says so.
struct ChatAttachments: View {
  let files: [ChatAttachment]
  var alignment: HorizontalAlignment = .leading
  var body: some View {
    VStack(alignment: alignment, spacing: 6) {
      let pictures = files.filter { $0.kind == .picture && ChatFiles.file($0) != nil }
      if !pictures.isEmpty {
        HStack(spacing: 6) {
          ForEach(pictures) { ChatPictureThumbnail(file: $0) }
        }
      }
      ForEach(files.filter { !pictures.contains($0) }) { ChatFileChip(file: $0) }
    }
  }
}

private struct ChatPictureThumbnail: View {
  let file: ChatAttachment
  @State private var image: NSImage?
  var body: some View {
    Button {
      if let url = ChatFiles.file(file) { NSWorkspace.shared.open(url) }
    } label: {
      Group {
        if let image {
          Image(nsImage: image).resizable().aspectRatio(contentMode: .fill)
        } else {
          Rectangle().fill(.quaternary)
        }
      }
      .frame(width: 140, height: 104)
      .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
      .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(.primary.opacity(0.1)))
    }
    .buttonStyle(.plain)
    .help("\(file.name) · \(ChatFiles.size(file.size)) · Click to open")
    .accessibilityLabel("Picture \(file.name)")
    .task(id: file.sha256) {
      let attachment = file
      image = await Task.detached { ChatAttachmentThumbnails.thumbnail(attachment) }.value
    }
  }
}

enum ChatAttachmentThumbnails {
  /// A small copy of a picture for its thumbnail.
  static func thumbnail(_ file: ChatAttachment) -> NSImage? {
    guard let url = ChatFiles.file(file), let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
    let options: [CFString: Any] = [
      kCGImageSourceCreateThumbnailFromImageAlways: true,
      kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceThumbnailMaxPixelSize: 400,
    ]
    guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
    return NSImage(cgImage: image, size: NSSize(width: image.width, height: image.height))
  }
}

/// A file as a chip: its icon, name and size. With `remove`, an × takes it off the next message.
struct ChatFileChip: View {
  let file: ChatAttachment
  var remove: (() -> Void)?
  @Environment(\.theme) private var theme
  var body: some View {
    let url = ChatFiles.file(file)
    HStack(spacing: 8) {
      Button {
        if let url { NSWorkspace.shared.open(url) }
      } label: {
        HStack(spacing: 8) {
          if file.kind == .picture, remove != nil, let url, let image = NSImage(contentsOf: url) {
            Image(nsImage: image).resizable().aspectRatio(contentMode: .fill).frame(width: 28, height: 28)
              .clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
          } else {
            Image(nsImage: url.map { NSWorkspace.shared.icon(forFile: $0.path) } ?? NSWorkspace.shared.icon(for: .data))
              .resizable().frame(width: 28, height: 28)
          }
          VStack(alignment: .leading, spacing: 1) {
            Text(file.name).editrFont(.callout).lineLimit(1).truncationMode(.middle)
            Text(url == nil ? "Not on this Mac" : ChatFiles.size(file.size) + (file.kind == .other ? " · AIs can't open this kind of file" : ""))
              .editrFont(.caption2).foregroundStyle(.secondary).lineLimit(1)
          }
        }
        .contentShape(Rectangle())
      }
      .buttonStyle(.plain)
      .disabled(url == nil)
      .help(url == nil ? "This file was added on another Mac, so its copy isn't here." : "Open \(file.name)")
      if let remove {
        Button(action: remove) {
          Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary)
        }
        .buttonStyle(.plain)
        .help("Remove \(file.name) from the message")
        .accessibilityLabel("Remove \(file.name)")
      }
    }
    .padding(.horizontal, 8).padding(.vertical, 6)
    .frame(maxWidth: 260, alignment: .leading)
    .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(theme.hairline))
  }
}

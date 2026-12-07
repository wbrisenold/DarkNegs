import SwiftUI

/// Instagram's feed card at its real 4:5 crop: the honest per-photo check.
/// Drawn light whatever the app theme, because Instagram's feed is light.
struct InstagramFeedPreview: View {
    let image: CGImage?
    let handle: String
    let caption: String
    let aspect: SocialAspect
    let carouselIndex: Int
    let carouselCount: Int

    /// Feed shows 4:5, square, or a 4:5 crop of a taller story.
    private var feedRatio: CGFloat {
        aspect == .story ? InstagramRules.feedAspect : aspect.pixels.width / aspect.pixels.height
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                ZStack {
                    Circle().fill(LinearGradient(colors: [.purple, .pink, .orange],
                                                 startPoint: .topLeading, endPoint: .bottomTrailing))
                    Text(String(handle.prefix(1)).uppercased())
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(.white)
                }
                .frame(width: 26, height: 26)

                VStack(alignment: .leading, spacing: 0) {
                    Text(handle.lowercased())
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.black)
                    Text("Original audio")
                        .font(.system(size: 10))
                        .foregroundStyle(.black.opacity(0.55))
                }
                Spacer()
                Image(systemName: "ellipsis")
                    .font(.system(size: 13, weight: .bold))
                    .foregroundStyle(.black)
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 8)

            Rectangle()
                .fill(Color.black)
                .aspectRatio(feedRatio, contentMode: .fit)
                .overlay {
                    if let image {
                        Image(decorative: image, scale: 1)
                            .resizable()
                            .scaledToFill()
                    } else {
                        Image(systemName: "photo")
                            .font(.system(size: 24))
                            .foregroundStyle(.white.opacity(0.4))
                    }
                }
                .overlay(alignment: .bottom) {
                    if carouselCount > 1 {
                        HStack(spacing: 4) {
                            ForEach(0 ..< carouselCount, id: \.self) { index in
                                Circle()
                                    .fill(index == carouselIndex ? Color.white : Color.white.opacity(0.45))
                                    .frame(width: 4, height: 4)
                            }
                        }
                        .padding(.bottom, 8)
                    }
                }
                .clipped()

            HStack(spacing: 12) {
                Image(systemName: "heart")
                Image(systemName: "bubble.right")
                Image(systemName: "paperplane")
                Spacer()
                Image(systemName: "bookmark")
            }
            .font(.system(size: 16, weight: .regular))
            .foregroundStyle(.black)
            .padding(.horizontal, 10)
            .padding(.top, 7)

            VStack(alignment: .leading, spacing: 3) {
                Text("1,284 likes")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.black)
                (Text(handle.lowercased()).fontWeight(.semibold)
                    + Text(" ") + Text(caption.isEmpty ? "Write a caption…" : caption))
                    .font(.system(size: 11))
                    .foregroundStyle(.black)
                    .lineLimit(3)
                Text("View all 42 comments")
                    .font(.system(size: 11))
                    .foregroundStyle(.black.opacity(0.5))
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 10)
            .padding(.top, 5)
            .padding(.bottom, 10)
        }
        .background(Color.white)
        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
            .strokeBorder(.black.opacity(0.08)))
    }
}

/// The profile grid at Instagram's 3:4 crop, newest first, three across.
struct InstagramGridPreview: View {
    let images: [(id: UUID, image: CGImage?)]
    let selected: UUID?
    let onSelect: (UUID) -> Void

    var body: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: InstagramRules.gridColumns),
                  spacing: 2)
        {
            ForEach(images, id: \.id) { item in
                Rectangle()
                    .fill(Color.black.opacity(0.08))
                    .aspectRatio(InstagramRules.gridAspect, contentMode: .fit)
                    .overlay {
                        if let image = item.image {
                            Image(decorative: image, scale: 1)
                                .resizable()
                                .scaledToFill()
                        }
                    }
                    .clipped()
                    .overlay {
                        if item.id == selected {
                            Rectangle().strokeBorder(Color.blue, lineWidth: 2)
                        }
                    }
                    .contentShape(Rectangle())
                    .onTapGesture { onSelect(item.id) }
            }
        }
        .background(Color.white)
        .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
    }
}

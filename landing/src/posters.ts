import { getImage } from 'astro:assets';
import type { ImageMetadata } from 'astro';

const posters: Partial<Record<string, ImageMetadata>> = import.meta.glob<ImageMetadata>(
  '@app/assets/posters/*.png',
  {
    eager: true,
    import: 'default',
  },
);

/**
The URL of the frame a video shows until it plays, as WebP.
*/
export const posterOf = async (video: string): Promise<string> => {
  const src = posters[`/src/assets/posters/${video}.png`];
  if (!src) {
    throw new Error(`no poster for the video ${video}: run make media`);
  }

  const { src: url } = await getImage({
    src,
    format: 'webp',
    width: 1600,
    quality: 65,
  });

  return url;
};

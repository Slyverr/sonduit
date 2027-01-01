// Pictures of people and devices, and the one behind the app, made small enough to keep.
import type { BackdropPhoto } from './backdrop.svelte.ts';

/** Pixels each way: the largest tile, on the sharpest screens. */
const SIDE = 128;
/** The longer side of a background, and of the small copy that it is softened through. */
const BACKDROP_SIDE = 1024;
const SOFT_SIDE = 128;

function canvas(width: number, height: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
  const made = document.createElement('canvas');
  [made.width, made.height] = [width, height];
  const context = made.getContext('2d');
  if (!context) throw new Error('2D canvas unavailable');
  context.imageSmoothingQuality = 'high';
  return [made, context];
}

/** The middle square of an image file, as a small `data:` address. Throws for what is no image. */
export async function shrinkPicture(file: ImageBitmapSource): Promise<string> {
  const image = await createImageBitmap(file);
  const side = Math.min(image.width, image.height);
  const [made, context] = canvas(SIDE, SIDE);
  context.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, SIDE, SIDE);
  image.close();
  // PNG where the web view cannot write WebP.
  return made.toDataURL('image/webp', 0.85);
}

/** `image` with its longer side at `side`, by halves or doubles: one large step would leave blocks. */
function resized(image: ImageBitmap | HTMLCanvasElement, side: number): HTMLCanvasElement {
  const ratio = side / Math.max(image.width, image.height);
  const step = Math.min(2, Math.max(0.5, ratio));
  const [made, context] = canvas(
    Math.max(1, Math.round(image.width * step)),
    Math.max(1, Math.round(image.height * step))
  );
  // JPEG has no see-through parts: they would turn black.
  context.fillStyle = 'white';
  context.fillRect(0, 0, made.width, made.height);
  context.drawImage(image, 0, 0, made.width, made.height);
  return step === ratio ? made : resized(made, side);
}

/**
 * An image file as a background: `{ image, light }`, as `setPhoto` takes. Throws for what is no image.
 * Softened here, once: blurring it live behind the glass makes phones scroll at half speed.
 */
export async function shrinkBackdrop(file: ImageBitmapSource): Promise<BackdropPhoto> {
  const bitmap = await createImageBitmap(file);
  const made = resized(resized(bitmap, SOFT_SIDE), BACKDROP_SIDE);
  bitmap.close();

  const [, sample] = canvas(16, 16);
  sample.drawImage(made, 0, 0, 16, 16);
  // JPEG, which every web view can write: a photo as PNG would be too large to keep.
  return { image: made.toDataURL('image/jpeg', 0.8), light: lightness(sample.getImageData(0, 0, 16, 16).data) };
}

/** How light pixels are on the whole, from 0 to 1, as the eye weighs the colours. */
export function lightness(pixels: Uint8ClampedArray | ArrayLike<number>): number {
  let sum = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
  }
  return Math.round((sum / (pixels.length / 4) / 255) * 100) / 100;
}

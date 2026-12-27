// Pictures of people and devices, made small enough to keep.

/** Pixels each way: the largest tile, on the sharpest screens. */
const SIDE = 128;

/** The middle square of an image file, as a small `data:` address. Throws for what is no image. */
export async function shrinkPicture(file) {
  const image = await createImageBitmap(file);
  const side = Math.min(image.width, image.height);
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = SIDE;
  const context = canvas.getContext('2d');
  context.imageSmoothingQuality = 'high';
  context.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, SIDE, SIDE);
  image.close();
  // PNG where the web view cannot write WebP.
  return canvas.toDataURL('image/webp', 0.85);
}

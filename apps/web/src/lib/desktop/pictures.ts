// What a device is shown with on the computer: the picture the user gave it, or an icon.
import { Car, Gamepad2, Headphones, Heart, House, Laptop, Smartphone, Star } from '@lucide/svelte';

/** The icons to choose from, by what the host stores; the first is every new device's. */
export const ICONS = [
  { picture: '', icon: Smartphone, label: 'devices.iconPhone' },
  { picture: 'icon:laptop', icon: Laptop, label: 'devices.iconLaptop' },
  { picture: 'icon:headphones', icon: Headphones, label: 'devices.iconHeadphones' },
  { picture: 'icon:gamepad', icon: Gamepad2, label: 'devices.iconGames' },
  { picture: 'icon:house', icon: House, label: 'devices.iconHome' },
  { picture: 'icon:car', icon: Car, label: 'devices.iconCar' },
  { picture: 'icon:star', icon: Star, label: 'devices.iconStar' },
  { picture: 'icon:heart', icon: Heart, label: 'devices.iconHeart' },
];

/** `IconTile`'s properties for a device's `picture`. */
export function tileOf(picture = '') {
  if (picture.startsWith('data:image/')) return { picture };
  // One that a later version offers is shown as a phone.
  return { icon: (ICONS.find((choice) => choice.picture === picture) ?? ICONS[0]).icon };
}

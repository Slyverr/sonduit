// The picture behind the app. With one, the cards turn to glass (styles/glass.css).
const KEY = 'sonduit_backdrop';
const PHOTO_KEY = 'sonduit_backdrop_photo';

/** The drawn ones, made of the theme's colours. */
export const SCENES = ['aurora', 'dusk', 'ember'] as const;
export type Scene = (typeof SCENES)[number];
export type BackdropChoice = 'none' | Scene | 'photo';

export interface BackdropPhoto {
  image: string;
  light: number;
}

/**
 * `choice`: 'none', one of `SCENES` or 'photo'. `photo`: the user's own, as `{ image, light }` with how
 * light it is from 0 to 1, kept while another is chosen.
 */
export const backdrop = $state<{ choice: BackdropChoice; photo: BackdropPhoto | null }>({
  choice: 'none',
  photo: null,
});

function apply() {
  document.documentElement.toggleAttribute('data-glass', backdrop.choice !== 'none');
}

export function initBackdrop() {
  try {
    const raw = localStorage.getItem(PHOTO_KEY);
    const photo = raw ? (JSON.parse(raw) as Partial<BackdropPhoto>) : null;
    if (
      typeof photo?.image === 'string' &&
      photo.image &&
      typeof photo.light === 'number' &&
      Number.isFinite(photo.light)
    ) {
      backdrop.photo = { image: photo.image, light: photo.light };
    }
  } catch {
    // Damaged storage: there is no photo.
  }
  const saved = localStorage.getItem(KEY);
  if (saved && (SCENES as readonly string[]).includes(saved)) backdrop.choice = saved as Scene;
  else if (saved === 'photo' && backdrop.photo) backdrop.choice = 'photo';
  apply();
}

export function setBackdrop(choice: BackdropChoice) {
  backdrop.choice = choice;
  localStorage.setItem(KEY, choice);
  apply();
}

/** Uses the user's own photo. Throws when there is no room to keep it. */
export function setPhoto(photo: BackdropPhoto) {
  localStorage.setItem(PHOTO_KEY, JSON.stringify(photo));
  backdrop.photo = photo;
  setBackdrop('photo');
}

// The picture behind the app. With one, the cards turn to glass (styles/glass.css).
const KEY = 'sonduit_backdrop';
const PHOTO_KEY = 'sonduit_backdrop_photo';

/** The drawn ones, made of the theme's colours. */
export const SCENES = ['aurora', 'dusk', 'ember'];

/**
 * `choice`: 'none', one of `SCENES` or 'photo'. `photo`: the user's own, as `{ image, light }` with how
 * light it is from 0 to 1, kept while another is chosen.
 */
export const backdrop = $state({ choice: 'none', photo: null });

function apply() {
  document.documentElement.toggleAttribute('data-glass', backdrop.choice !== 'none');
}

export function initBackdrop() {
  try {
    const photo = JSON.parse(localStorage.getItem(PHOTO_KEY));
    if (typeof photo?.image === 'string' && photo.image && Number.isFinite(photo.light)) {
      backdrop.photo = photo;
    }
  } catch {
    // Damaged storage: there is no photo.
  }
  const saved = localStorage.getItem(KEY);
  if (SCENES.includes(saved) || (saved === 'photo' && backdrop.photo)) backdrop.choice = saved;
  apply();
}

export function setBackdrop(choice) {
  backdrop.choice = choice;
  localStorage.setItem(KEY, choice);
  apply();
}

/** Uses the user's own photo. Throws when there is no room to keep it. */
export function setPhoto(photo) {
  localStorage.setItem(PHOTO_KEY, JSON.stringify(photo));
  backdrop.photo = photo;
  setBackdrop('photo');
}

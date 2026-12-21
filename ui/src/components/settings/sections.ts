/** The Settings page's sections, in order. Pure data and helpers, no stores. */

export type SettingsSectionId = 'appearance' | 'playback' | 'library' | 'shortcuts' | 'cookies' | 'about';

export interface SettingsSectionInfo {
  id: SettingsSectionId;
  label: string;
  /** One line under the section title. */
  lede: string;
}

export const SETTINGS_SECTIONS: SettingsSectionInfo[] = [
  { id: 'appearance', label: 'Appearance', lede: 'Theme, motion and colour.' },
  { id: 'playback', label: 'Playback', lede: 'What happens when Groove opens and plays.' },
  { id: 'library', label: 'Library', lede: 'Your listening history.' },
  { id: 'shortcuts', label: 'Shortcuts', lede: 'Every key Groove listens for.' },
  { id: 'cookies', label: 'Cookies', lede: 'YouTube authentication and bot checks.' },
  { id: 'about', label: 'About', lede: 'Version and licences.' },
];

export function isSectionId(x: unknown): x is SettingsSectionId {
  return SETTINGS_SECTIONS.some((s) => s.id === x);
}

/** The section `delta` steps from `current`, wrapping at both ends (arrow keys in the list). */
export function stepSection(current: SettingsSectionId, delta: number): SettingsSectionId {
  const n = SETTINGS_SECTIONS.length;
  const i = SETTINGS_SECTIONS.findIndex((s) => s.id === current);
  const next = (((i < 0 ? 0 : i) + delta) % n + n) % n;
  return SETTINGS_SECTIONS[next]!.id;
}

/** Two-digit catalogue number for a section, e.g. "02". */
export function sectionNumber(id: SettingsSectionId): string {
  return String(SETTINGS_SECTIONS.findIndex((s) => s.id === id) + 1).padStart(2, '0');
}

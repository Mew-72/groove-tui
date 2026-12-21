/** Open state of the app-wide keyboard shortcuts dialog (rendered once, in Overlays). */
class ShortcutsHelpStore {
  open = $state(false);

  show(): void {
    this.open = true;
  }
  hide(): void {
    this.open = false;
  }
  toggle(): void {
    this.open = !this.open;
  }
}

export const shortcutsHelp = new ShortcutsHelpStore();
